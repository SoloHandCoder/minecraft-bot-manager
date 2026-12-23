//! Moving a real bot and looking at the world around it.

use std::sync::{Arc, atomic::AtomicUsize};

use azalea::{
    SprintDirection, WalkDirection,
    block::{
        BlockState,
        fluid_state::{FluidKind, FluidState},
    },
    entity::{
        LookDirection, OnClimbable, Pose,
        metadata::{FallFlying, OnFire, Sprinting, Swimming},
        view_vector,
    },
    interact::pick::pick_block,
    pathfinder::{
        self, CalculatePathCtx, ExecutingPath,
        astar::PathfinderTimeout,
        custom_state::CustomPathfinderState,
        goals::{XZGoal, YGoal},
        mining::MiningCache,
        player_pos_to_block_pos,
    },
    physics::{clip::traverse_blocks, collision::BlockWithShape},
};
use tokio::sync::oneshot;

use super::{
    super::{
        interp::{Area, BlockLook, ELSEWHERE, Far, MoveBody, Step, WorldNow, step_from},
        light,
        move_ast::{Key, Quality, Side},
    },
    *,
};

/// How far a script can see. Further away nothing is loaded anyway.
const SIGHT: f64 = 128.0;

/// What a bot is doing with its legs.
#[derive(Default)]
pub struct Legs {
    /// How many walks there were. A walk that sees a newer one ends.
    walks: Cell<u32>,
    replaced: Cell<bool>,
    sprinting: Cell<bool>,
}

impl Legs {
    pub fn start(&self) -> u32 {
        self.walks.set(self.walks.get().wrapping_add(1));
        self.replaced.set(false);
        self.walks.get()
    }

    /// Whether another walk has begun since this one.
    pub fn is_replaced(&self, walk: u32) -> bool {
        let replaced = self.walks.get() != walk;
        self.replaced.set(replaced);
        replaced
    }

    pub fn were_replaced(&self) -> bool {
        self.replaced.get()
    }

    /// Why the last walk didn't get there.
    pub fn why(&self) -> String {
        if self.replaced.get() {
            ELSEWHERE.into()
        } else {
            "couldn't find a way there".into()
        }
    }
}

/// At least this far from somewhere.
#[derive(Clone, Debug)]
struct AwayGoal {
    from: Vec3,
    distance: f64,
}

impl AwayGoal {
    fn missing(&self, n: BlockPos) -> f64 {
        let n = n.center();
        self.distance - (n.x - self.from.x).hypot(n.z - self.from.z)
    }
}

impl Goal for AwayGoal {
    fn heuristic(&self, n: BlockPos) -> f32 {
        // About what the pathfinder counts for running one block.
        (self.missing(n).max(0.0) * 3.6) as f32
    }
    fn success(&self, n: BlockPos) -> bool {
        self.missing(n) <= 0.0
    }
}

fn is_liquid(state: BlockState, kind: FluidKind) -> bool {
    FluidState::from(state).kind == kind
}

impl BotBody {
    fn state_at(&self, pos: [i32; 3]) -> Option<BlockState> {
        let world = self.client().world().ok()?;
        let state = world.read().get_block_state(block(pos));
        state
    }

    async fn walk_to_goal<G: Goal + Clone>(&self, goal: G, dig: bool, limit: Duration) -> Did {
        if self.walk(goal, dig, limit).await {
            Ok(())
        } else {
            Err(self.legs.why())
        }
    }

    fn eyes(&self) -> Option<(Vec3, LookDirection)> {
        let client = self.client();
        Some((client.eye_position().ok()?, client.direction().ok()?))
    }

    /// Whether nothing solid is between two points. The block that is looked
    /// at doesn't count.
    fn is_clear(&self, from: Vec3, to: Vec3, target: Option<BlockPos>) -> bool {
        if from.distance_to(to) > SIGHT {
            return false;
        }
        let Ok(world) = self.client().world() else {
            return false;
        };
        let world = world.read();
        traverse_blocks(
            from,
            to,
            (),
            |(), pos| {
                if Some(pos) == target {
                    return Some(true);
                }
                let state = world.get_block_state(pos).unwrap_or_default();
                if state.is_collision_shape_full() && light::is_see_through(state) {
                    return None;
                }
                let hit = state.collision_shape(pos).clip(from, to, pos);
                hit.is_some().then_some(false)
            },
            |()| true,
        )
    }

    fn own_id(&self) -> Option<i32> {
        Some(self.client().entity().minecraft_id().ok()?.0)
    }

    fn is_in(&self, at: [f64; 3], kind: FluidKind) -> bool {
        [0.0, 0.4].iter().any(|up| {
            let pos = BlockPos::from(Vec3::new(at[0], at[1] + up, at[2]));
            self.state_at([pos.x, pos.y, pos.z])
                .is_some_and(|s| is_liquid(s, kind))
        })
    }

    /// Whether the bot has solid ground, or water, under its feet.
    fn is_grounded(&self) -> bool {
        self.client()
            .physics()
            .is_ok_and(|p| p.on_ground() || p.is_in_water())
    }

    async fn until(&self, limit: Duration, done: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + limit;
        while !done() {
            if Instant::now() > deadline {
                return false;
            }
            sleep(TICK).await;
        }
        true
    }
}

impl MoveBody for BotBody {
    fn hold_key(&self, key: Key, down: bool) {
        match key {
            Key::Sneak => self.client().set_crouching(down),
            Key::Jump => self.client().set_jumping(down),
            Key::Sprint => self.legs.sprinting.set(down),
        }
    }

    async fn step(&self, step: Step) -> Did {
        let client = self.client();
        // Following a path presses the same keys.
        if client.component::<ExecutingPath>().is_ok() || client.is_calculating_path() {
            self.stop_moving().await;
        }
        let walk = self.legs.start();
        let stops = self.stops.get();
        let mut yaw = f64::from(client.direction().map_err(text)?.y_rot());
        let mut side = step.side;
        if let Side::Compass(way) = side {
            yaw = way.yaw();
            self.face(yaw, 0.0).await?;
            side = Side::Front;
        }
        let was_jumping = client.jumping();
        let direction = step_from(yaw, side);
        let start = client.position().map_err(text)?;
        let gone = || {
            client.position().map_or(0.0, |p| {
                (p.x - start.x) * direction[0] + (p.z - start.z) * direction[2]
            })
        };
        if step.far == Far::Leap {
            self.until(Duration::from_secs(3), || self.is_grounded())
                .await;
            client.jump();
        } else if step.jump {
            client.set_jumping(true);
        }
        match side {
            Side::Behind => client.walk(WalkDirection::Backward),
            Side::Left => client.walk(WalkDirection::Left),
            Side::Right => client.walk(WalkDirection::Right),
            _ if step.sprint || self.legs.sprinting.get() => {
                client.sprint(SprintDirection::Forward);
            }
            _ => client.walk(WalkDirection::Forward),
        }
        let started = Instant::now();
        let (mut last, mut best) = (0.0, 0.0);
        let mut moved_at = Instant::now();
        let mut left_ground = false;
        let result = loop {
            let now = gone();
            let speed = now - last;
            last = now;
            match step.far {
                Far::Time(time) if started.elapsed() >= time => break Ok(()),
                // It slides on a little after letting go.
                Far::Blocks(far) if now + speed.max(0.0) * 1.7 >= far => break Ok(()),
                Far::Leap => {
                    let grounded = self.is_grounded();
                    left_ground |= !grounded;
                    if left_ground && grounded || started.elapsed() > Duration::from_secs(5) {
                        break Ok(());
                    }
                }
                _ => {}
            }
            if self.stops.get() != stops {
                break Err("the bot was told to stop".into());
            }
            if self.legs.is_replaced(walk) {
                break Err(self.legs.why());
            }
            if now > best + 0.05 {
                best = now;
                moved_at = Instant::now();
            }
            if let Far::Blocks(_) = step.far {
                if moved_at.elapsed() > Duration::from_secs(1) {
                    break Err("something is in the way".into());
                }
                if started.elapsed() > WALK_LIMIT {
                    break Err("this took too long".into());
                }
            }
            sleep(TICK).await;
        };
        if !self.legs.were_replaced() {
            client.walk(WalkDirection::None);
        }
        if step.jump && step.far != Far::Leap {
            client.set_jumping(was_jumping);
        }
        sleep(TICK * 4).await;
        result
    }

    async fn hop(&self) -> Did {
        if !self
            .until(Duration::from_secs(3), || self.is_grounded())
            .await
        {
            return Err("the bot isn't standing on anything".into());
        }
        let grounded = || self.client().physics().is_ok_and(|p| p.on_ground());
        self.client().jump();
        self.until(TICK * 6, || !grounded()).await;
        self.until(Duration::from_secs(2), || self.is_grounded())
            .await;
        sleep(TICK * 2).await;
        Ok(())
    }

    async fn swim_up(&self) -> Did {
        let client = self.client();
        if !client.physics().is_ok_and(|p| p.is_in_water()) {
            return Err("the bot isn't in water".into());
        }
        let stops = self.stops.get();
        let under = || {
            client.eye_position().is_ok_and(|eye| {
                let pos = BlockPos::from(eye);
                self.state_at([pos.x, pos.y, pos.z])
                    .is_some_and(|s| is_liquid(s, FluidKind::Water))
            })
        };
        let was_jumping = client.jumping();
        client.set_jumping(true);
        let up = self
            .until(Duration::from_secs(30), || {
                !under() || self.stops.get() != stops
            })
            .await;
        client.set_jumping(was_jumping && self.stops.get() == stops);
        if up && !under() {
            Ok(())
        } else {
            Err("couldn't get to the surface".into())
        }
    }

    async fn face(&self, yaw: f64, pitch: f64) -> Did {
        if !yaw.is_finite() || !pitch.is_finite() {
            return Err("that isn't a direction".into());
        }
        let yaw = (yaw + 180.0).rem_euclid(360.0) - 180.0;
        self.client()
            .set_direction(yaw as f32, pitch.clamp(-90.0, 90.0) as f32);
        sleep(TICK * 2).await;
        Ok(())
    }

    async fn go_to_area(&self, area: Area, dig: bool, limit: Duration) -> Did {
        match area {
            Area::Column(x, z) => self.walk_to_goal(XZGoal { x, z }, dig, limit).await,
            Area::Height(y) => self.walk_to_goal(YGoal { y }, dig, limit).await,
        }
    }

    async fn flee(&self, from: &Value, distance: f64, limit: Duration) -> Did {
        let client = self.client();
        let deadline = Instant::now() + limit;
        let stops = self.stops.get();
        let mut stuck = 0;
        loop {
            let from = match from {
                // Gone is far enough.
                Value::Entity(e) => match self.refresh(e.id) {
                    Some(e) => vec3(e.pos),
                    None => return Ok(()),
                },
                other => vec3(other.place().ok_or("that isn't a place")?),
            };
            let here = client.position().map_err(text)?;
            if (here.x - from.x).hypot(here.z - from.z) >= distance {
                return Ok(());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("couldn't get away in time".into());
            }
            // A little further, as it may come after the bot.
            let goal = AwayGoal {
                from,
                distance: distance + 1.5,
            };
            let step = left.min(Duration::from_secs(3));
            let arrived = self.walk(goal, false, step).await;
            if self.stops.get() != stops {
                return Err("the bot was told to stop".into());
            }
            if self.legs.were_replaced() {
                return Err(self.legs.why());
            }
            let now = client.position().map_err(text)?;
            stuck = if arrived || now.distance_to(here) > 0.5 {
                0
            } else {
                stuck + 1
            };
            if stuck == 2 {
                return Err("there is no way to get further away".into());
            }
        }
    }

    async fn dismount(&self) -> Did {
        if self.vehicle().is_none() {
            return Err("the bot isn't riding anything".into());
        }
        let client = self.client();
        let was_sneaking = client.crouching();
        client.set_crouching(true);
        let off = self
            .until(Duration::from_secs(2), || self.vehicle().is_none())
            .await;
        client.set_crouching(was_sneaking);
        sleep(TICK * 2).await;
        if off {
            Ok(())
        } else {
            Err("the bot couldn't get off".into())
        }
    }

    async fn can_reach(&self, target: &Value) -> Did<bool> {
        let client = self.client();
        let world = client.world().map_err(text)?;
        let place = vec3(target.place().ok_or("that isn't a place")?);
        let goal: Arc<dyn Goal> = match target {
            Value::Entity(e) => {
                let now = self.refresh(e.id).ok_or("it is gone")?;
                Arc::new(RadiusGoal::new(vec3(now.pos), ENTITY_REACH as f32))
            }
            Value::Block { pos, .. } => {
                let chunks = world.read().chunks.clone();
                let reach = BLOCK_REACH - 0.1;
                Arc::new(ReachBlockPosGoal::new_with_distance(
                    block(*pos),
                    reach,
                    chunks,
                ))
            }
            _ => Arc::new(BlockPosGoal(BlockPos::from(place))),
        };
        let start = player_pos_to_block_pos(client.position().map_err(text)?);
        if goal.success(start) {
            return Ok(true);
        }
        let entity = client.entity;
        let (done, result) = oneshot::channel();
        // Looking for a way takes a while, and the script has to stay
        // stoppable.
        std::thread::Builder::new()
            .name("reach".into())
            .spawn(move || {
                let limit = PathfinderTimeout::Time(Duration::from_secs(2));
                let path = pathfinder::calculate_path(CalculatePathCtx {
                    entity,
                    start,
                    goal,
                    world_lock: world,
                    goto_id_atomic: Arc::new(AtomicUsize::new(0)),
                    mining_cache: MiningCache::new(None),
                    custom_state: CustomPathfinderState::default(),
                    opts: PathfinderOpts::new()
                        .allow_mining(false)
                        .min_timeout(limit)
                        .max_timeout(limit),
                });
                let _ = done.send(path.is_some_and(|p| !p.is_partial));
            })
            .map_err(text)?;
        Ok(result.await.unwrap_or(false))
    }

    fn can_see(&self, target: &Value) -> bool {
        let Some((eye, _)) = self.eyes() else {
            return false;
        };
        match target {
            Value::Entity(e) => {
                let Ok(entity) = self.lookup(e.id) else {
                    return false;
                };
                let entity = self.client().entity_ref_for(entity);
                let (Ok(feet), Ok(head)) = (entity.position(), entity.eye_position()) else {
                    return false;
                };
                [head, feet.up((head.y - feet.y) / 2.0), feet.up(0.1)]
                    .into_iter()
                    .any(|point| self.is_clear(eye, point, None))
            }
            Value::Block { pos, .. } => {
                let pos = block(*pos);
                let centre = pos.center();
                // A side can be in view when the middle isn't.
                [
                    (0.0, 0.0, 0.0),
                    (0.49, 0.0, 0.0),
                    (-0.49, 0.0, 0.0),
                    (0.0, 0.49, 0.0),
                    (0.0, -0.49, 0.0),
                    (0.0, 0.0, 0.49),
                    (0.0, 0.0, -0.49),
                ]
                .into_iter()
                .any(|(x, y, z)| self.is_clear(eye, centre + Vec3::new(x, y, z), Some(pos)))
            }
            other => other
                .place()
                .is_some_and(|p| self.is_clear(eye, vec3(p), None)),
        }
    }

    fn facing(&self, id: Option<i32>) -> Option<[f64; 2]> {
        let entity = match id {
            Some(id) => self.lookup(id).ok()?,
            None => self.client().entity,
        };
        let look = *self
            .client()
            .entity_ref_for(entity)
            .get_component::<LookDirection>()?;
        Some([look.y_rot().into(), look.x_rot().into()])
    }

    fn target_block(&self) -> Option<[i32; 3]> {
        let (eye, look) = self.eyes()?;
        let world = self.client().world().ok()?;
        let hit = pick_block(look, eye, &world.read().chunks, SIGHT);
        let pos = hit.block_pos;
        (!hit.miss).then_some([pos.x, pos.y, pos.z])
    }

    fn target_entity(&self) -> Option<Entity> {
        let (eye, look) = self.eyes()?;
        let mut end = eye + view_vector(look) * SIGHT;
        if let Ok(world) = self.client().world() {
            let hit = pick_block(look, eye, &world.read().chunks, SIGHT);
            if !hit.miss {
                end = hit.location;
            }
        }
        self.entities(SIGHT, |e| e.item.is_none())
            .into_iter()
            .filter_map(|e| {
                let found = self.client().entity_ref_for(self.lookup(e.id).ok()?);
                let hit = found.physics().ok()?.bounding_box.clip(eye, end)?;
                Some((hit.distance_to(eye), e))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| e)
    }

    fn vehicle(&self) -> Option<Entity> {
        let id = self
            .session
            .surroundings
            .lock()
            .vehicle_of(self.own_id()?)?;
        self.refresh(id)
    }

    fn entity_is(&self, id: Option<i32>, quality: Quality) -> Option<bool> {
        use Quality as Q;
        let client = self.client();
        let entity = match id {
            Some(id) => client.entity_ref_for(self.lookup(id).ok()?),
            None => client.entity(),
        };
        let own = id.is_none();
        let physics = || entity.physics().ok();
        let at = entity.position().ok().map(|p| [p.x, p.y, p.z])?;
        match quality {
            Q::Sneaking if own => Some(client.crouching()),
            Q::Sneaking => Some(*entity.get_component::<Pose>()? == Pose::Crouching),
            Q::Sprinting => Some(entity.get_component::<Sprinting>()?.0),
            Q::OnGround => Some(physics()?.on_ground()),
            Q::InWater => Some(self.is_in(at, FluidKind::Water)),
            Q::InLava => Some(self.is_in(at, FluidKind::Lava)),
            Q::Burning => Some(entity.get_component::<OnFire>()?.0),
            Q::Gliding => Some(entity.get_component::<FallFlying>()?.0),
            Q::Riding => {
                let id = id.or_else(|| self.own_id())?;
                Some(self.session.surroundings.lock().vehicle_of(id).is_some())
            }
            Q::Swimming if own => Some(self.is_in(at, FluidKind::Water) && !physics()?.on_ground()),
            Q::Swimming => Some(entity.get_component::<Swimming>()?.0),
            Q::Climbing if own => Some(**entity.get_component::<OnClimbable>()?),
            Q::Jumping if own => {
                let physics = physics()?;
                Some(client.jumping() || !physics.on_ground() && physics.velocity.y > 0.0)
            }
            Q::Falling if own => {
                let physics = physics()?;
                // Standing still counts as a little pull downwards.
                let falls = physics.velocity.y < -0.1;
                Some(falls && !physics.on_ground() && !physics.is_in_water())
            }
            Q::Moving if own => {
                let physics = physics()?;
                let speed = physics.velocity;
                Some(
                    client.component::<ExecutingPath>().is_ok()
                        || speed.x.hypot(speed.z) > 0.005
                        || !physics.on_ground() && !physics.is_in_water(),
                )
            }
            _ => None,
        }
    }

    fn biome(&self, pos: [i32; 3]) -> Option<String> {
        let world = self.client().world().ok()?;
        let biome = world.read().get_biome(block(pos))?;
        Some(short(&biome.into_ident().to_string()))
    }

    fn light(&self, pos: [i32; 3]) -> Option<[u8; 2]> {
        let client = self.client();
        self.state_at(pos)?;
        let dimension = self.session.surroundings.lock().dimension.clone();
        let has_sky = dimension
            .and_then(|d| {
                client
                    .with_resolved_registry(d, |d| d.has_skylight)
                    .ok()
                    .flatten()
            })
            .unwrap_or(true);
        let world = client.world().ok()?;
        let world = world.read();
        let top = world.chunks.min_y() + world.chunks.height() as i32 - 1;
        Some(light::light_at(block(pos), top, has_sky, |pos| {
            world.get_block_state(pos)
        }))
    }

    fn highest_block(&self, x: i32, z: i32) -> Option<[i32; 3]> {
        let world = self.client().world().ok()?;
        let world = world.read();
        let low = world.chunks.min_y();
        (low..low + world.chunks.height() as i32)
            .rev()
            .map(|y| [x, y, z])
            .find(|pos| {
                world
                    .get_block_state(block(*pos))
                    .is_some_and(|s| !is_any_air(s))
            })
    }

    fn block_look(&self, pos: [i32; 3]) -> Option<BlockLook> {
        let state = self.state_at(pos)?;
        Some(BlockLook {
            air: is_any_air(state),
            liquid: matches!(
                BlockKind::from(state),
                BlockKind::Water | BlockKind::Lava | BlockKind::BubbleColumn
            ),
            solid: !state.is_collision_shape_empty(),
            transparent: light::is_see_through(state),
        })
    }

    fn block_state(&self, pos: [i32; 3], name: &str) -> Option<String> {
        self.state_at(pos)?.get_property(name).map(str::to_owned)
    }

    fn block_age(&self, pos: [i32; 3]) -> Option<(i32, i32)> {
        let state = self.state_at(pos)?;
        let age = |s: BlockState| s.get_property("age")?.parse::<i32>().ok();
        let most = BlockState::from_block_kind(state.into())
            .filter_map(age)
            .max()?;
        Some((age(state)?, most))
    }

    fn world_now(&self) -> WorldNow {
        let around = self.session.surroundings.lock();
        WorldNow {
            time: around.time(),
            raining: around.raining(),
            thundering: around.thundering(),
            difficulty: around.difficulty,
        }
    }

    fn online_players(&self) -> Vec<(String, i32)> {
        let mut players: Vec<_> = self
            .client()
            .tab_list()
            .unwrap_or_default()
            .into_values()
            .map(|p| (p.profile.name, p.latency))
            .filter(|(name, _)| !name.is_empty())
            .collect();
        players.sort_by_key(|(name, _)| name.to_lowercase());
        players
    }

    fn server_address(&self) -> String {
        self.session.server.clone()
    }
}

fn is_any_air(state: BlockState) -> bool {
    matches!(
        BlockKind::from(state),
        BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir
    )
}
