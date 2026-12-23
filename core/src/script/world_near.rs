//! Finds blocks around a place, and tells what the bot has a clear view of.

use std::{
    collections::{BinaryHeap, HashMap},
    sync::{Arc, LazyLock},
};

use azalea::{
    block::BlockState,
    core::position::{ChunkBlockPos, ChunkPos},
    entity::{LookDirection, dimensions::EntityDimensions, view_vector},
    physics::{clip::traverse_blocks, collision::BlockWithShape},
    world::{Chunk, ChunkStorage, palette::Palette},
};
use parking_lot::RwLock;

use super::*;
use crate::script::near::{self, BlockKinds, STATE_NAMES, Shape};

/// How many blocks may be compared with the ones around them. It takes a
/// fraction of a second to get here.
const CHECK_LIMIT: usize = 2_000_000;

/// The states a bot can't walk through.
static SOLID: LazyLock<Vec<bool>> = LazyLock::new(|| {
    (0..STATE_NAMES.len() as u32)
        .map(|id| {
            BlockState::try_from(id)
                .is_ok_and(|s: BlockState| !s.collision_shape(BlockPos::default()).is_empty())
        })
        .collect()
});

fn solid(state: BlockState) -> bool {
    SOLID.get(usize::from(state.id())).copied().unwrap_or(false)
}

fn air(state: BlockState) -> bool {
    near::is_air(near::state_name(state))
}

#[derive(Clone, Copy, PartialEq)]
enum Fits {
    No,
    Yes,
    /// Only with something to stand on and room for a head.
    IfFree,
}

/// Which of the game's block states are looked for.
fn wanted_states(kinds: &[&BlockKinds]) -> Vec<Fits> {
    let mut out = vec![Fits::No; STATE_NAMES.len()];
    let states = || STATE_NAMES.iter().enumerate();
    let age = |id: usize| -> Option<u32> {
        let state: BlockState = BlockState::try_from(id as u32).ok()?;
        state.to_trait().get_property("age")?.parse().ok()
    };
    for kind in kinds {
        match kind {
            BlockKinds::Any => out.fill(Fits::Yes),
            BlockKinds::NotAir => {
                for (id, name) in states() {
                    if !near::is_air(name) {
                        out[id] = Fits::Yes;
                    }
                }
            }
            BlockKinds::Solid => {
                for (id, _) in states().filter(|(id, _)| SOLID[*id]) {
                    out[id] = Fits::Yes;
                }
            }
            BlockKinds::Named(names) => {
                for (id, name) in states() {
                    if names.iter().any(|n| n == name) {
                        out[id] = Fits::Yes;
                    }
                }
            }
            BlockKinds::Ripe(names) => {
                for wanted in names {
                    let ages: Vec<(usize, u32)> = states()
                        .filter(|(_, name)| *name == wanted)
                        .filter_map(|(id, _)| Some((id, age(id)?)))
                        .collect();
                    let oldest = ages.iter().map(|(_, age)| *age).max();
                    for (id, age) in ages {
                        if Some(age) == oldest {
                            out[id] = Fits::Yes;
                        }
                    }
                }
            }
            BlockKinds::Source(liquid) => {
                for (id, _) in states().filter(|(_, name)| *name == liquid) {
                    let state: BlockState = BlockState::try_from(id as u32).unwrap_or_default();
                    if state.to_trait().get_property("level") == Some("0") {
                        out[id] = Fits::Yes;
                    }
                }
            }
            BlockKinds::Spot => {
                for (id, _) in states().filter(|(_, name)| near::is_air(name)) {
                    if out[id] == Fits::No {
                        out[id] = Fits::IfFree;
                    }
                }
            }
        }
    }
    out
}

/// Reads single blocks, remembering the chunk the last one was in.
struct Around<'a> {
    chunks: &'a ChunkStorage,
    last: Option<(ChunkPos, Option<Arc<RwLock<Chunk>>>)>,
    /// The highest block in each column.
    tops: HashMap<(i32, i32), i32>,
}

impl<'a> Around<'a> {
    fn new(chunks: &'a ChunkStorage) -> Self {
        Self {
            chunks,
            last: None,
            tops: HashMap::new(),
        }
    }

    fn chunk(&mut self, pos: ChunkPos) -> Option<&Arc<RwLock<Chunk>>> {
        if self.last.as_ref().is_none_or(|(at, _)| *at != pos) {
            self.last = Some((pos, self.chunks.get(&pos)));
        }
        self.last.as_ref()?.1.as_ref()
    }

    fn state(&mut self, pos: BlockPos) -> Option<BlockState> {
        let min_y = self.chunks.min_y();
        let chunk = self.chunk(ChunkPos::from(pos))?.read();
        chunk.get_block_state(&ChunkBlockPos::from(pos), min_y)
    }

    fn touches_air(&mut self, pos: BlockPos) -> bool {
        [
            pos.up(1),
            pos.down(1),
            pos.north(1),
            pos.south(1),
            pos.east(1),
            pos.west(1),
        ]
        .into_iter()
        .any(|p| self.state(p).is_some_and(air))
    }

    fn free(&mut self, pos: BlockPos) -> bool {
        self.state(pos.down(1)).is_some_and(solid) && self.state(pos.up(1)).is_none_or(air)
    }

    fn top(&mut self, pos: BlockPos) -> i32 {
        if let Some(top) = self.tops.get(&(pos.x, pos.z)) {
            return *top;
        }
        let mut y = self.chunks.min_y() + self.chunks.height() as i32 - 1;
        while y > pos.y && self.state(BlockPos::new(pos.x, y, pos.z)).is_none_or(air) {
            y -= 1;
        }
        // Below here is known only once something was found.
        if y > pos.y {
            self.tops.insert((pos.x, pos.z), y);
        }
        y
    }
}

/// The part of a chunk that is looked through at once.
struct Part {
    /// Nothing in it is nearer than this.
    distance: f64,
    chunk: ChunkPos,
    index: usize,
}

pub(super) fn search(client: &Client, search: &BlockSearch) -> Did<Vec<FoundBlock>> {
    // Copying the list of chunks lets the bot go on while this looks.
    let chunks = client.world().map_err(text)?.read().chunks.clone();
    scan(&chunks, search)
}

fn scan(chunks: &ChunkStorage, search: &BlockSearch) -> Did<Vec<FoundBlock>> {
    let fits = wanted_states(search.kinds);
    let from = search.from;
    let reach = search.range + 1.0;
    let (min_y, height) = (chunks.min_y(), chunks.height() as i32);
    let mut low = [0, 1, 2].map(|i| whole(from[i] - reach));
    let mut high = [0, 1, 2].map(|i| whole(from[i] + reach));
    match search.shape {
        Shape::Sphere | Shape::Cube => {}
        Shape::Flat => (low[1], high[1]) = (whole(from[1]), whole(from[1])),
        Shape::Column => (low[1], high[1]) = (i32::MIN, i32::MAX),
    }
    low[1] = low[1].max(whole(search.heights.0)).max(min_y);
    high[1] = high[1].min(whole(search.heights.1)).min(min_y + height - 1);
    if low[1] > high[1] || search.limit == 0 {
        return Ok(vec![]);
    }

    let mut parts = Vec::new();
    for x in low[0].div_euclid(16)..=high[0].div_euclid(16) {
        for z in low[2].div_euclid(16)..=high[2].div_euclid(16) {
            for index in (low[1] - min_y) / 16..=(high[1] - min_y) / 16 {
                let start = [x * 16, min_y + index * 16, z * 16].map(f64::from);
                let mut nearest = [0, 1, 2].map(|i| from[i].clamp(start[i] + 0.5, start[i] + 15.5));
                if search.shape == Shape::Flat {
                    nearest[1] = from[1];
                }
                let distance = search.shape.measure(from, nearest).unwrap_or(0.0);
                if distance <= search.range {
                    parts.push(Part {
                        distance,
                        chunk: ChunkPos::new(x, z),
                        index: index as usize,
                    });
                }
            }
        }
    }
    parts.sort_by(|a, b| a.distance.total_cmp(&b.distance));

    let mut around = Around::new(chunks);
    let mut checks = 0;
    // The bits of a positive number sort like the number does.
    let mut nearest: BinaryHeap<(u64, [i32; 3], u16)> = BinaryHeap::new();
    let mut found = Vec::new();
    for part in parts {
        let farthest = match nearest.peek() {
            Some((distance, ..)) if nearest.len() >= search.limit => f64::from_bits(*distance),
            _ => f64::INFINITY,
        };
        if part.distance > farthest {
            break;
        }
        let Some(chunk) = chunks.get(&part.chunk) else {
            continue;
        };
        look_through(
            &chunk.read(),
            &part,
            &fits,
            low,
            high,
            min_y,
            |pos, state| {
                let center = pos.map(|n| f64::from(n) + 0.5);
                if let Some(distance) = search.shape.measure(from, center)
                    && distance <= search.range
                    && distance <= farthest
                {
                    found.push((distance.to_bits(), pos, state));
                }
            },
        );
        for one in found.drain(..) {
            let pos = block(one.1);
            let fit = fits[usize::from(one.2)];
            if search.exposed || search.surface || fit == Fits::IfFree {
                checks += 1;
                if checks > CHECK_LIMIT {
                    return Err("that is too much to look through. Use a smaller radius".into());
                }
                let keep = (fit != Fits::IfFree || around.free(pos))
                    && (!search.exposed || around.touches_air(pos))
                    && (!search.surface || around.top(pos) == pos.y);
                if !keep {
                    continue;
                }
            }
            nearest.push(one);
            if nearest.len() > search.limit {
                nearest.pop();
            }
        }
    }
    Ok(nearest
        .into_sorted_vec()
        .into_iter()
        .map(|(_, pos, state)| FoundBlock {
            pos,
            name: STATE_NAMES[usize::from(state)],
        })
        .collect())
}

/// Goes through the blocks of one part that lie between two corners. A part
/// that has none of the wanted blocks is skipped by its list of kinds.
fn look_through(
    chunk: &Chunk,
    part: &Part,
    fits: &[Fits],
    low: [i32; 3],
    high: [i32; 3],
    min_y: i32,
    mut found: impl FnMut([i32; 3], u16),
) {
    let Some(section) = chunk.sections.get(part.index) else {
        return;
    };
    let fit = |state: BlockState| fits.get(usize::from(state.id())) != Some(&Fits::No);
    let states = &section.states;
    let known: Option<Vec<(BlockState, bool)>> = match &states.palette {
        Palette::SingleValue(state) => Some(vec![(*state, fit(*state))]),
        Palette::Global => None,
        Palette::Linear(list) | Palette::Hashmap(list) => {
            Some(list.iter().map(|state| (*state, fit(*state))).collect())
        }
    };
    if known
        .as_ref()
        .is_some_and(|k| !k.iter().any(|(_, fit)| *fit))
    {
        return;
    }
    let single = matches!(states.palette, Palette::SingleValue(_));
    let start = [
        part.chunk.x * 16,
        min_y + part.index as i32 * 16,
        part.chunk.z * 16,
    ];
    let range = |i: usize| (low[i] - start[i]).max(0)..=(high[i] - start[i]).min(15);
    for y in range(1) {
        for z in range(2) {
            for x in range(0) {
                let index = (y << 8 | z << 4 | x) as usize;
                let (state, fits) = match &known {
                    Some(known) => {
                        let id = if single { 0 } else { states.storage.get(index) };
                        match known.get(id as usize) {
                            Some(found) => *found,
                            None => continue,
                        }
                    }
                    None => {
                        let state = states.get_at_index(index);
                        (state, fit(state))
                    }
                };
                if fits {
                    found([start[0] + x, start[1] + y, start[2] + z], state.id());
                }
            }
        }
    }
}

fn whole(value: f64) -> i32 {
    value.floor() as i32
}

/// The first block between two places that can't be seen through.
fn in_the_way(chunks: &ChunkStorage, from: Vec3, to: Vec3) -> Option<BlockPos> {
    traverse_blocks(
        from,
        to,
        (),
        |(), pos| {
            let state = chunks.get_block_state(pos)?;
            if !solid(state) {
                return None;
            }
            let name = near::state_name(state);
            let clear = name.contains("glass") && name != "tinted_glass";
            if clear || matches!(name, "barrier" | "iron_bars") {
                return None;
            }
            state.collision_shape(pos).clip(from, to, pos)?;
            Some(Some(pos))
        },
        |()| None,
    )
}

impl BotBody {
    /// A few points of a mob or player, from the eyes down.
    fn points(&self, entity: EcsEntity) -> Option<[Vec3; 3]> {
        let entity = self.client().entity_ref_for(entity);
        let feet = entity.position().ok()?;
        let size = entity.component::<EntityDimensions>().ok()?.clone();
        Some([
            feet.up(size.eye_height.into()),
            feet.up(f64::from(size.height) / 2.0),
            feet.up(0.1),
        ])
    }

    pub(super) fn sees_now(&self, target: &Value) -> Option<bool> {
        let client = self.client();
        let eye = client.eye_position().ok()?;
        let chunks = client.world().ok()?.read().chunks.clone();
        Some(match target {
            Value::Entity(e) => self
                .points(self.lookup(e.id).ok()?)?
                .into_iter()
                .any(|point| in_the_way(&chunks, eye, point).is_none()),
            Value::Block { pos, .. } => {
                let pos = block(*pos);
                chunks.get_block_state(pos)?;
                let center = pos.center();
                let sides = [
                    Vec3::new(0.49, 0.0, 0.0),
                    Vec3::new(-0.49, 0.0, 0.0),
                    Vec3::new(0.0, 0.49, 0.0),
                    Vec3::new(0.0, -0.49, 0.0),
                    Vec3::new(0.0, 0.0, 0.49),
                    Vec3::new(0.0, 0.0, -0.49),
                    Vec3::ZERO,
                ];
                sides
                    .into_iter()
                    .any(|side| in_the_way(&chunks, eye, center + side).is_none_or(|p| p == pos))
            }
            other => in_the_way(&chunks, eye, vec3(other.place()?)).is_none(),
        })
    }

    pub(super) fn looks_at_now(&self, id: i32, target: Option<&Value>) -> Option<bool> {
        let client = self.client();
        let who = self.lookup(id).ok()?;
        let eye = client.entity_ref_for(who).eye_position().ok()?;
        let look = *client
            .entity_ref_for(who)
            .component::<LookDirection>()
            .ok()?;
        let forward = view_vector(look);
        let points = match target {
            None => self.points(client.entity)?.to_vec(),
            Some(Value::Entity(e)) => self.points(self.lookup(e.id).ok()?)?.to_vec(),
            Some(other) => vec![vec3(other.place()?)],
        };
        let goal = match target {
            Some(Value::Block { pos, .. }) => Some(block(*pos)),
            _ => None,
        };
        let chunks = client.world().ok()?.read().chunks.clone();
        Some(points.into_iter().any(|point| {
            let way = point - eye;
            let ahead = way.x * forward.x + way.y * forward.y + way.z * forward.z;
            let beside = point.distance_to(eye + forward * ahead);
            // Servers round the direction a little.
            ahead > 0.0
                && beside <= 0.6 + ahead * 0.02
                && in_the_way(&chunks, eye, point).is_none_or(|p| Some(p) == goal)
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use azalea::{registry::builtin::BlockKind, world::PartialChunkStorage};

    use super::*;

    /// Stone up to y 0 and grass on it, 17 by 17 chunks.
    fn world() -> (ChunkStorage, PartialChunkStorage) {
        let mut chunks = ChunkStorage::new(384, -64);
        let mut keep = PartialChunkStorage::new(8);
        for x in -8..=8 {
            for z in -8..=8 {
                let chunk = Chunk {
                    sections: (0..24).map(|_| Default::default()).collect(),
                    heightmaps: Default::default(),
                };
                let pos = ChunkPos::new(x, z);
                keep.set(&pos, Some(chunk), &mut chunks);
                for i in 0..256 * 64 {
                    let at = BlockPos::new(x * 16 + i % 16, i / 256 - 64, z * 16 + i / 16 % 16);
                    chunks.set_block_state(at, BlockKind::Stone.into());
                }
            }
        }
        (chunks, keep)
    }

    fn look<'a>(kinds: &'a [&'a BlockKinds], range: f64) -> BlockSearch<'a> {
        BlockSearch {
            kinds,
            from: [0.5, 0.0, 0.5],
            range,
            shape: Shape::Sphere,
            heights: (f64::NEG_INFINITY, f64::INFINITY),
            exposed: false,
            surface: false,
            limit: 50_000,
        }
    }

    #[test]
    fn blocks_are_found_nearest_first_and_quickly() {
        let (chunks, _keep) = world();
        let put = |x, y, z, kind: BlockKind| {
            chunks.set_block_state(BlockPos::new(x, y, z), kind.into());
        };
        put(20, -10, 0, BlockKind::DiamondOre);
        put(-3, -1, -40, BlockKind::DiamondOre);
        put(5, -30, 5, BlockKind::DiamondOre);
        let ore = BlockKinds::Named(vec!["diamond_ore".into()]);
        let kinds = [&ore];
        let places = |s: &BlockSearch| -> Vec<[i32; 3]> {
            scan(&chunks, s)
                .unwrap()
                .into_iter()
                .map(|b| b.pos)
                .collect()
        };
        assert_eq!(
            places(&look(&kinds, 128.0)),
            [[20, -10, 0], [5, -30, 5], [-3, -1, -40]]
        );
        assert_eq!(places(&look(&kinds, 25.0)), [[20, -10, 0]]);
        let one = BlockSearch {
            limit: 1,
            ..look(&kinds, 128.0)
        };
        assert_eq!(places(&one), [[20, -10, 0]]);
        let exposed = BlockSearch {
            exposed: true,
            ..look(&kinds, 128.0)
        };
        assert_eq!(places(&exposed), [[-3, -1, -40]]);
        let deep = BlockSearch {
            heights: (-40.0, -20.0),
            shape: Shape::Column,
            ..look(&kinds, 10.0)
        };
        assert_eq!(places(&deep), [[5, -30, 5]]);

        let started = Instant::now();
        let stone = BlockKinds::Named(vec!["stone".into()]);
        let all = scan(&chunks, &look(&[&stone], 128.0)).unwrap();
        assert_eq!(all.len(), 50_000);
        let flat = BlockSearch {
            surface: true,
            shape: Shape::Cube,
            ..look(&[&BlockKinds::NotAir], 3.0)
        };
        assert_eq!(scan(&chunks, &flat).unwrap().len(), 49);
        let spots = scan(&chunks, &look(&[&BlockKinds::Spot], 3.0)).unwrap();
        assert_eq!(spots[0].pos, [0, 0, 0]);
        assert!(spots.iter().all(|b| b.pos[1] == 0));
        let only_stone = [&stone];
        let too_much = BlockSearch {
            exposed: true,
            limit: 50_000,
            ..look(&only_stone, 128.0)
        };
        assert!(scan(&chunks, &too_much).is_err());
        // Generous, as other tests keep the processor busy.
        let took = started.elapsed();
        assert!(took.as_secs() < 20, "{took:?}");
    }

    #[test]
    fn grown_crops_and_sources_are_told_apart() {
        let ripe = wanted_states(&[&BlockKinds::Ripe(vec!["wheat".into(), "beetroots".into()])]);
        assert_eq!(ripe.iter().filter(|f| **f == Fits::Yes).count(), 2);
        let source = wanted_states(&[&BlockKinds::Source("water".into())]);
        assert_eq!(source.iter().filter(|f| **f == Fits::Yes).count(), 1);
    }

    #[test]
    fn walls_are_in_the_way_and_glass_is_not() {
        let (chunks, _keep) = world();
        let put = |x, kind: BlockKind| {
            chunks.set_block_state(BlockPos::new(x, 1, 0), kind.into());
        };
        let see = || in_the_way(&chunks, Vec3::new(0.5, 1.5, 0.5), Vec3::new(9.5, 1.5, 0.5));
        assert_eq!(see(), None);
        put(3, BlockKind::Glass);
        put(4, BlockKind::Torch);
        assert_eq!(see(), None);
        put(5, BlockKind::Dirt);
        assert_eq!(see(), Some(BlockPos::new(5, 1, 0)));
    }
}
