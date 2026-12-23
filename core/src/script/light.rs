//! How bright a place is. The game leaves this to each player's own computer
//! when blocks change, so it has to be worked out here too.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

use azalea::{
    BlockPos,
    block::{BlockState, BlockTrait},
    physics::collision::BlockWithShape,
    registry::builtin::BlockKind,
};

const BRIGHTEST: u8 = 15;

/// What a kind of block does to light.
#[derive(Clone, Copy)]
struct Optics {
    glow: u8,
    /// How much light it takes away. 15 lets none through.
    dims: u8,
    /// Lets no light through its top or bottom.
    top: bool,
    bottom: bool,
}

pub fn is_see_through(state: BlockState) -> bool {
    if !state.is_collision_shape_full() {
        return true;
    }
    let name = state.id_name();
    name != "tinted_glass" && name.ends_with("glass")
        || name.ends_with("leaves")
        || name.ends_with("copper_grate")
        || matches!(
            name,
            "ice"
                | "slime_block"
                | "honey_block"
                | "barrier"
                | "spawner"
                | "beacon"
                | "mangrove_roots"
                | "trial_spawner"
                | "vault"
        )
}

/// Saves writing out which of the two meanings of `id` is wanted.
trait IdName {
    fn id_name(&self) -> &'static str;
}
impl IdName for BlockState {
    fn id_name(&self) -> &'static str {
        BlockTrait::id(self.to_trait())
    }
}

fn glow(state: BlockState) -> u8 {
    let is = |name: &str| state.get_property(name) == Some("true");
    let number = |name: &str| -> u8 {
        state
            .get_property(name)
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };
    let if_lit = |glow| if is("lit") { glow } else { 0 };
    let name = state.id_name();
    match name {
        "beacon"
        | "conduit"
        | "end_gateway"
        | "end_portal"
        | "fire"
        | "sea_lantern"
        | "glowstone"
        | "jack_o_lantern"
        | "lantern"
        | "lava"
        | "lava_cauldron"
        | "shroomlight"
        | "ochre_froglight"
        | "verdant_froglight"
        | "pearlescent_froglight" => 15,
        "redstone_lamp" | "campfire" => if_lit(15),
        "torch" | "wall_torch" | "end_rod" | "copper_torch" | "copper_wall_torch" => 14,
        "cave_vines" | "cave_vines_plant" if is("berries") => 14,
        "furnace" | "blast_furnace" | "smoker" => if_lit(13),
        "nether_portal" => 11,
        "crying_obsidian" | "soul_fire" | "soul_lantern" | "soul_torch" | "soul_wall_torch" => 10,
        "soul_campfire" => if_lit(10),
        "redstone_ore" | "deepslate_redstone_ore" => if_lit(9),
        "enchanting_table" | "ender_chest" | "glow_lichen" => 7,
        "redstone_torch" | "redstone_wall_torch" => if_lit(7),
        "sculk_catalyst" => 6,
        "amethyst_cluster" => 5,
        "large_amethyst_bud" => 4,
        "magma_block" => 3,
        "medium_amethyst_bud" | "firefly_bush" => 2,
        "small_amethyst_bud"
        | "brewing_stand"
        | "brown_mushroom"
        | "dragon_egg"
        | "end_portal_frame"
        | "sculk_sensor"
        | "calibrated_sculk_sensor" => 1,
        "light" => number("level"),
        "respawn_anchor" => match number("charges") {
            0 => 0,
            n => n * 4 - 1,
        },
        "sea_pickle" if is("waterlogged") => 3 + 3 * number("pickles"),
        _ if name.ends_with("copper_lantern") => 15,
        _ if name.ends_with("copper_bulb") => if_lit(if name.contains("oxidized") {
            4
        } else if name.contains("weathered") {
            8
        } else if name.contains("exposed") {
            12
        } else {
            15
        }),
        _ if name.ends_with("candle_cake") => if_lit(3),
        _ if name.ends_with("candle") => if_lit(3 * number("candles")),
        _ => 0,
    }
}

fn optics(state: BlockState) -> Optics {
    let name = state.id_name();
    let kind = BlockKind::from(state);
    let wet = matches!(kind, BlockKind::Water | BlockKind::BubbleColumn)
        || state.get_property("waterlogged") == Some("true");
    let full = state.is_collision_shape_full();
    let dims = if full && !is_see_through(state) {
        BRIGHTEST
    } else if wet || full && !name.ends_with("glass") || kind == BlockKind::Lava {
        1
    } else {
        0
    };
    let half = state.get_property("half").or(state.get_property("type"));
    let split = name.ends_with("_slab") || name.ends_with("_stairs");
    Optics {
        glow: glow(state),
        dims,
        top: split && half == Some("top"),
        bottom: split && half == Some("bottom") || matches!(name, "farmland" | "dirt_path"),
    }
}

/// The light at a place from the sky, as bright as it is at noon, and from
/// blocks. `block` gives nothing for places that aren't loaded.
pub fn light_at(
    pos: BlockPos,
    top: i32,
    has_sky: bool,
    block: impl Fn(BlockPos) -> Option<BlockState>,
) -> [u8; 2] {
    let mut seen: HashMap<BlockState, Optics> = HashMap::new();
    let mut look = |pos| {
        let state = block(pos)?;
        Some(*seen.entry(state).or_insert_with(|| optics(state)))
    };
    // The lowest height in each column that the sky shines on fully.
    let mut open: HashMap<(i32, i32), i32> = HashMap::new();
    let (mut sky, mut lamps) = (0, 0);
    let mut nearest = HashMap::from([(pos, 0u8)]);
    let mut queue = BinaryHeap::from([Reverse((0u8, pos.x, pos.y, pos.z))]);
    while let Some(Reverse((lost, x, y, z))) = queue.pop() {
        let pos = BlockPos::new(x, y, z);
        if nearest.get(&pos).is_some_and(|best| *best < lost) {
            continue;
        }
        let left = BRIGHTEST - lost;
        if left <= sky.min(lamps) || !has_sky && left <= lamps {
            break;
        }
        let Some(here) = look(pos) else { continue };
        lamps = lamps.max(here.glow.saturating_sub(lost));
        if has_sky && left > sky {
            let open = *open.entry((x, z)).or_insert_with(|| {
                let mut y = top;
                while let Some(above) = look(BlockPos::new(x, y, z)) {
                    if above.dims > 0 || above.top {
                        return y + 1;
                    }
                    if above.bottom {
                        return y;
                    }
                    y -= 1;
                }
                y + 1
            });
            if y >= open {
                sky = left;
            }
        }
        let lost = lost.saturating_add(here.dims.max(1));
        if lost >= BRIGHTEST {
            continue;
        }
        for (dx, dy, dz) in [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            let next = BlockPos::new(x + dx, y + dy, z + dz);
            if nearest.get(&next).is_some_and(|best| *best <= lost) {
                continue;
            }
            let Some(there) = look(next) else { continue };
            let shut = match dy {
                1 => here.top || there.bottom,
                -1 => here.bottom || there.top,
                _ => false,
            };
            if !shut {
                nearest.insert(next, lost);
                queue.push(Reverse((lost, next.x, next.y, next.z)));
            }
        }
    }
    [sky, lamps]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stone floor below 0 and a roof at 5 over negative x.
    fn cave(pos: BlockPos) -> Option<BlockState> {
        Some(
            if pos == BlockPos::new(-20, 0, 0) {
                BlockKind::Torch
            } else if pos.y < 0 || pos.y == 5 && pos.x < 0 {
                BlockKind::Stone
            } else {
                BlockKind::Air
            }
            .into(),
        )
    }

    #[test]
    fn light_spreads_and_fades() {
        for (x, y, has_sky, expected) in [
            (3, 0, true, [15, 0]),
            (3, 0, false, [0, 0]),
            (-1, 0, true, [14, 0]),
            (-10, 0, true, [5, 4]),
            (-20, 0, true, [0, 14]),
            (-20, 3, true, [0, 11]),
            (0, -1, true, [0, 0]),
            (-3, 6, true, [15, 0]),
        ] {
            let pos = BlockPos::new(x, y, 0);
            assert_eq!(light_at(pos, 100, has_sky, cave), expected, "{pos:?}");
        }
    }
}
