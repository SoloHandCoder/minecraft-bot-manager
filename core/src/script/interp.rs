//! Runs a parsed script. Everything that touches the game goes through
//! [`Body`], so the language can be tested without a server.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::Arc,
    time::Duration,
};

use futures::{StreamExt, stream::FuturesUnordered};
use tokio::time::{sleep, timeout};

use super::{
    act_ast::*,
    ast::*,
    groups,
    item::Stack,
    names,
    value::{Entity, Trade, Value},
};

#[path = "act_run.rs"]
mod act_run;
pub use act_run::{ActBody, Deed, Happening, Pick};

/// Why something in the game couldn't be done, in words for the script writer.
pub type Did<T = ()> = Result<T, String>;

/// Something that happened to the bot.
#[derive(Clone, Debug)]
pub enum GameEvent {
    Chat { sender: String, message: String },
    Death,
    Damage(f32),
    PlayerJoin(String),
    PlayerQuit(String),
    Act(Arc<Happening>),
}

pub enum Wanted<'a> {
    Any,
    Kind(&'a str),
    Monster,
    Villager(Option<&'a str>),
    Dropped(Option<&'a str>),
}

pub struct Walk {
    pub range: Option<f64>,
    pub dig: bool,
    pub limit: Duration,
}

/// What a script can do with a bot.
#[allow(async_fn_in_trait)] // Scripts run on one thread, so `Send` isn't needed.
pub trait Body: ActBody {
    fn log(&self, text: String);
    /// The next thing that happens, or `None` once the bot has left.
    async fn next_event(&self) -> Option<GameEvent>;

    fn username(&self) -> String;
    /// Such as `overworld`.
    fn world(&self) -> Option<String>;
    fn position(&self) -> Option<[f64; 3]>;
    fn health(&self) -> Option<f64>;
    fn food(&self) -> Option<f64>;
    fn level(&self) -> Option<f64>;
    fn inventory(&self) -> Vec<(String, i32)>;
    fn held_item(&self) -> Option<(String, i32)>;
    fn has_room(&self) -> bool;
    fn block_at(&self, pos: [i32; 3]) -> Option<String>;
    /// Nearest first.
    fn find_blocks(&self, name: &str, range: f64, limit: usize) -> Vec<[i32; 3]>;
    /// Nearest first.
    fn find_entities(&self, wanted: Wanted, range: f64) -> Vec<Entity>;
    fn find_player(&self, name: &str) -> Option<Entity>;
    /// The entity as it is now, unless it is gone.
    fn refresh(&self, id: i32) -> Option<Entity>;
    fn entity_health(&self, id: i32) -> Option<f64>;

    async fn say(&self, text: &str) -> Did;
    async fn go_to(&self, target: &Value, walk: Walk) -> Did;
    async fn follow(&self, target: &Entity, distance: f64, time: Duration) -> Did;
    async fn stop_moving(&self);
    fn jump(&self);
    async fn look_at(&self, target: &Value) -> Did;
    async fn mine(&self, pos: [i32; 3]) -> Did;
    async fn use_on(&self, target: &Value) -> Did;
    async fn attack(&self, target: &Entity) -> Did;
    async fn hold(&self, item: &str) -> Did;
    async fn use_held(&self, time: Duration) -> Did;
    /// Drops up to `count`, or everything if no item is given.
    async fn drop(&self, item: Option<&str>, count: i32) -> Did<i32>;
    async fn open(&self, pos: [i32; 3]) -> Did;
    async fn close(&self);
    fn chest_items(&self) -> Did<Vec<(String, i32)>>;
    /// Moves up to `count` between the open chest and the bot.
    async fn move_items(&self, item: Option<&str>, count: i32, taking: bool) -> Did<i32>;
    async fn trades(&self, villager: &Entity) -> Did<Vec<Trade>>;
    /// Makes trades until `count` items were bought or sold; gives how many
    /// were.
    async fn trade(
        &self,
        villager: &Entity,
        item: &str,
        buying: bool,
        count: i32,
        max_price: Option<i32>,
    ) -> Did<i32>;
}

const DEFAULT_RANGE: f64 = 64.0;
const WALK_LIMIT: f64 = 120.0;
const TEXT_LIMIT: usize = 100_000;
const LIST_LIMIT: usize = 100_000;
const CALL_DEPTH: usize = 50;
/// How many events may be handled at the same time.
const BUSY_LIMIT: usize = 32;

enum Flow {
    Next,
    ExitLoop,
    Continue,
    Stop,
    StopScript,
    Return(Value),
}

type Later<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;
type List = Vec<(String, Value)>;

#[derive(Default)]
struct Vars {
    single: HashMap<String, Value>,
    lists: HashMap<String, List>,
}

/// One run of a trigger or function.
struct Frame {
    vars: RefCell<Vars>,
    event: Option<GameEvent>,
    loops: RefCell<Vec<(String, Value)>>,
    /// The reason the last action failed, if it did.
    failure: RefCell<Option<String>>,
    line: Cell<usize>,
    depth: usize,
}

impl Frame {
    fn new(event: Option<GameEvent>, depth: usize) -> Self {
        Self {
            vars: Default::default(),
            event,
            loops: Default::default(),
            failure: Default::default(),
            line: Cell::new(0),
            depth,
        }
    }
}

struct Run<'p, B> {
    program: &'p Program,
    body: &'p B,
    globals: RefCell<Vars>,
    steps: Cell<u32>,
    /// The last failure written to the log, to not repeat it in a loop.
    logged: RefCell<(usize, String)>,
}

/// Runs a script to its end. One that reacts to events ends only when a line
/// says so or the bot leaves.
pub async fn run<B: Body>(program: &Program, body: &B) {
    let run = &Run {
        program,
        body,
        globals: Default::default(),
        steps: Cell::new(0),
        logged: Default::default(),
    };
    let mut running: FuturesUnordered<Later<bool>> = FuturesUnordered::new();
    let mut waits_for_events = false;
    body.listen(program.triggers.iter().fold(0, |all, t| match t.event {
        Event::Act(event) => all | event.bit(),
        _ => all,
    }));
    for trigger in &program.triggers {
        match trigger.event {
            Event::Start => running.push(Box::pin(run.trigger(trigger, None))),
            Event::Every(seconds) => running.push(Box::pin(async move {
                loop {
                    if run.trigger(trigger, None).await {
                        return true;
                    }
                    sleep(Duration::from_secs_f64(seconds)).await;
                }
            })),
            Event::Act(event) if event.is_checked_for() => {
                running.push(Box::pin(run.look_out(trigger, event)));
            }
            _ => waits_for_events = true,
        }
    }
    loop {
        tokio::select! {
            Some(stop_script) = running.next() => {
                if stop_script {
                    return;
                }
            }
            event = body.next_event(), if waits_for_events => {
                let Some(event) = event else { return };
                for trigger in &program.triggers {
                    if matches(trigger, &event) && running.len() < BUSY_LIMIT {
                        running.push(Box::pin(run.trigger(trigger, Some(event.clone()))));
                    }
                }
            }
            else => return,
        }
    }
}

fn matches(trigger: &Trigger, event: &GameEvent) -> bool {
    let wanted = trigger.event;
    if let (Event::Act(wanted), GameEvent::Act(event)) = (wanted, event) {
        return event.is(wanted, &trigger.about);
    }
    matches!(
        (wanted, event),
        (Event::Chat, GameEvent::Chat { .. })
            | (Event::Death, GameEvent::Death)
            | (Event::Damage, GameEvent::Damage(_))
            | (Event::PlayerJoin, GameEvent::PlayerJoin(_))
            | (Event::PlayerQuit, GameEvent::PlayerQuit(_))
    )
}

fn span(value: &Value) -> Did<Duration> {
    value
        .number()
        .filter(|n| *n >= 0.0)
        .map(|n| Duration::from_secs_f64(n.min(86_400.0 * 7.0)))
        .ok_or_else(|| format!("{value} isn't a length of time"))
}

fn whole(value: f64) -> i32 {
    // `as` keeps within what fits.
    value.floor() as i32
}

fn block_pos(value: &Value) -> Did<[i32; 3]> {
    match value {
        Value::Block { pos, .. } => Ok(*pos),
        other => other
            .place()
            .map(|p| p.map(whole))
            .ok_or_else(|| missing(other, "a block or place")),
    }
}

fn missing(value: &Value, wanted: &str) -> String {
    if value.is_set() {
        format!("{value} isn't {wanted}")
    } else {
        format!("found nothing where {wanted} was needed")
    }
}

fn item_name(value: &Value) -> Did<String> {
    let name = match value {
        Value::Text(t) => names::exact(t),
        other => other.kind().map(str::to_owned),
    };
    name.filter(|n| names::is_item(n))
        .ok_or_else(|| missing(value, "an item"))
}

/// The number written before an item, or 1.
fn item_count(value: &Value) -> i32 {
    match value {
        Value::Item(_, n) => (*n).max(0),
        Value::Stack(s) => s.count,
        _ => 1,
    }
}

impl<'p, B: Body> Run<'p, B> {
    /// Returns true if the whole script should stop.
    async fn trigger(&self, trigger: &'p Trigger, event: Option<GameEvent>) -> bool {
        let frame = Frame::new(event, 0);
        matches!(self.lines(&trigger.body, &frame).await, Flow::StopScript)
    }

    /// Lets events and the Stop button in, even in a loop that never waits.
    async fn breathe(&self) {
        let steps = self.steps.get().wrapping_add(1);
        self.steps.set(steps);
        if steps.is_multiple_of(128) {
            tokio::task::yield_now().await;
        }
    }

    fn lines<'a>(&'a self, lines: &'a [Line], frame: &'a Frame) -> Later<'a, Flow> {
        Box::pin(async move {
            for line in lines {
                self.breathe().await;
                frame.line.set(line.number);
                match self.line(&line.kind, frame).await {
                    Ok(Flow::Next) => {}
                    Ok(flow) => return flow,
                    Err(reason) => {
                        self.failed(frame, line.number, reason);
                        // Keeps a loop around a failing line from racing.
                        sleep(Duration::from_millis(50)).await;
                    }
                }
            }
            Flow::Next
        })
    }

    fn failed(&self, frame: &Frame, line: usize, reason: String) {
        let mut logged = self.logged.borrow_mut();
        if *logged != (line, reason.clone()) {
            self.body.log(format!("Line {line}: {reason}"));
            *logged = (line, reason.clone());
        }
        *frame.failure.borrow_mut() = Some(reason);
    }

    async fn line(&self, statement: &Statement, frame: &Frame) -> Did<Flow> {
        use Statement as S;
        match statement {
            S::If(branches, otherwise) => {
                for (condition, body) in branches {
                    if self.cond(condition, frame).await? {
                        return Ok(self.lines(body, frame).await);
                    }
                }
                return Ok(self.lines(otherwise, frame).await);
            }
            S::While(condition, body) => {
                let mut index = 0u64;
                while self.cond(condition, frame).await? {
                    index += 1;
                    let value = Value::Number(index as f64);
                    match self.turn(body, frame, index.to_string(), value).await {
                        Flow::ExitLoop => break,
                        Flow::Next | Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                    self.breathe().await;
                }
                return Ok(Flow::Next);
            }
            S::LoopTimes(times, body) => {
                let times = self.number(times, frame).await?;
                let mut index = 0u64;
                while (index as f64) < times.floor() {
                    index += 1;
                    let value = Value::Number(index as f64);
                    match self.turn(body, frame, index.to_string(), value).await {
                        Flow::ExitLoop => break,
                        Flow::Next | Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                    self.breathe().await;
                }
                return Ok(Flow::Next);
            }
            S::LoopList(list, body) => {
                for (index, value) in self.entries(list, frame).await? {
                    match self.turn(body, frame, index, value).await {
                        Flow::ExitLoop => break,
                        Flow::Next | Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                    self.breathe().await;
                }
                return Ok(Flow::Next);
            }
            S::Require(condition) => {
                return Ok(if self.cond(condition, frame).await? {
                    Flow::Next
                } else {
                    Flow::Stop
                });
            }
            S::ExitLoop => return Ok(Flow::ExitLoop),
            S::Continue => return Ok(Flow::Continue),
            S::Stop => return Ok(Flow::Stop),
            S::StopScript => return Ok(Flow::StopScript),
            S::Return(value) => {
                let value = match value {
                    Some(value) => self.eval(value, frame).await?,
                    None => Value::None,
                };
                return Ok(Flow::Return(value));
            }
            S::Set(var, value) => {
                let entries = self.entries(value, frame).await?;
                self.set(var, entries, frame).await?;
                return Ok(Flow::Next);
            }
            S::Add(value, var) => {
                let value = self.eval(value, frame).await?;
                self.add(var, value, frame).await?;
                return Ok(Flow::Next);
            }
            S::Remove(value, var) => {
                let value = self.eval(value, frame).await?;
                self.remove(var, &value, frame).await?;
                return Ok(Flow::Next);
            }
            S::Delete(var) => {
                self.set(var, vec![], frame).await?;
                return Ok(Flow::Next);
            }
            S::Print(value) => {
                let text = self.eval(value, frame).await?.to_string();
                self.body.log(text);
                return Ok(Flow::Next);
            }
            S::Wait(time) => {
                let time = span(&self.eval(time, frame).await?)?;
                sleep(time).await;
                return Ok(Flow::Next);
            }
            S::Call(call) => {
                self.eval(call, frame).await?;
                return Ok(Flow::Next);
            }
            // The rest are actions, which `it worked` is about.
            action => self.act(action, frame).await?,
        }
        *frame.failure.borrow_mut() = None;
        Ok(Flow::Next)
    }

    /// Once around a loop.
    async fn turn(&self, body: &[Line], frame: &Frame, index: String, value: Value) -> Flow {
        frame.loops.borrow_mut().push((index, value));
        let flow = self.lines(body, frame).await;
        frame.loops.borrow_mut().pop();
        flow
    }

    async fn act(&self, action: &Statement, frame: &Frame) -> Did {
        use Statement as S;
        let body = self.body;
        match action {
            S::Say(text) => {
                let text = self.eval(text, frame).await?.to_string();
                body.say(&text).await
            }
            S::Whisper(text, to) => {
                let text = self.eval(text, frame).await?;
                let to = self.eval(to, frame).await?;
                if !to.is_set() {
                    return Err("there is nobody to send this to".into());
                }
                body.say(&format!("/msg {to} {text}")).await
            }
            S::WaitUntil(condition, limit) => {
                let limit = match limit {
                    Some(limit) => Some(span(&self.eval(limit, frame).await?)?),
                    None => None,
                };
                let wait = async {
                    while !self.cond(condition, frame).await? {
                        sleep(Duration::from_millis(100)).await;
                    }
                    Ok(())
                };
                match limit {
                    Some(limit) => timeout(limit, wait)
                        .await
                        .unwrap_or_else(|_| Err("waited, but it didn't happen".into())),
                    None => wait.await,
                }
            }
            S::GoTo {
                target,
                range,
                dig,
                limit,
            } => {
                let target = self.target(target, frame).await?;
                let range = self.optional_number(range, frame).await?;
                let limit = match limit {
                    Some(limit) => span(&self.eval(limit, frame).await?)?,
                    None => Duration::from_secs_f64(WALK_LIMIT),
                };
                let walk = Walk {
                    range,
                    dig: *dig,
                    limit,
                };
                body.go_to(&target, walk).await?;
                self.arrived();
                Ok(())
            }
            S::Follow {
                target,
                distance,
                time,
            } => {
                let target = self.entity(target, frame).await?;
                let distance = self.optional_number(distance, frame).await?.unwrap_or(3.0);
                let time = match time {
                    Some(time) => span(&self.eval(time, frame).await?)?,
                    None => Duration::from_secs(86_400 * 365),
                };
                body.follow(&target, distance.max(1.0), time).await
            }
            S::StopMoving => {
                body.stop_moving().await;
                Ok(())
            }
            S::Jump => {
                body.jump();
                Ok(())
            }
            S::LookAt(target) => {
                let target = self.target(target, frame).await?;
                body.look_at(&target).await
            }
            S::Mine(target) => {
                let blocks = self.eval(target, frame).await?.into_list();
                if blocks.is_empty() {
                    return Err("found nothing to break".into());
                }
                for block in blocks {
                    body.mine(block_pos(&block)?).await?;
                }
                Ok(())
            }
            S::Use(target) => {
                let target = self.target(target, frame).await?;
                body.use_on(&target).await
            }
            S::Attack(target) => {
                let target = self.entity(target, frame).await?;
                body.attack(&target).await
            }
            S::Collect(range) => {
                let range = self.optional_number(range, frame).await?.unwrap_or(16.0);
                self.collect(range).await
            }
            S::Hold(item) => {
                let item = self.eval(item, frame).await?;
                if let Value::Stack(stack) = &item
                    && stack.slot.is_some()
                {
                    return body.perform(Deed::Hold(Pick::new(&item)?)).await;
                }
                body.hold(&item_name(&item)?).await
            }
            S::Eat(item) => {
                let item = item_name(&self.eval(item, frame).await?)?;
                body.hold(&item).await?;
                body.use_held(Duration::from_millis(1800)).await
            }
            S::UseHeld => body.use_held(Duration::from_millis(200)).await,
            S::Drop(what) => {
                if let Amount::Some(item) = what
                    && let Some(slot) = self.own_slot(&self.eval(item, frame).await?)
                {
                    return body.perform(Deed::DropSlot(slot)).await;
                }
                let (item, count) = self.amount(what, frame).await?;
                let dropped = body
                    .drop(item.as_deref(), count.unwrap_or(i32::MAX))
                    .await?;
                enough(dropped, count, "dropped")
            }
            S::Open(target) => {
                let target = self.eval(target, frame).await?;
                if act_run::opens_by_hand(&target) {
                    let pos = block_pos(&target)?;
                    return body
                        .perform(Deed::Switch {
                            pos,
                            on: Some(true),
                        })
                        .await;
                }
                body.open(block_pos(&target)?).await
            }
            S::CloseChest => {
                body.close().await;
                Ok(())
            }
            S::Take(what) | S::Put(what) => {
                let taking = matches!(action, S::Take(_));
                let (item, count) = self.amount(what, frame).await?;
                let moved = body
                    .move_items(item.as_deref(), count.unwrap_or(i32::MAX), taking)
                    .await?;
                enough(moved, count, "moved")
            }
            S::Buy {
                what,
                from,
                max_price,
            } => {
                let max_price = self.optional_number(max_price, frame).await?.map(whole);
                self.trade(what, from, true, max_price, frame).await
            }
            S::Sell { what, to } => self.trade(what, to, false, None, frame).await,
            S::Act(effect) => self.act_ours(effect, frame).await,
            _ => unreachable!("handled by `line`"),
        }
    }

    async fn trade(
        &self,
        what: &Amount,
        villager: &Expr,
        buying: bool,
        max_price: Option<i32>,
        frame: &Frame,
    ) -> Did {
        let (item, count) = self.amount(what, frame).await?;
        let item = item.ok_or("say which item to trade")?;
        let villager = self.entity(villager, frame).await?;
        let limit = count.unwrap_or(i32::MAX);
        let traded = self
            .body
            .trade(&villager, &item, buying, limit, max_price)
            .await?;
        let done = if buying { "bought" } else { "sold" };
        enough(traded, count, done)
    }

    async fn collect(&self, range: f64) -> Did {
        let mut tried = Vec::new();
        loop {
            let items = self.body.find_entities(Wanted::Dropped(None), range);
            // Each one is only tried once, or one out of reach would hold
            // everything up.
            let Some(item) = items.into_iter().find(|i| !tried.contains(&i.id)) else {
                return Ok(());
            };
            tried.push(item.id);
            let walk = Walk {
                range: Some(1.0),
                dig: false,
                limit: Duration::from_secs(20),
            };
            // It may be picked up by someone else on the way, which is fine.
            let _ = self.body.go_to(&Value::Entity(Box::new(item)), walk).await;
            sleep(Duration::from_millis(300)).await;
        }
    }

    async fn amount(&self, what: &Amount, frame: &Frame) -> Did<(Option<String>, Option<i32>)> {
        Ok(match what {
            Amount::Everything => (None, None),
            Amount::AllOf(item) => (Some(item_name(&self.eval(item, frame).await?)?), None),
            Amount::Some(item) => {
                let value = self.eval(item, frame).await?;
                (Some(item_name(&value)?), Some(item_count(&value)))
            }
        })
    }

    /// Something to go to or look at. A text is the name of a player.
    async fn target(&self, expr: &Expr, frame: &Frame) -> Did<Value> {
        let value = self.eval(expr, frame).await?;
        match value {
            Value::Text(name) => self
                .body
                .find_player(&name)
                .map(|e| Value::Entity(Box::new(e)))
                .ok_or(format!("can't see a player called {name}")),
            Value::Place(_) | Value::Block { .. } | Value::Entity(_) => Ok(value),
            Value::List(mut list) if !list.is_empty() => Ok(list.swap_remove(0)),
            other => Err(missing(&other, "a place, block, mob or player")),
        }
    }

    async fn entity(&self, expr: &Expr, frame: &Frame) -> Did<Entity> {
        match self.target(expr, frame).await? {
            Value::Entity(e) => Ok(*e),
            other => Err(missing(&other, "a mob or player")),
        }
    }

    async fn number(&self, expr: &Expr, frame: &Frame) -> Did<f64> {
        let value = self.eval(expr, frame).await?;
        value.number().ok_or_else(|| missing(&value, "a number"))
    }

    async fn optional_number(&self, expr: &Option<Expr>, frame: &Frame) -> Did<Option<f64>> {
        match expr {
            Some(expr) => self.number(expr, frame).await.map(Some),
            None => Ok(None),
        }
    }

    fn text<'a>(&'a self, parts: &'a [Part], frame: &'a Frame) -> Later<'a, Did<String>> {
        Box::pin(async move {
            let mut text = String::new();
            for part in parts {
                match part {
                    Part::Fixed(fixed) => text.push_str(fixed),
                    Part::Expr(expr) => {
                        text.push_str(&self.eval(expr, frame).await?.to_string());
                    }
                }
                if text.len() > TEXT_LIMIT {
                    return Err("this text has become too long".into());
                }
            }
            Ok(text)
        })
    }

    async fn var_name(&self, var: &VarRef, frame: &Frame) -> Did<Vec<String>> {
        let mut name = Vec::with_capacity(var.parts.len());
        for part in &var.parts {
            name.push(self.text(part, frame).await?.to_lowercase());
        }
        Ok(name)
    }

    fn vars<'a>(&'a self, var: &VarRef, frame: &'a Frame) -> &'a RefCell<Vars> {
        if var.local {
            &frame.vars
        } else {
            &self.globals
        }
    }

    async fn get(&self, var: &VarRef, frame: &Frame) -> Did<Value> {
        let mut name = self.var_name(var, frame).await?;
        let vars = self.vars(var, frame).borrow();
        if var.list {
            let list = vars.lists.get(&name.join("::"));
            return Ok(Value::List(
                list.map(|l| l.iter().map(|(_, v)| v.clone()).collect())
                    .unwrap_or_default(),
            ));
        }
        let last = name.pop().expect("names have at least one part");
        Ok(if name.is_empty() {
            vars.single.get(&last).cloned()
        } else {
            vars.lists
                .get(&name.join("::"))
                .and_then(|l| l.iter().find(|(k, _)| *k == last))
                .map(|(_, v)| v.clone())
        }
        .unwrap_or(Value::None))
    }

    async fn set(&self, var: &VarRef, entries: List, frame: &Frame) -> Did {
        let mut name = self.var_name(var, frame).await?;
        let mut vars = self.vars(var, frame).borrow_mut();
        if var.list {
            if entries.len() > LIST_LIMIT {
                return Err("this list has become too long".into());
            }
            let name = name.join("::");
            if entries.is_empty() {
                vars.lists.remove(&name);
            } else {
                vars.lists.insert(name, entries);
            }
            return Ok(());
        }
        let value = match entries.len() {
            0 => Value::None,
            1 => entries.into_iter().next().expect("counted").1,
            _ => return Err("this holds one value. Use a list, such as {names::*}".into()),
        };
        let last = name.pop().expect("names have at least one part");
        if name.is_empty() {
            if value.is_set() {
                vars.single.insert(last, value);
            } else {
                vars.single.remove(&last);
            }
            return Ok(());
        }
        let list = vars.lists.entry(name.join("::")).or_default();
        let at = list.iter().position(|(k, _)| *k == last);
        match (at, value.is_set()) {
            (Some(i), true) => list[i].1 = value,
            (Some(i), false) => {
                list.remove(i);
            }
            (None, true) if list.len() >= LIST_LIMIT => {
                return Err("this list has become too long".into());
            }
            (None, true) => list.push((last, value)),
            (None, false) => {}
        }
        Ok(())
    }

    async fn add(&self, var: &VarRef, value: Value, frame: &Frame) -> Did {
        if var.list {
            let name = self.var_name(var, frame).await?.join("::");
            let mut vars = self.vars(var, frame).borrow_mut();
            let list = vars.lists.entry(name).or_default();
            let mut next = list
                .iter()
                .filter_map(|(k, _)| k.parse::<u64>().ok())
                .max()
                .unwrap_or(0);
            for value in value.into_list() {
                if list.len() >= LIST_LIMIT {
                    return Err("this list has become too long".into());
                }
                next += 1;
                list.push((next.to_string(), value));
            }
            return Ok(());
        }
        let old = self.get(var, frame).await?;
        let new = if old.is_set() {
            math(&old, '+', &value)?
        } else {
            value
        };
        self.set(var, vec![("1".into(), new)], frame).await
    }

    async fn remove(&self, var: &VarRef, value: &Value, frame: &Frame) -> Did {
        if var.list {
            let name = self.var_name(var, frame).await?.join("::");
            let mut vars = self.vars(var, frame).borrow_mut();
            if let Some(list) = vars.lists.get_mut(&name) {
                for value in value.clone().into_list() {
                    if let Some(i) = list.iter().position(|(_, v)| v.same(&value)) {
                        list.remove(i);
                    }
                }
            }
            return Ok(());
        }
        let old = match self.get(var, frame).await? {
            Value::None => Value::Number(0.0),
            old => old,
        };
        let new = math(&old, '-', value)?;
        self.set(var, vec![("1".into(), new)], frame).await
    }

    /// The values of a list with their indexes.
    async fn entries(&self, expr: &Expr, frame: &Frame) -> Did<List> {
        if let Expr::Var(var) = expr
            && var.list
        {
            let name = self.var_name(var, frame).await?.join("::");
            let vars = self.vars(var, frame).borrow();
            return Ok(vars.lists.get(&name).cloned().unwrap_or_default());
        }
        let values = self.eval(expr, frame).await?.into_list();
        Ok(values
            .into_iter()
            .enumerate()
            .map(|(i, v)| ((i + 1).to_string(), v))
            .collect())
    }

    fn eval<'a>(&'a self, expr: &'a Expr, frame: &'a Frame) -> Later<'a, Did<Value>> {
        Box::pin(self.eval_now(expr, frame))
    }

    async fn eval_now(&self, expr: &Expr, frame: &Frame) -> Did<Value> {
        let body = self.body;
        let maybe = |v: Option<Value>| v.unwrap_or(Value::None);
        Ok(match expr {
            Expr::Const(value) => value.clone(),
            Expr::Text(parts) => Value::Text(self.text(parts, frame).await?),
            Expr::Var(var) => self.get(var, frame).await?,
            Expr::Math(a, op, b) => {
                let a = self.eval(a, frame).await?;
                let b = self.eval(b, frame).await?;
                math(&a, *op, &b)?
            }
            Expr::Span(number, unit) => Value::Span(self.number(number, frame).await? * unit),
            Expr::Items(count, name) => {
                Value::Item(name.clone(), whole(self.number(count, frame).await?))
            }
            Expr::Place(axes) => {
                let mut place = [0.0; 3];
                for (to, axis) in place.iter_mut().zip(axes.iter()) {
                    *to = self.number(axis, frame).await?;
                }
                Value::Place(place)
            }
            Expr::Many(items) => {
                let mut list = Vec::new();
                for item in items {
                    list.extend(self.eval(item, frame).await?.into_list());
                }
                Value::List(list)
            }
            Expr::Bot => maybe(body.position().map(Value::Place)),
            Expr::EventValue(EventValue::World) => maybe(body.world().map(Value::Text)),
            Expr::EventValue(which) => match (which, &frame.event) {
                (EventValue::Message, Some(GameEvent::Chat { message, .. })) => {
                    Value::Text(message.clone())
                }
                (EventValue::Player, Some(GameEvent::Chat { sender, .. })) => {
                    Value::Text(sender.clone())
                }
                (
                    EventValue::Player,
                    Some(GameEvent::PlayerJoin(name) | GameEvent::PlayerQuit(name)),
                ) => Value::Text(name.clone()),
                (EventValue::Damage, Some(GameEvent::Damage(n))) => Value::Number((*n).into()),
                _ => Value::None,
            },
            Expr::LoopValue(depth) => {
                maybe(frame.loops.borrow().get(*depth).map(|(_, v)| v.clone()))
            }
            Expr::LoopIndex(depth) => maybe(
                frame
                    .loops
                    .borrow()
                    .get(*depth)
                    .map(|(i, _)| i.parse().map_or(Value::Text(i.clone()), Value::Number)),
            ),
            Expr::Nearest(what, range) => {
                let found = self.find(what, range, 1, frame).await?;
                maybe(found.into_iter().next())
            }
            Expr::All(what, range) => Value::List(self.find(what, range, 1024, frame).await?),
            Expr::Player(name) => {
                let name = self.eval(name, frame).await?.to_string();
                maybe(body.find_player(&name).map(|e| Value::Entity(Box::new(e))))
            }
            Expr::BlockAt(place) => {
                let pos = block_pos(&self.eval(place, frame).await?)?;
                maybe(body.block_at(pos).map(|name| Value::Block { pos, name }))
            }
            Expr::Above(place, height) => {
                let value = self.eval(place, frame).await?;
                let place = value.place().ok_or_else(|| missing(&value, "a place"))?;
                Value::Place([place[0], place[1] + height, place[2]])
            }
            Expr::Distance(a, b) => {
                let a = self.eval(a, frame).await?;
                let b = self.eval(b, frame).await?;
                maybe(self.distance(&a, &b).map(Value::Number))
            }
            Expr::Random(low, high, is_whole) => {
                let low = self.number(low, frame).await?;
                let high = self.number(high, frame).await?;
                let (low, high) = (low.min(high), low.max(high));
                let random = rand::random::<f64>();
                Value::Number(if *is_whole {
                    let (low, high) = (low.ceil(), high.floor());
                    (low + (random * (high - low + 1.0)).floor()).min(high)
                } else {
                    low + random * (high - low)
                })
            }
            Expr::RandomOf(list) => {
                let mut list = self.eval(list, frame).await?.into_list();
                if list.is_empty() {
                    Value::None
                } else {
                    list.swap_remove(rand::random_range(0..list.len()))
                }
            }
            Expr::CountCarried(item) => {
                let item = item_name(&self.eval(item, frame).await?)?;
                Value::Number(count(&body.inventory(), &item).into())
            }
            Expr::CountInChest(item) => {
                let item = item_name(&self.eval(item, frame).await?)?;
                Value::Number(count(&body.chest_items()?, &item).into())
            }
            Expr::Size(list) => {
                Value::Number(self.eval(list, frame).await?.into_list().len() as f64)
            }
            Expr::ChestItems => stacks(body.chest_slots()?.into_iter().flatten()),
            Expr::Trades(villager) => {
                let villager = self.entity(villager, frame).await?;
                let trades = body.trades(&villager).await?;
                Value::List(
                    trades
                        .into_iter()
                        .map(|t| Value::Trade(Box::new(t)))
                        .collect(),
                )
            }
            Expr::FailureReason => maybe(frame.failure.borrow().clone().map(Value::Text)),
            Expr::Prop(prop, of) if matches!(**of, Expr::Bot) => self.bot_prop(*prop)?,
            Expr::Prop(prop, of) => {
                let of = self.eval(of, frame).await?;
                self.prop(*prop, of)
            }
            Expr::Call(name, args) => {
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.eval(arg, frame).await?);
                }
                self.call(name, values, frame).await?
            }
            Expr::Act(ours) => self.act_value(ours, frame).await?,
        })
    }

    async fn call(&self, name: &str, args: Vec<Value>, frame: &Frame) -> Did<Value> {
        // Functions written in the script win over the built-in ones.
        if let Some(function) = self.program.functions.iter().find(|f| f.name == name) {
            if frame.depth >= CALL_DEPTH {
                return Err(format!("{name} calls itself too many times"));
            }
            let inner = Frame::new(None, frame.depth + 1);
            {
                let mut vars = inner.vars.borrow_mut();
                for (param, value) in function.params.iter().zip(args) {
                    match value {
                        Value::List(list) => {
                            let list = list
                                .into_iter()
                                .enumerate()
                                .map(|(i, v)| ((i + 1).to_string(), v))
                                .collect();
                            vars.lists.insert(param.clone(), list);
                        }
                        value => {
                            vars.single.insert(param.clone(), value);
                        }
                    }
                }
            }
            return Ok(match self.lines(&function.body, &inner).await {
                Flow::Return(value) => value,
                _ => Value::None,
            });
        }
        let mut numbers = Vec::with_capacity(args.len());
        for arg in &args {
            numbers.push(arg.number().ok_or_else(|| missing(arg, "a number"))?);
        }
        Ok(Value::Number(match (name, numbers.as_slice()) {
            ("round", [n]) => n.round(),
            ("floor", [n]) => n.floor(),
            ("ceil", [n]) => n.ceil(),
            ("abs", [n]) => n.abs(),
            ("sqrt", [n]) if *n >= 0.0 => n.sqrt(),
            ("sqrt", [_]) => return Err("negative numbers have no square root".into()),
            ("min", [a, b]) => a.min(*b),
            ("max", [a, b]) => a.max(*b),
            ("mod", [_, 0.0]) => return Err("can't divide by 0".into()),
            ("mod", [a, b]) => a.rem_euclid(*b),
            _ => unreachable!("the parser checked this"),
        }))
    }

    async fn find(
        &self,
        what: &Find,
        range: &Option<Box<Expr>>,
        limit: usize,
        frame: &Frame,
    ) -> Did<Vec<Value>> {
        let range = match range {
            Some(range) => self.number(range, frame).await?,
            None => DEFAULT_RANGE,
        };
        let blocks = |name: &str| -> Vec<Value> {
            self.body
                .find_blocks(name, range, limit)
                .into_iter()
                .map(|pos| Value::Block {
                    pos,
                    // A group has blocks of several kinds.
                    name: name
                        .starts_with('#')
                        .then(|| self.body.block_at(pos))
                        .flatten()
                        .unwrap_or_else(|| name.to_owned()),
                })
                .collect()
        };
        let entities = |wanted: Wanted| -> Vec<Value> {
            let mut found = self.body.find_entities(wanted, range);
            found.truncate(limit);
            found
                .into_iter()
                .map(|e| Value::Entity(Box::new(e)))
                .collect()
        };
        Ok(match what {
            Find::Block(name) => blocks(name),
            Find::Entity(None) => entities(Wanted::Any),
            Find::Entity(Some(kind)) => entities(Wanted::Kind(kind)),
            Find::Monster => entities(Wanted::Monster),
            Find::Villager(job) => entities(Wanted::Villager(job.as_deref())),
            Find::Dropped(item) => entities(Wanted::Dropped(item.as_deref())),
            Find::Named(name) => {
                let value = self.eval(name, frame).await?;
                let name = match &value {
                    Value::Text(t) => names::exact(t),
                    other => other.kind().map(str::to_owned),
                };
                match name {
                    Some(name) if names::is_block(&name) => blocks(&name),
                    Some(name) if names::is_entity(&name) => entities(Wanted::Kind(&name)),
                    _ => return Err(missing(&value, "a kind of block or mob")),
                }
            }
        })
    }

    fn distance(&self, a: &Value, b: &Value) -> Option<f64> {
        let (a, b) = (self.place_now(a)?, self.place_now(b)?);
        Some(
            a.iter()
                .zip(b)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                .sqrt(),
        )
    }

    /// Where something is now, since mobs and players move.
    fn place_now(&self, value: &Value) -> Option<[f64; 3]> {
        match value {
            Value::Entity(e) => Some(self.body.refresh(e.id)?.pos),
            Value::Text(name) => Some(self.body.find_player(name)?.pos),
            other => other.place(),
        }
    }

    fn bot_prop(&self, prop: Prop) -> Did<Value> {
        let body = self.body;
        let number = |n: Option<f64>| n.map_or(Value::None, Value::Number);
        let axis = |i: usize| number(body.position().map(|p| p[i].floor()));
        Ok(match prop {
            Prop::Health => number(body.health()),
            Prop::Food => number(body.food()),
            Prop::Level => number(body.level()),
            Prop::Position => body.position().map_or(Value::None, Value::Place),
            Prop::X => axis(0),
            Prop::Y => axis(1),
            Prop::Z => axis(2),
            Prop::Name => Value::Text(body.username()),
            Prop::World => body.world().map_or(Value::None, Value::Text),
            Prop::Inventory => stacks(body.stacks()),
            Prop::HeldItem => stack(body.worn(None, Gear::Hand)),
            Prop::Act(prop) => return Ok(self.ours_of_bot(prop)),
            _ => return Err("the bot doesn't have that".into()),
        })
    }

    fn prop(&self, prop: Prop, of: Value) -> Value {
        let axis = |i: usize| self.place_now(&of).map(|p| Value::Number(p[i].floor()));
        let item = |(name, n): &(String, i32)| Value::Item(name.clone(), *n);
        let found = match (prop, &of) {
            (Prop::Health, Value::Entity(e)) => self.body.entity_health(e.id).map(Value::Number),
            (Prop::Position, _) => self.place_now(&of).map(Value::Place),
            (Prop::X, _) => axis(0),
            (Prop::Y, _) => axis(1),
            (Prop::Z, _) => axis(2),
            (Prop::Name, Value::Entity(_) | Value::Text(_)) => Some(Value::Text(of.to_string())),
            (Prop::Act(prop), _) => Some(self.ours_of(prop, &of)),
            (Prop::HeldItem, _) => Some(self.ours_of(ActProp::Worn(Gear::Hand), &of)),
            (Prop::Name | Prop::Type, _) => of.kind().map(|k| Value::Kind(k.to_owned())),
            (Prop::Amount, Value::Item(_, n)) => Some(Value::Number((*n).into())),
            (Prop::Amount, Value::Stack(s)) => Some(Value::Number(s.count.into())),
            (Prop::Amount, Value::Entity(e)) => {
                e.item.as_ref().map(|(_, n)| Value::Number((*n).into()))
            }
            (Prop::Amount, Value::List(l)) => Some(Value::Number(l.len() as f64)),
            (Prop::Profession, Value::Entity(e)) => e
                .profession
                .as_ref()
                .map(|p| Value::Text(p.replace('_', " "))),
            (Prop::Result, Value::Trade(t)) => Some(item(&t.result)),
            (Prop::Price, Value::Trade(t)) => Some(item(&t.price)),
            (Prop::Left, Value::Trade(t)) => Some(Value::Number(t.left.into())),
            (Prop::Length, Value::Text(t)) => Some(Value::Number(t.chars().count() as f64)),
            (Prop::Lowercase, Value::Text(t)) => Some(Value::Text(t.to_lowercase())),
            (Prop::Uppercase, Value::Text(t)) => Some(Value::Text(t.to_uppercase())),
            _ => None,
        };
        found.unwrap_or(Value::None)
    }

    fn cond<'a>(&'a self, cond: &'a Cond, frame: &'a Frame) -> Later<'a, Did<bool>> {
        Box::pin(async move {
            let body = self.body;
            Ok(match cond {
                Cond::Not(c) => !self.cond(c, frame).await?,
                Cond::And(a, b) => self.cond(a, frame).await? && self.cond(b, frame).await?,
                Cond::Or(a, b) => self.cond(a, frame).await? || self.cond(b, frame).await?,
                Cond::Worked => frame.failure.borrow().is_none(),
                Cond::Truthy(value) => !matches!(
                    self.eval(value, frame).await?,
                    Value::Bool(false) | Value::None
                ),
                Cond::Chance(chance) => {
                    rand::random::<f64>() * 100.0 < self.number(chance, frame).await?
                }
                Cond::IsSet(value) => self.eval(value, frame).await?.is_set(),
                Cond::Has(item) => {
                    let value = self.eval(item, frame).await?;
                    count(&body.inventory(), &item_name(&value)?) >= item_count(&value)
                }
                Cond::HasRoom => body.has_room(),
                Cond::Holding(item) => {
                    let item = item_name(&self.eval(item, frame).await?)?;
                    body.held_item()
                        .is_some_and(|(held, _)| groups::fits(&held, &item))
                }
                Cond::Alive(value) => match self.target(value, frame).await {
                    Ok(Value::Entity(e)) => {
                        body.refresh(e.id).is_some()
                            && body.entity_health(e.id).is_none_or(|h| h > 0.0)
                    }
                    _ => false,
                },
                Cond::Within(a, range, b) => {
                    let a = self.eval(a, frame).await?;
                    let b = self.eval(b, frame).await?;
                    let range = self.number(range, frame).await?;
                    self.distance(&a, &b).is_some_and(|d| d <= range)
                }
                Cond::Contains(whole, part) => {
                    let whole = self.eval(whole, frame).await?;
                    let parts = self.eval(part, frame).await?.into_list();
                    !parts.is_empty()
                        && parts.iter().all(|part| match &whole {
                            Value::List(list) => list.iter().any(|v| v.same(part)),
                            other => {
                                let part = part.to_string().to_lowercase();
                                other.is_set() && other.to_string().to_lowercase().contains(&part)
                            }
                        })
                }
                Cond::Compare(left, compare, choices) => {
                    let left = self.eval(left, frame).await?;
                    for choice in choices {
                        let right = self.eval(choice, frame).await?;
                        if compared(&left, *compare, &right) {
                            return Ok(true);
                        }
                    }
                    false
                }
                Cond::Act(ours) => self.act_cond(ours, frame).await?,
            })
        })
    }
}

fn compared(left: &Value, compare: Compare, right: &Value) -> bool {
    if compare == Compare::Is {
        return match (left, right) {
            (Value::List(a), Value::List(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.same(b))
            }
            _ => left.same(right),
        };
    }
    // Comparing with something that isn't there is never true.
    let (Some(a), Some(b)) = (left.number(), right.number()) else {
        return false;
    };
    match compare {
        Compare::Greater => a > b,
        Compare::Less => a < b,
        Compare::AtLeast => a >= b,
        Compare::AtMost => a <= b,
        Compare::Is => unreachable!("handled above"),
    }
}

fn math(a: &Value, op: char, b: &Value) -> Did<Value> {
    if op == '+' && (matches!(a, Value::Text(_)) || matches!(b, Value::Text(_))) {
        let text = format!("{a}{b}");
        if text.len() > TEXT_LIMIT {
            return Err("this text has become too long".into());
        }
        return Ok(Value::Text(text));
    }
    let x = a.number().ok_or_else(|| missing(a, "a number"))?;
    let y = b.number().ok_or_else(|| missing(b, "a number"))?;
    let n = match op {
        '+' => x + y,
        '-' => x - y,
        '*' => x * y,
        '/' if y == 0.0 => return Err("can't divide by 0".into()),
        '/' => x / y,
        _ => x.powf(y),
    };
    if !n.is_finite() {
        return Err("this number has become too large".into());
    }
    let time = matches!(a, Value::Span(_)) || matches!(b, Value::Span(_));
    Ok(if time {
        Value::Span(n)
    } else {
        Value::Number(n)
    })
}

fn count(items: &[(String, i32)], name: &str) -> i32 {
    items
        .iter()
        .filter(|(n, _)| groups::fits(n, name))
        .map(|(_, c)| c)
        .sum()
}

fn stack(item: Option<Stack>) -> Value {
    item.map_or(Value::None, |s| Value::Stack(Box::new(s)))
}

fn stacks(list: impl IntoIterator<Item = Stack>) -> Value {
    Value::List(list.into_iter().map(|s| stack(Some(s))).collect())
}

/// An action that got less than was asked for has failed.
fn enough(done: i32, wanted: Option<i32>, verb: &str) -> Did {
    match wanted {
        Some(wanted) if done < wanted => Err(format!("{verb} {done} of {wanted}")),
        None if done == 0 => Err(format!("{verb} nothing")),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
