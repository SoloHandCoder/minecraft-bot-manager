//! Runs the parts of a script about moving, places and the world.

use tokio::time::Instant;

use super::*;
use crate::script::move_ast::*;

/// How far to walk without looking for a way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Far {
    Blocks(f64),
    Time(Duration),
    /// One jump.
    Leap,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub side: Side,
    pub far: Far,
    pub jump: bool,
    pub sprint: bool,
}

/// Somewhere that isn't a single block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Area {
    Column(i32, i32),
    Height(i32),
}

/// What a block is like.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlockLook {
    pub air: bool,
    pub liquid: bool,
    /// Nothing can walk through it.
    pub solid: bool,
    pub transparent: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldNow {
    /// Ticks since the world began, as the sky counts them.
    pub time: Option<u64>,
    pub raining: bool,
    pub thundering: bool,
    pub difficulty: Option<&'static str>,
}

/// What a script can do with a bot, about moving and the world. For entities,
/// `None` is the bot itself.
#[allow(async_fn_in_trait)] // As for `Body`.
pub trait MoveBody {
    fn hold_key(&self, key: Key, down: bool);
    async fn step(&self, step: Step) -> Did;
    /// Jumps and waits until it has landed.
    async fn hop(&self) -> Did;
    async fn swim_up(&self) -> Did;
    async fn face(&self, yaw: f64, pitch: f64) -> Did;
    async fn go_to_area(&self, area: Area, dig: bool, limit: Duration) -> Did;
    async fn flee(&self, from: &Value, distance: f64, limit: Duration) -> Did;
    async fn dismount(&self) -> Did;
    async fn can_reach(&self, target: &Value) -> Did<bool>;

    /// Yaw and pitch.
    fn facing(&self, id: Option<i32>) -> Option<[f64; 2]>;
    fn target_block(&self) -> Option<[i32; 3]>;
    fn target_entity(&self) -> Option<Entity>;
    fn vehicle(&self) -> Option<Entity>;
    /// Whether this is true of it, or `None` if there is no telling.
    fn entity_is(&self, id: Option<i32>, quality: Quality) -> Option<bool>;

    fn biome(&self, pos: [i32; 3]) -> Option<String>;
    /// From the sky and from blocks.
    fn light(&self, pos: [i32; 3]) -> Option<[u8; 2]>;
    fn highest_block(&self, x: i32, z: i32) -> Option<[i32; 3]>;
    fn block_look(&self, pos: [i32; 3]) -> Option<BlockLook>;
    fn block_state(&self, pos: [i32; 3], name: &str) -> Option<String>;
    /// How old a plant is and can get.
    fn block_age(&self, pos: [i32; 3]) -> Option<(i32, i32)>;
    fn world_now(&self) -> WorldNow;
    /// Names, with their ping in milliseconds.
    fn online_players(&self) -> Vec<(String, i32)>;
    fn server_address(&self) -> String;
}

/// The same as lists in variables can hold.
const BLOCKS_LIMIT: usize = LIST_LIMIT;
const FOREVER: Duration = Duration::from_secs(86_400 * 365);
const DAY: u64 = 24_000;
/// Why a walk ended when another one began.
pub const ELSEWHERE: &str = "something else made the bot go elsewhere";

pub struct BackgroundWalk {
    target: Value,
    walk: Walk,
    line: usize,
    /// How often the script had said to stop by then.
    halts: u32,
}

/// What a script is doing with the legs of one bot.
#[derive(Default)]
pub struct Moves {
    /// How many walks go on while the script does other things.
    walking: Cell<usize>,
    /// How often the script said to stop moving.
    halts: Cell<u32>,
}

impl Moves {
    fn halt(&self) {
        self.halts.set(self.halts.get().wrapping_add(1));
    }
}

/// The step from `yaw` this way, in x and z.
pub fn step_from(yaw: f64, side: Side) -> [f64; 3] {
    let turned = match side {
        Side::Up => return [0.0, 1.0, 0.0],
        Side::Down => return [0.0, -1.0, 0.0],
        Side::Compass(way) => {
            let [x, z] = way.step();
            return [x, 0.0, z];
        }
        Side::Front => yaw,
        Side::Right => yaw + 90.0,
        Side::Behind => yaw + 180.0,
        Side::Left => yaw - 90.0,
    }
    .to_radians();
    // Rounded so that looking exactly north doesn't lean to one side.
    let round = |n: f64| (n * 1e6).round() / 1e6;
    [round(-turned.sin()), 0.0, round(turned.cos())]
}

/// Places can be added up, taken apart and made longer, like vectors.
pub(super) fn place_math(a: &Value, op: char, b: &Value) -> Option<Did<Value>> {
    let result = match (a, b, op) {
        (Value::Place(_), _, '+' | '-') | (_, Value::Place(_), '+' | '-') => {
            let (a, b) = (a.place()?, b.place()?);
            let sign = if op == '+' { 1.0 } else { -1.0 };
            [0, 1, 2].map(|i| a[i] + sign * b[i])
        }
        (Value::Place(p), n, '*') | (n, Value::Place(p), '*') => {
            let n = n.number()?;
            p.map(|c| c * n)
        }
        (Value::Place(p), n, '/') => {
            let n = n.number()?;
            if n == 0.0 {
                return Some(Err("can't divide by 0".into()));
            }
            p.map(|c| c / n)
        }
        _ => return None,
    };
    Some(if result.iter().all(|c| c.is_finite()) {
        Ok(Value::Place(result))
    } else {
        Err("this number has become too large".into())
    })
}

/// The blocks a straight line from `a` to `b` goes through.
fn line_between(a: [i32; 3], b: [i32; 3]) -> Did<Vec<[i32; 3]>> {
    let delta = [0, 1, 2].map(|i| f64::from(b[i]) - f64::from(a[i]));
    let steps = delta.iter().fold(0.0, |m: f64, d| m.max(d.abs()));
    if steps >= BLOCKS_LIMIT as f64 {
        return Err(too_many());
    }
    Ok((0..=steps as usize)
        .map(|n| {
            let part = n as f64 / steps.max(1.0);
            [0, 1, 2].map(|i| (f64::from(a[i]) + delta[i] * part).round() as i32)
        })
        .collect())
}

fn box_between(a: [i32; 3], b: [i32; 3]) -> Did<Vec<[i32; 3]>> {
    let low = [0, 1, 2].map(|i| a[i].min(b[i]));
    let high = [0, 1, 2].map(|i| a[i].max(b[i]));
    let size: f64 = (0..3)
        .map(|i| f64::from(high[i]) - f64::from(low[i]) + 1.0)
        .product();
    if size > BLOCKS_LIMIT as f64 {
        return Err(too_many());
    }
    let mut all = Vec::with_capacity(size as usize);
    for y in low[1]..=high[1] {
        for x in low[0]..=high[0] {
            for z in low[2]..=high[2] {
                all.push([x, y, z]);
            }
        }
    }
    Ok(all)
}

fn too_many() -> String {
    format!("that is more than {BLOCKS_LIMIT} blocks. Choose places closer together")
}

/// A state as the kind of value it looks like.
fn state_value(state: String) -> Value {
    match state.as_str() {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ => state
            .parse()
            .map_or_else(|_| Value::Text(state.replace('_', " ")), Value::Number),
    }
}

/// The four main directions, which is what blocks can face.
fn main_direction(yaw: f64) -> &'static str {
    compass_name((yaw / 90.0).round() * 90.0)
}

impl<W: Team> Run<'_, W> {
    /// Goes somewhere while the script carries on. Never stops the script.
    pub(super) async fn walk_there(&self, walk: BackgroundWalk) -> bool {
        let result = if self.moves().halts.get() == walk.halts {
            self.body().go_to(&walk.target, walk.walk).await
        } else {
            Ok(())
        };
        self.moves().walking.set(self.moves().walking.get() - 1);
        if let Err(reason) = result
            && self.moves().halts.get() == walk.halts
            && reason != ELSEWHERE
        {
            self.team.log(format!("Line {}: {reason}", walk.line));
        }
        false
    }

    /// Stops moving, and waits a moment until the bot really stands still.
    pub(super) async fn halt(&self) {
        self.moves().halt();
        self.body().stop_moving().await;
        for _ in 0..10 {
            if self.moves().walking.get() == 0
                && self.body().entity_is(None, Quality::Moving) != Some(true)
            {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
    }

    async fn optional_span(
        &self,
        time: &Option<Expr>,
        otherwise: Duration,
        frame: &Frame,
    ) -> Did<Duration> {
        match time {
            Some(time) => span(&self.eval(time, frame).await?),
            None => Ok(otherwise),
        }
    }

    /// The place something is at, or why there is none.
    async fn spot(&self, expr: &Expr, frame: &Frame) -> Did<[f64; 3]> {
        let value = self.eval(expr, frame).await?;
        self.place_now(&value)
            .ok_or_else(|| missing(&value, "a place"))
    }

    async fn spot_block(&self, expr: &Expr, frame: &Frame) -> Did<[i32; 3]> {
        let value = self.eval(expr, frame).await?;
        match value {
            Value::Block { pos, .. } => Ok(pos),
            value => self
                .place_now(&value)
                .map(|p| p.map(whole))
                .ok_or_else(|| missing(&value, "a block or place")),
        }
    }

    /// `None` for the bot, or an entity's id.
    async fn who(&self, expr: &Expr, frame: &Frame) -> Did<Option<i32>> {
        if matches!(expr, Expr::Bot) {
            return Ok(None);
        }
        Ok(Some(self.entity(expr, frame).await?.id))
    }

    pub(super) async fn movement(&self, action: &Move, frame: &Frame) -> Did {
        let walk_limit = Duration::from_secs_f64(WALK_LIMIT);
        match action {
            Move::Hold(key, down, None) => {
                self.body().hold_key(*key, *down);
                // The game notices keys once per tick.
                sleep(Duration::from_millis(100)).await;
                Ok(())
            }
            Move::Hold(key, down, Some(time)) => {
                let time = span(&self.eval(time, frame).await?)?;
                let halts = self.moves().halts.get();
                let start = Instant::now();
                self.body().hold_key(*key, *down);
                while start.elapsed() < time && self.moves().halts.get() == halts {
                    let left = time.saturating_sub(start.elapsed());
                    sleep(left.min(Duration::from_millis(50))).await;
                }
                self.body().hold_key(*key, !*down);
                sleep(Duration::from_millis(100)).await;
                Ok(())
            }
            Move::Step {
                side,
                far,
                jump,
                sprint,
            } => {
                let far = match far {
                    None => Far::Leap,
                    Some(far) => match self.eval(far, frame).await? {
                        Value::Span(s) => Far::Time(span(&Value::Span(s))?),
                        value => Far::Blocks(
                            value
                                .number()
                                .filter(|n| *n >= 0.0)
                                .ok_or_else(|| missing(&value, "a number of blocks"))?,
                        ),
                    },
                };
                let step = Step {
                    side: *side,
                    far,
                    jump: *jump,
                    sprint: *sprint,
                };
                self.body().step(step).await
            }
            Move::JumpTimes(times) => {
                let times = self.number(times, frame).await?;
                let halts = self.moves().halts.get();
                let mut done = 0.0;
                while done + 1.0 <= times && self.moves().halts.get() == halts {
                    self.body().hop().await?;
                    done += 1.0;
                    self.breathe().await;
                }
                Ok(())
            }
            Move::SwimUp => self.body().swim_up().await,
            Move::Face(side) => {
                let [yaw, pitch] = self.body().facing(None).ok_or("the bot isn't in a world")?;
                let (yaw, pitch) = match side {
                    Side::Up => (yaw, -90.0),
                    Side::Down => (yaw, 90.0),
                    Side::Compass(way) => (way.yaw(), 0.0),
                    Side::Front => (yaw, 0.0),
                    Side::Behind => (yaw + 180.0, pitch),
                    Side::Left => (yaw - 90.0, pitch),
                    Side::Right => (yaw + 90.0, pitch),
                };
                self.body().face(yaw, pitch).await
            }
            Move::FaceAngles(yaw, pitch) => {
                let now = self.body().facing(None).ok_or("the bot isn't in a world")?;
                let yaw = self.optional_number(yaw, frame).await?.unwrap_or(now[0]);
                let pitch = self.optional_number(pitch, frame).await?.unwrap_or(now[1]);
                self.body().face(yaw, pitch).await
            }
            Move::Turn(side, degrees) => {
                let degrees = self.number(degrees, frame).await?;
                let [yaw, pitch] = self.body().facing(None).ok_or("the bot isn't in a world")?;
                match side {
                    Side::Left => self.body().face(yaw - degrees, pitch).await,
                    Side::Right => self.body().face(yaw + degrees, pitch).await,
                    Side::Up => self.body().face(yaw, pitch - degrees).await,
                    _ => self.body().face(yaw, pitch + degrees).await,
                }
            }
            Move::Change(change, coord, var, value) => {
                let value = self.number(value, frame).await?;
                let apply = |old: f64| match change {
                    Change::Set => value,
                    Change::Add => old + value,
                    Change::Remove => old - value,
                };
                let Some(var) = var else {
                    let [yaw, pitch] =
                        self.body().facing(None).ok_or("the bot isn't in a world")?;
                    return match coord {
                        Coord::Yaw => self.body().face(apply(yaw), pitch).await,
                        Coord::Pitch => self.body().face(yaw, apply(pitch)).await,
                        _ => Err("use go to to move the bot".into()),
                    };
                };
                let axis = match coord {
                    Coord::X => 0,
                    Coord::Y => 1,
                    Coord::Z => 2,
                    _ => return Err("only the bot's yaw and pitch can be changed".into()),
                };
                let old = self.get(var, frame).await?;
                let mut place = self
                    .place_now(&old)
                    .ok_or_else(|| missing(&old, "a place"))?;
                place[axis] = apply(place[axis]);
                self.set(var, vec![("1".into(), Value::Place(place))], frame)
                    .await
            }
            Move::GoColumn { x, z, dig, limit } => {
                let x = whole(self.number(x, frame).await?);
                let z = whole(self.number(z, frame).await?);
                let limit = self.optional_span(limit, walk_limit, frame).await?;
                self.body()
                    .go_to_area(Area::Column(x, z), *dig, limit)
                    .await
            }
            Move::GoHeight { y, dig, limit } => {
                let y = whole(self.number(y, frame).await?);
                let limit = self.optional_span(limit, walk_limit, frame).await?;
                self.body().go_to_area(Area::Height(y), *dig, limit).await
            }
            Move::StartGoing {
                target,
                range,
                dig,
                limit,
            } => {
                let target = self.target(target, frame).await?;
                let walk = Walk {
                    range: self.optional_number(range, frame).await?,
                    dig: *dig,
                    limit: self.optional_span(limit, walk_limit, frame).await?,
                };
                if self.moves().walking.get() > 0 {
                    self.halt().await;
                }
                self.moves().walking.set(self.moves().walking.get() + 1);
                let walk = BackgroundWalk {
                    target,
                    walk,
                    line: frame.line.get(),
                    halts: self.moves().halts.get(),
                };
                if let Some(seat) = self.seat_now() {
                    self.walks.borrow_mut().push((seat, walk));
                    self.walk_added.notify_one();
                }
                Ok(())
            }
            Move::Flee {
                from,
                distance,
                limit,
            } => {
                let from = self.target(from, frame).await?;
                let distance = self.optional_number(distance, frame).await?;
                let limit = self
                    .optional_span(limit, Duration::from_secs(30), frame)
                    .await?;
                self.body()
                    .flee(&from, distance.unwrap_or(16.0).clamp(1.0, 100.0), limit)
                    .await
            }
            Move::Stay { near, range, time } => self.stay(near, range, time, frame).await,
            Move::Patrol(places, long) => {
                let places = self.eval(places, frame).await?.into_list();
                if places.is_empty() {
                    return Err("there are no places to go to".into());
                }
                self.rounds(long, frame, async |deadline| {
                    let mut reached = false;
                    for place in &places {
                        let at = self
                            .place_now(place)
                            .ok_or_else(|| missing(place, "a place"))?;
                        let walk = Walk {
                            range: Some(1.5),
                            dig: false,
                            limit: walk_limit
                                .min(deadline.saturating_duration_since(Instant::now())),
                        };
                        let halts = self.moves().halts.get();
                        reached |= self.body().go_to(&Value::Place(at), walk).await.is_ok();
                        if self.moves().halts.get() != halts || Instant::now() >= deadline {
                            return Ok(true);
                        }
                    }
                    Ok(reached)
                })
                .await
            }
            Move::Circle {
                around,
                radius,
                long,
            } => {
                let around = self.target(around, frame).await?;
                let radius = self
                    .optional_number(radius, frame)
                    .await?
                    .unwrap_or(5.0)
                    .clamp(1.0, 64.0);
                self.rounds(long, frame, async |deadline| {
                    self.circle(&around, radius, deadline).await
                })
                .await
            }
            Move::Dismount => self.body().dismount().await,
        }
    }

    /// Does something again and again. It gives whether any of it worked.
    async fn rounds(
        &self,
        long: &HowLong,
        frame: &Frame,
        round: impl AsyncFn(Instant) -> Did<bool>,
    ) -> Did {
        let mut time = FOREVER;
        let mut times = f64::INFINITY;
        match long {
            HowLong::Open => {}
            HowLong::Time(t) => time = span(&self.eval(t, frame).await?)?,
            HowLong::Times(n) => times = self.number(n, frame).await?.floor(),
        }
        let deadline = Instant::now() + time;
        let halts = self.moves().halts.get();
        let mut failed = 0;
        while times >= 1.0 && Instant::now() < deadline && self.moves().halts.get() == halts {
            if round(deadline).await? {
                failed = 0;
            } else {
                failed += 1;
                if failed == 3 {
                    return Err("couldn't find a way there".into());
                }
                sleep(Duration::from_millis(500)).await;
            }
            times -= 1.0;
            sleep(Duration::from_millis(50)).await;
        }
        Ok(())
    }

    async fn circle(&self, around: &Value, radius: f64, deadline: Instant) -> Did<bool> {
        let middle = |value| self.place_now(value).ok_or("it is gone");
        let start = self.body().position().ok_or("the bot isn't in a world")?;
        let centre = middle(around)?;
        let first = (start[2] - centre[2]).atan2(start[0] - centre[0]);
        let points = (std::f64::consts::TAU * radius / 3.0)
            .ceil()
            .clamp(8.0, 48.0);
        let halts = self.moves().halts.get();
        let mut reached = false;
        for i in 1..=points as i32 {
            let angle = first + std::f64::consts::TAU * f64::from(i) / points;
            // It may be walking about.
            let centre = middle(around)?;
            let area = Area::Column(
                whole(centre[0] + angle.cos() * radius),
                whole(centre[2] + angle.sin() * radius),
            );
            let limit =
                Duration::from_secs(20).min(deadline.saturating_duration_since(Instant::now()));
            reached |= self.body().go_to_area(area, false, limit).await.is_ok();
            if self.moves().halts.get() != halts || Instant::now() >= deadline {
                return Ok(true);
            }
        }
        Ok(reached)
    }

    async fn stay(&self, near: &Expr, range: &Expr, time: &Option<Expr>, frame: &Frame) -> Did {
        let near = self.target(near, frame).await?;
        let range = self.number(range, frame).await?.max(1.0);
        let time = self.optional_span(time, FOREVER, frame).await?;
        let started = Instant::now();
        let halts = self.moves().halts.get();
        let mut failed = 0;
        while started.elapsed() < time && self.moves().halts.get() == halts {
            let here = self.body().position().map_or(Value::None, Value::Place);
            let distance = self.distance(&here, &near);
            if distance.is_some_and(|d| d <= range) {
                failed = 0;
            } else {
                let walk = Walk {
                    // Not to the very edge, or it would have to go again soon.
                    range: Some((range * 0.7).max(1.0)),
                    dig: false,
                    limit: Duration::from_secs(20).min(time.saturating_sub(started.elapsed())),
                };
                let result = match distance {
                    Some(_) => self.body().go_to(&near, walk).await,
                    None => Err(format!("lost sight of {near}")),
                };
                match result {
                    Ok(()) => failed = 0,
                    Err(reason) => {
                        failed += 1;
                        if failed == 20 {
                            return Err(reason);
                        }
                    }
                }
            }
            sleep(Duration::from_millis(500).min(time.saturating_sub(started.elapsed()))).await;
        }
        Ok(())
    }

    pub(super) async fn world_value(&self, expr: &WorldExpr, frame: &Frame) -> Did<Value> {
        let number = |n: Option<f64>| n.map_or(Value::None, Value::Number);
        let text = |t: Option<&str>| t.map_or(Value::None, |t| Value::Text(t.to_owned()));
        Ok(match expr {
            WorldExpr::Offset(count, side, of) => {
                let count = self.number(count, frame).await?;
                let (at, yaw) = match of {
                    Expr::Bot => (
                        self.body().position().ok_or("the bot isn't in a world")?,
                        self.body().facing(None).map(|f| f[0]),
                    ),
                    of => {
                        let value = self.target(of, frame).await?;
                        let at = self
                            .place_now(&value)
                            .ok_or_else(|| missing(&value, "a place"))?;
                        (at, self.yaw_of(&value))
                    }
                };
                let turns = matches!(side, Side::Front | Side::Behind | Side::Left | Side::Right);
                if turns && yaw.is_none() {
                    return Err(
                        "a place has no front or sides. Use north, east, south or west".into(),
                    );
                }
                let step = step_from(yaw.unwrap_or_default(), *side);
                Value::Place([0, 1, 2].map(|i| at[i] + step[i] * count))
            }
            WorldExpr::Own(coord) => {
                let at = self.body().position().ok_or("the bot isn't in a world")?;
                Value::Number(at[*coord as usize])
            }
            WorldExpr::Exact(Coord::Yaw, of) => {
                let who = self.who(of, frame).await?;
                number(self.body().facing(who).map(|f| f[0].rem_euclid(360.0)))
            }
            WorldExpr::Exact(Coord::Pitch, of) => {
                let who = self.who(of, frame).await?;
                number(self.body().facing(who).map(|f| f[1]))
            }
            WorldExpr::Exact(coord, of) => {
                let value = self.eval(of, frame).await?;
                number(self.place_now(&value).map(|p| p[*coord as usize]))
            }
            WorldExpr::Middle(of) => {
                let [x, y, z] = self.spot_block(of, frame).await?.map(f64::from);
                Value::Place([x + 0.5, y, z + 0.5])
            }
            WorldExpr::Midpoint(a, b) => {
                let (a, b) = (self.spot(a, frame).await?, self.spot(b, frame).await?);
                Value::Place([0, 1, 2].map(|i| (a[i] + b[i]) / 2.0))
            }
            WorldExpr::FlatDistance(a, b) => {
                let (a, b) = (self.spot(a, frame).await?, self.spot(b, frame).await?);
                Value::Number((a[0] - b[0]).hypot(a[2] - b[2]))
            }
            WorldExpr::HeightDistance(a, b) => {
                let (a, b) = (self.spot(a, frame).await?, self.spot(b, frame).await?);
                Value::Number((a[1] - b[1]).abs())
            }
            WorldExpr::Direction(a, b) => {
                let (a, b) = (self.spot(a, frame).await?, self.spot(b, frame).await?);
                let (x, y, z) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
                text(if x.hypot(z) >= 0.5 {
                    Some(compass_name(yaw_towards(x, z)))
                } else if y.abs() < 0.5 {
                    None
                } else if y > 0.0 {
                    Some("up")
                } else {
                    Some("down")
                })
            }
            WorldExpr::Line(a, b) | WorldExpr::Box(a, b) => {
                let a = self.spot_block(a, frame).await?;
                let b = self.spot_block(b, frame).await?;
                let all = if matches!(expr, WorldExpr::Line(..)) {
                    line_between(a, b)?
                } else {
                    box_between(a, b)?
                };
                let mut blocks = Vec::with_capacity(all.len());
                for pos in all {
                    if let Some(name) = self.body().block_at(pos) {
                        blocks.push(Value::Block { pos, name });
                    }
                    self.breathe().await;
                }
                Value::List(blocks)
            }
            WorldExpr::Highest(at) => {
                let [x, _, z] = self.spot_block(at, frame).await?;
                self.body()
                    .highest_block(x, z)
                    .and_then(|pos| Some((pos, self.body().block_at(pos)?)))
                    .map_or(Value::None, |(pos, name)| Value::Block { pos, name })
            }
            WorldExpr::Biome(at) => {
                let pos = self.spot_block(at, frame).await?;
                text(
                    self.body()
                        .biome(pos)
                        .map(|b| b.replace('_', " "))
                        .as_deref(),
                )
            }
            WorldExpr::Light(light, at) => {
                let pos = self.spot_block(at, frame).await?;
                number(self.body().light(pos).map(|[sky, block]| {
                    f64::from(match light {
                        Light::Any => sky.max(block),
                        Light::Sky => sky,
                        Light::Block => block,
                    })
                }))
            }
            WorldExpr::Chunk(at) => {
                let [x, _, z] = self.spot_block(at, frame).await?;
                Value::Text(format!("{}, {}", x.div_euclid(16), z.div_euclid(16)))
            }
            WorldExpr::State(name, of) => {
                let name = self.eval(name, frame).await?.to_string();
                let name = name.trim().to_lowercase().replace(' ', "_");
                self.state(&name, of, frame).await?
            }
            WorldExpr::NamedState(name, of) => self.state(name, of, frame).await?,
            WorldExpr::Facing(Expr::Bot) => {
                text(self.body().facing(None).map(|f| main_direction(f[0])))
            }
            WorldExpr::Facing(of) => match self.target(of, frame).await? {
                Value::Entity(e) => {
                    text(self.body().facing(Some(e.id)).map(|f| main_direction(f[0])))
                }
                other => {
                    let pos = block_pos(&other)?;
                    text(self.body().block_state(pos, "facing").as_deref())
                }
            },
            WorldExpr::Ping(of) => {
                let name = match of {
                    Expr::Bot => self.body().username(),
                    of => self.eval(of, frame).await?.to_string(),
                };
                let players = self.body().online_players();
                let found = players.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name));
                number(found.map(|(_, ping)| f64::from(*ping)))
            }
            WorldExpr::TargetBlock => self
                .body()
                .target_block()
                .and_then(|pos| Some((pos, self.body().block_at(pos)?)))
                .map_or(Value::None, |(pos, name)| Value::Block { pos, name }),
            WorldExpr::TargetEntity => self
                .body()
                .target_entity()
                .map_or(Value::None, |e| Value::Entity(Box::new(e))),
            WorldExpr::Vehicle => self
                .body()
                .vehicle()
                .map_or(Value::None, |e| Value::Entity(Box::new(e))),
            WorldExpr::Fact(fact) => self.fact(*fact),
        })
    }

    fn fact(&self, fact: WorldFact) -> Value {
        let now = self.body().world_now();
        // Days start at six in the morning.
        let minutes = now.time.map(|t| (t % DAY + 6000) % DAY * 60 / 1000);
        let number = |n: Option<f64>| n.map_or(Value::None, Value::Number);
        match fact {
            WorldFact::Time => minutes.map_or(Value::None, |m| {
                Value::Text(format!("{}:{:02}", m / 60, m % 60))
            }),
            WorldFact::Hour => number(minutes.map(|m| m as f64 / 60.0)),
            WorldFact::Ticks => number(now.time.map(|t| (t % DAY) as f64)),
            WorldFact::Days => number(now.time.map(|t| (t / DAY) as f64)),
            WorldFact::Weather => Value::Text(
                match (now.raining, now.thundering) {
                    (_, true) => "thunder",
                    (true, _) => "rain",
                    _ => "clear",
                }
                .into(),
            ),
            WorldFact::Difficulty => now
                .difficulty
                .map_or(Value::None, |d| Value::Text(d.into())),
            WorldFact::OnlinePlayers => Value::List(
                self.body()
                    .online_players()
                    .into_iter()
                    .map(|(name, _)| Value::Text(name))
                    .collect(),
            ),
            WorldFact::ServerAddress => Value::Text(self.body().server_address()),
        }
    }

    /// Where something faces, if it does.
    fn yaw_of(&self, value: &Value) -> Option<f64> {
        match value {
            Value::Entity(e) => self.body().facing(Some(e.id)).map(|f| f[0]),
            Value::Block { pos, .. } => {
                let facing = self.body().block_state(*pos, "facing")?;
                let way = Compass::NAMES.iter().find(|(name, _)| *name == facing)?;
                Some(way.1.yaw())
            }
            _ => None,
        }
    }

    async fn state(&self, name: &str, of: &Expr, frame: &Frame) -> Did<Value> {
        let value = self.eval(of, frame).await?;
        if !value.is_set() {
            return Ok(Value::None);
        }
        let state = self.body().block_state(block_pos(&value)?, name);
        Ok(state.map_or(Value::None, state_value))
    }

    pub(super) async fn world_cond(&self, cond: &WorldCond, frame: &Frame) -> Did<bool> {
        Ok(match cond {
            WorldCond::Is(of, quality) => self.is(of, *quality, frame).await?,
            WorldCond::CanReach(target) => {
                let value = self.eval(target, frame).await?;
                value.is_set()
                    && match self.target(target, frame).await {
                        Ok(target) => self.body().can_reach(&target).await?,
                        Err(_) if matches!(value, Value::Text(_)) => false,
                        Err(e) => return Err(e),
                    }
            }
            WorldCond::Sky(sky) => {
                let now = self.body().world_now();
                // From when beds can be used until they can't.
                let night = now
                    .time
                    .map(|t| (12_542..23_460).contains(&(t % DAY)))
                    .ok_or("the server hasn't told the time yet")?;
                match sky {
                    Sky::Day => !night,
                    Sky::Night => night,
                    Sky::Raining => now.raining,
                    Sky::Thundering => now.thundering,
                    Sky::Clear => !now.raining,
                }
            }
        })
    }

    async fn is(&self, of: &Expr, quality: Quality, frame: &Frame) -> Did<bool> {
        use Quality as Q;
        match quality {
            Q::Solid
            | Q::Air
            | Q::Liquid
            | Q::Transparent
            | Q::Passable
            | Q::Loaded
            | Q::Grown
            | Q::Open
            | Q::Closed
            | Q::Powered
            | Q::Lit
            | Q::Waterlogged => {
                let value = self.eval(of, frame).await?;
                if !value.is_set() {
                    return Ok(false);
                }
                let pos = block_pos(&value)?;
                if quality == Q::Loaded {
                    return Ok(self.body().block_look(pos).is_some());
                }
                let state = |name| self.body().block_state(pos, name);
                let look = || self.body().block_look(pos).ok_or("that place isn't loaded");
                Ok(match quality {
                    Q::Solid => look()?.solid,
                    Q::Air => look()?.air,
                    Q::Liquid => look()?.liquid,
                    Q::Transparent => look()?.transparent,
                    Q::Passable => !look()?.solid,
                    Q::Grown => self
                        .body()
                        .block_age(pos)
                        .is_some_and(|(age, most)| age == most),
                    Q::Open => state("open").as_deref() == Some("true"),
                    Q::Closed => state("open").as_deref() == Some("false"),
                    Q::Powered => {
                        state("powered").as_deref() == Some("true")
                            || state("power").is_some_and(|p| p != "0")
                    }
                    Q::Lit => state("lit").as_deref() == Some("true"),
                    _ => state("waterlogged").as_deref() == Some("true"),
                })
            }
            Q::Online => {
                if matches!(of, Expr::Bot) {
                    return Ok(true);
                }
                let name = self.eval(of, frame).await?.to_string();
                let players = self.body().online_players();
                Ok(players.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)))
            }
            quality => {
                if quality == Q::Moving && matches!(of, Expr::Bot) && self.moves().walking.get() > 0
                {
                    return Ok(true);
                }
                let who = if matches!(of, Expr::Bot) {
                    None
                } else {
                    let value = self.eval(of, frame).await?;
                    if !value.is_set() {
                        return Ok(false);
                    }
                    Some(self.entity(of, frame).await?.id)
                };
                if let (Q::Moving | Q::Falling, Some(id)) = (quality, who) {
                    // Only comparing where it is a moment later tells.
                    let Some(before) = self.body().refresh(id) else {
                        return Ok(false);
                    };
                    sleep(Duration::from_millis(250)).await;
                    let Some(after) = self.body().refresh(id) else {
                        return Ok(false);
                    };
                    let moved = [0, 1, 2].map(|i| after.pos[i] - before.pos[i]);
                    return Ok(if quality == Q::Falling {
                        moved[1] < -0.3
                    } else {
                        moved.iter().any(|m| m.abs() > 0.02)
                    });
                }
                self.body()
                    .entity_is(who, quality)
                    .ok_or_else(|| "there is no way to tell".into())
            }
        }
    }
}
