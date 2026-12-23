//! Runs the lines about using, fighting, crafting and events.

use std::collections::HashMap;

use tokio::time::Instant;

use super::*;

/// Something that happened, with what a script can know about it.
#[derive(Debug)]
pub struct Happening {
    pub event: ActEvent,
    /// The name an event can be limited to, such as `diamond_ore`.
    pub about: Option<String>,
    pub values: Vec<(&'static str, Value)>,
}

impl Happening {
    /// Whether a trigger for `wanted`, limited to these names, should run.
    pub fn is(&self, wanted: ActEvent, names: &[String]) -> bool {
        self.event == wanted
            && (names.is_empty()
                || self
                    .about
                    .as_ref()
                    .is_some_and(|about| names.iter().any(|n| is_kind(about, n))))
    }

    fn value(&self, name: &str) -> Value {
        self.values
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(Value::None, |(_, v)| v.clone())
    }
}

fn is_kind(name: &str, wanted: &str) -> bool {
    match wanted {
        "#monster" => names::is_monster(name),
        _ => groups::fits(name, wanted),
    }
}

/// An item to use: any of a kind, or the one in a slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub name: String,
    pub slot: Option<usize>,
}

impl Chosen {
    pub fn new(value: &Value) -> Did<Self> {
        Ok(Self {
            name: item_name(value)?,
            slot: match value {
                Value::Stack(stack) => stack.slot,
                _ => None,
            },
        })
    }

    pub fn of(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            slot: None,
        }
    }
}

/// What a bot does for the lines handled here.
#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Place {
        item: Chosen,
        spot: Spot,
        pos: [i32; 3],
    },
    UseItem {
        item: Option<Chosen>,
        target: Value,
    },
    Tame {
        item: Option<Chosen>,
        target: Entity,
    },
    Ride(Entity),
    LeftClick([i32; 3]),
    Sleep(Option<[i32; 3]>),
    WakeUp,
    Switch {
        pos: [i32; 3],
        on: Option<bool>,
    },
    Wear(Chosen),
    WearBest,
    TakeOff(Option<String>),
    SwapHands,
    Hold(Chosen),
    HoldOffHand(Chosen),
    SelectSlot(usize),
    MoveSlot(usize, usize),
    DropSlot(usize),
    TakeSlot(usize),
    PutInSlot {
        item: Option<String>,
        count: i32,
        slot: usize,
    },
    Craft {
        item: String,
        count: i32,
        table: Option<[i32; 3]>,
    },
    Smelt {
        item: String,
        count: Option<i32>,
        at: Option<[i32; 3]>,
        fuel: Option<String>,
    },
    Rename {
        item: Chosen,
        name: String,
        at: Option<[i32; 3]>,
    },
    Shoot(Entity),
    Shield(Duration),
    UseHeldFor(Duration),
}

/// What the lines handled here need from a bot. Where a mob is asked for by its
/// id, `None` is the bot itself.
#[allow(async_fn_in_trait)] // As for `Body`.
pub trait ActBody {
    /// Says which events the script has, as the bits of [`ActEvent::bit`].
    fn listen(&self, events: u64);
    /// Lets the script itself know of something.
    fn tell(&self, happening: Happening);
    async fn perform(&self, deed: Deed) -> Did;

    /// Everything in the bot's 36 main slots.
    fn stacks(&self) -> Vec<Stack>;
    fn worn(&self, who: Option<i32>, gear: Gear) -> Option<Stack>;
    /// Every slot of the open chest, also the empty ones.
    fn chest_slots(&self) -> Did<Vec<Option<Stack>>>;
    fn best_tool(&self, block: &str) -> Option<Stack>;
    fn best_weapon(&self) -> Option<Stack>;

    fn is(&self, who: Option<i32>, state: State) -> bool;
    /// `None` if blocks of that kind can't be in this state.
    fn block_is(&self, pos: [i32; 3], state: State) -> Option<bool>;
    /// Things only known about the bot itself.
    fn stat(&self, prop: ActProp) -> Value;
    /// Things known about any mob or player.
    fn trait_of(&self, who: Option<i32>, prop: ActProp) -> Value;
    /// Names with levels and the seconds left.
    fn effects(&self) -> Vec<(String, i32, f64)>;
    fn sign(&self, pos: [i32; 3]) -> Option<Vec<String>>;
    /// Who hurt the bot last, and how.
    fn attacker(&self) -> Value;
    fn damage_cause(&self) -> Value;
    /// In ticks since 6:00.
    fn time_of_day(&self) -> Option<u32>;
}

/// How often to look for things coming close, and at the clock.
const LOOK: Duration = Duration::from_millis(500);
const FILL_LIMIT: i64 = 512;
const KILL_LIMIT: Duration = Duration::from_secs(120);

/// Doors and the like, which `open` should click rather than wait for a screen.
pub fn opens_by_hand(value: &Value) -> bool {
    value.kind().is_some_and(|kind| {
        ["#door", "#trapdoor", "#fence_gate"]
            .iter()
            .any(|group| groups::fits(kind, group))
    })
}

fn slot_number(value: f64) -> Did<usize> {
    if (0.0..1000.0).contains(&value) {
        Ok(value.floor() as usize)
    } else {
        Err("there is no such slot".into())
    }
}

fn own_slot(value: f64) -> Did<usize> {
    slot_number(value)
        .ok()
        .filter(|slot| *slot < 36)
        .ok_or_else(|| "the bot's slots go from 0 to 35, and 0 to 8 are the hotbar".into())
}

/// The item that grows into a crop.
fn seed(crop: &str) -> &str {
    match crop {
        "wheat" => "wheat_seeds",
        "carrots" => "carrot",
        "potatoes" => "potato",
        "beetroots" => "beetroot_seeds",
        "cocoa" => "cocoa_beans",
        other => other,
    }
}

fn texts(list: impl IntoIterator<Item = String>) -> Value {
    Value::List(list.into_iter().map(Value::Text).collect())
}

fn words(name: &str) -> String {
    name.replace('_', " ")
}

impl<'p, W: Team> Run<'p, W> {
    /// Runs a trigger whenever something comes close or leaves, or when it is
    /// some time of day. Returns true if the script should stop.
    pub(super) async fn look_out(&self, trigger: &'p Trigger, event: ActEvent) -> bool {
        let mut close: Option<HashMap<i32, Entity>> = None;
        let mut last_time = None;
        loop {
            let mut happened = Vec::new();
            match event {
                ActEvent::At(wanted) => {
                    let now = self.body().time_of_day();
                    if let (Some(now), Some(before)) = (now, last_time) {
                        let passed = (now + 24000 - before) % 24000;
                        let until = (wanted + 24000 - before) % 24000;
                        // Setting the clock back isn't almost a day passing.
                        if until > 0 && until <= passed && passed < 12000 {
                            happened.push(vec![]);
                        }
                    }
                    last_time = now.or(last_time);
                }
                ActEvent::Near(range) | ActEvent::Away(range) => {
                    let coming = matches!(event, ActEvent::Near(_));
                    let kind = trigger.about.first().map(String::as_str);
                    let wanted = match kind {
                        None => Wanted::Any,
                        Some("#monster") => Wanted::Monster,
                        Some(kind) => Wanted::Kind(kind),
                    };
                    let now: HashMap<i32, Entity> = self
                        .body()
                        .find_entities(wanted, range)
                        .into_iter()
                        .map(|e| (e.id, e))
                        .collect();
                    if let Some(before) = &close {
                        let (here, there) = if coming {
                            (&now, before)
                        } else {
                            (before, &now)
                        };
                        happened = here
                            .values()
                            .filter(|e| !there.contains_key(&e.id))
                            .map(|e| {
                                let name = e.name.clone().map_or(Value::None, Value::Text);
                                let e = self.body().refresh(e.id).unwrap_or_else(|| e.clone());
                                vec![("entity", Value::Entity(Box::new(e))), ("player", name)]
                            })
                            .collect();
                    } else if coming {
                        // Those already here when the script starts count too.
                        close = Some(HashMap::new());
                        continue;
                    }
                    close = Some(now);
                }
                _ => return false,
            }
            for values in happened {
                let happening = Happening {
                    event,
                    about: None,
                    values,
                };
                let event = GameEvent::Act(Arc::new(happening));
                if self.trigger(trigger, Some(event)).await {
                    return true;
                }
            }
            sleep(LOOK).await;
        }
    }

    pub(super) fn arrived(&self) {
        let place = self.body().position().map_or(Value::None, Value::Place);
        self.body().tell(Happening {
            event: ActEvent::Arrive,
            about: None,
            values: vec![("location", place)],
        });
    }

    async fn chosen(&self, expr: &Expr, frame: &Frame) -> Did<Chosen> {
        Chosen::new(&self.eval(expr, frame).await?)
    }

    async fn pos(&self, expr: &Expr, frame: &Frame) -> Did<[i32; 3]> {
        block_pos(&self.target(expr, frame).await?)
    }

    async fn optional_pos(&self, expr: &Option<Expr>, frame: &Frame) -> Did<Option<[i32; 3]>> {
        match expr {
            Some(expr) => self.pos(expr, frame).await.map(Some),
            None => Ok(None),
        }
    }

    async fn time(&self, expr: &Expr, frame: &Frame) -> Did<Duration> {
        span(&self.eval(expr, frame).await?)
    }

    /// All the mobs a line is about.
    async fn targets(&self, expr: &Expr, frame: &Frame) -> Did<Vec<Entity>> {
        let found = match self.eval(expr, frame).await? {
            Value::List(list) => list
                .into_iter()
                .filter_map(|v| match v {
                    Value::Entity(e) => Some(*e),
                    _ => None,
                })
                .collect(),
            Value::Entity(e) => vec![*e],
            _ => vec![self.entity(expr, frame).await?],
        };
        if found.is_empty() {
            return Err("found no mob to do this with".into());
        }
        Ok(found)
    }

    pub(super) async fn act_ours(&self, effect: &ActEffect, frame: &Frame) -> Did {
        use ActEffect as A;
        let deed = match effect {
            A::Place { item, spot, target } => Deed::Place {
                item: self.chosen(item, frame).await?,
                spot: *spot,
                pos: self.pos(target, frame).await?,
            },
            A::UseItem { item, target } => {
                let item = match item {
                    Some(item) => Some(self.chosen(item, frame).await?),
                    None => None,
                };
                let target = self.target(target, frame).await?;
                Deed::UseItem { item, target }
            }
            A::Tend { item, targets } => return self.tend(item, targets, frame).await,
            A::Ride(target) => Deed::Ride(self.entity(target, frame).await?),
            A::LeftClick(target) => match self.target(target, frame).await? {
                Value::Entity(e) => return self.body().attack(&e).await,
                other => Deed::LeftClick(block_pos(&other)?),
            },
            A::Plant { item, target } => {
                let item = self.chosen(item, frame).await?;
                let pos = self.pos(target, frame).await?;
                let free = self
                    .body()
                    .block_at(pos)
                    .is_none_or(|name| name.ends_with("air") || name == "water");
                let spot = if free { Spot::At } else { Spot::On };
                Deed::Place { item, spot, pos }
            }
            A::Harvest { target, replant } => {
                return self.harvest(target, *replant, frame).await;
            }
            A::Fill { from, to, item } => {
                let from = self.pos(from, frame).await?;
                let to = self.pos(to, frame).await?;
                let item = self.chosen(item, frame).await?;
                return self.fill(from, to, &item).await;
            }
            A::Sleep(bed) => Deed::Sleep(self.optional_pos(bed, frame).await?),
            A::WakeUp => Deed::WakeUp,
            A::Switch { target, on } => {
                let targets = match self.eval(target, frame).await? {
                    Value::List(list) if !list.is_empty() => list,
                    one => vec![one],
                };
                for target in targets {
                    let chest = target
                        .kind()
                        .is_some_and(|k| k.contains("chest") || k == "barrel");
                    if chest && *on == Some(false) {
                        self.body().close().await;
                        continue;
                    }
                    let pos = block_pos(&target)?;
                    self.body().perform(Deed::Switch { pos, on: *on }).await?;
                }
                return Ok(());
            }
            A::Wear(items) => {
                let items = self.eval(items, frame).await?.into_list();
                if items.is_empty() {
                    return Err("found nothing to wear".into());
                }
                for item in items {
                    self.body().perform(Deed::Wear(Chosen::new(&item)?)).await?;
                }
                return Ok(());
            }
            A::WearBest => Deed::WearBest,
            A::Equip(item) => {
                let item = self.chosen(item, frame).await?;
                if groups::fits(&item.name, "#armour") || item.name == "elytra" {
                    Deed::Wear(item)
                } else {
                    Deed::Hold(item)
                }
            }
            A::TakeOff(item) => Deed::TakeOff(match item {
                Some(item) => Some(self.chosen(item, frame).await?.name),
                None => None,
            }),
            A::SwapHands => Deed::SwapHands,
            A::HoldOffHand(item) => Deed::HoldOffHand(self.chosen(item, frame).await?),
            A::SelectSlot(slot) => {
                let slot = own_slot(self.number(slot, frame).await?)?;
                if slot > 8 {
                    return Err("only hotbar slots, 0 to 8, can be selected".into());
                }
                Deed::SelectSlot(slot)
            }
            A::MoveSlot { from, to } => Deed::MoveSlot(
                own_slot(self.number(from, frame).await?)?,
                own_slot(self.number(to, frame).await?)?,
            ),
            A::DropSlot(slot) => Deed::DropSlot(own_slot(self.number(slot, frame).await?)?),
            A::TakeSlot(slot) => Deed::TakeSlot(slot_number(self.number(slot, frame).await?)?),
            A::PutInSlot { item, slot } => {
                let (item, count) = self.amount(item, frame).await?;
                Deed::PutInSlot {
                    item,
                    count: count.unwrap_or(i32::MAX),
                    slot: slot_number(self.number(slot, frame).await?)?,
                }
            }
            A::Craft { what, at } => {
                let what = self.eval(what, frame).await?;
                Deed::Craft {
                    item: item_name(&what)?,
                    count: item_count(&what),
                    table: self.optional_pos(at, frame).await?,
                }
            }
            A::Smelt { what, at, fuel } => {
                let (item, count) = self.amount(what, frame).await?;
                Deed::Smelt {
                    item: item.ok_or("say what to smelt")?,
                    count,
                    at: self.optional_pos(at, frame).await?,
                    fuel: match fuel {
                        Some(fuel) => Some(self.chosen(fuel, frame).await?.name),
                        None => None,
                    },
                }
            }
            A::Rename { item, name, at } => Deed::Rename {
                item: self.chosen(item, frame).await?,
                name: self.eval(name, frame).await?.to_string(),
                at: self.optional_pos(at, frame).await?,
            },
            A::Kill { target, limit } => {
                let limit = match limit {
                    Some(limit) => self.time(limit, frame).await?,
                    None => KILL_LIMIT,
                };
                let deadline = Instant::now() + limit;
                for target in self.targets(target, frame).await? {
                    self.kill(&target, deadline).await?;
                }
                return Ok(());
            }
            A::Shoot(target) => Deed::Shoot(self.entity(target, frame).await?),
            A::Shield(time) => Deed::Shield(self.time(time, frame).await?),
            A::UseHeldFor(time) => Deed::UseHeldFor(self.time(time, frame).await?),
        };
        self.body().perform(deed).await
    }

    async fn tend(&self, item: &TendItem, targets: &Expr, frame: &Frame) -> Did {
        let targets = self.targets(targets, frame).await?;
        let mut result = Ok(());
        for target in targets {
            let deed = match item {
                TendItem::Fixed(name) => Deed::UseItem {
                    item: Some(Chosen::of(*name)),
                    target: Value::Entity(Box::new(target)),
                },
                TendItem::Given(item) => Deed::UseItem {
                    item: Some(self.chosen(item, frame).await?),
                    target: Value::Entity(Box::new(target)),
                },
                TendItem::Food => {
                    let food = groups::find(&format!("any_{}_food", target.kind))
                        .ok_or_else(|| format!("a {} can't be fed", words(&target.kind)))?;
                    Deed::UseItem {
                        item: Some(Chosen::of(food)),
                        target: Value::Entity(Box::new(target)),
                    }
                }
                TendItem::Taming(item) => Deed::Tame {
                    item: match item {
                        Some(item) => Some(self.chosen(item, frame).await?),
                        None => None,
                    },
                    target,
                },
            };
            // One that can't be reached shouldn't keep the others waiting.
            if let Err(reason) = self.body().perform(deed).await {
                result = Err(reason);
            }
        }
        result
    }

    async fn kill(&self, target: &Entity, deadline: Instant) -> Did {
        let mut lost = 0;
        loop {
            let gone = self.body().refresh(target.id).is_none()
                || self
                    .body()
                    .entity_health(target.id)
                    .is_some_and(|h| h <= 0.0);
            if gone {
                return Ok(());
            }
            if Instant::now() > deadline {
                return Err("it is still alive".into());
            }
            match self.body().attack(target).await {
                // It dodged or died just before.
                Ok(()) => lost = 0,
                Err(reason) if reason == "it is gone" => return Ok(()),
                Err(reason) if reason == "it got out of reach" => {}
                // Something that moves and hits back can get in the way.
                Err(reason) if lost >= 5 => return Err(reason),
                Err(_) => {
                    lost += 1;
                    sleep(Duration::from_millis(300)).await;
                }
            }
            sleep(Duration::from_millis(50)).await;
        }
    }

    async fn harvest(&self, target: &Expr, replant: bool, frame: &Frame) -> Did {
        let crops = self.eval(target, frame).await?.into_list();
        let mut harvested = 0;
        for crop in crops {
            let pos = block_pos(&crop)?;
            let Some(name) = self.body().block_at(pos) else {
                continue;
            };
            match self.body().block_is(pos, State::Ripe) {
                Some(true) => {}
                Some(false) => continue,
                None => return Err(format!("{} isn't a crop", words(&name))),
            }
            self.body().mine(pos).await?;
            harvested += 1;
            if replant {
                // The seeds drop first, unless the bot had some.
                let seed = seed(&name);
                if count(&self.body().inventory(), seed) == 0 {
                    self.collect(4.0).await?;
                }
                let deed = Deed::Place {
                    item: Chosen::of(seed),
                    spot: Spot::At,
                    pos,
                };
                self.body().perform(deed).await?;
            }
        }
        if harvested == 0 {
            return Err("nothing is ripe".into());
        }
        Ok(())
    }

    async fn fill(&self, a: [i32; 3], b: [i32; 3], item: &Chosen) -> Did {
        let low: [i32; 3] = std::array::from_fn(|i| a[i].min(b[i]));
        let high: [i32; 3] = std::array::from_fn(|i| a[i].max(b[i]));
        let size: i64 = (0..3)
            .map(|i| i64::from(high[i]) - i64::from(low[i]) + 1)
            .fold(1, i64::saturating_mul);
        if size > FILL_LIMIT {
            return Err(format!("this is {size} blocks. The most is {FILL_LIMIT}"));
        }
        let mut left = Vec::new();
        for y in low[1]..=high[1] {
            for x in low[0]..=high[0] {
                for z in low[2]..=high[2] {
                    left.push([x, y, z]);
                }
            }
        }
        // Blocks need something next to them, so go around until none fit.
        loop {
            let before = left.len();
            let mut reason = String::new();
            let mut still = Vec::new();
            for pos in left {
                if !self
                    .body()
                    .block_at(pos)
                    .is_some_and(|b| b.ends_with("air"))
                {
                    continue;
                }
                if count(&self.body().inventory(), &item.name) == 0 {
                    return Err(format!("the bot ran out of {}", words(&item.name)));
                }
                let deed = Deed::Place {
                    item: Chosen::of(&item.name),
                    spot: Spot::At,
                    pos,
                };
                if let Err(e) = self.body().perform(deed).await {
                    reason = e;
                    still.push(pos);
                }
            }
            if still.is_empty() {
                return Ok(());
            }
            if still.len() == before {
                return Err(reason);
            }
            left = still;
        }
    }

    pub(super) async fn act_value(&self, expr: &ActExpr, frame: &Frame) -> Did<Value> {
        Ok(match expr {
            ActExpr::Event(name) => match &frame.event {
                Some(GameEvent::Act(happening)) => happening.value(name),
                _ => Value::None,
            },
            ActExpr::Attacker => self.body().attacker(),
            ActExpr::DamageCause => self.body().damage_cause(),
            ActExpr::Slot(slot) => {
                let slot = own_slot(self.number(slot, frame).await?)?;
                stack(
                    self.body()
                        .stacks()
                        .into_iter()
                        .find(|s| s.slot == Some(slot)),
                )
            }
            ActExpr::ChestSlot(slot) => {
                let slot = slot_number(self.number(slot, frame).await?)?;
                let slots = self.body().chest_slots()?;
                let last = slots.len().saturating_sub(1);
                stack(
                    slots
                        .into_iter()
                        .nth(slot)
                        .ok_or_else(|| format!("the slots here go from 0 to {last}"))?,
                )
            }
            ActExpr::EmptySlots => Value::Number(36.0 - self.body().stacks().len() as f64),
            ActExpr::Line(number, sign) => {
                let number = self.number(number, frame).await?;
                let lines = self.sign(&self.eval(sign, frame).await?);
                lines
                    .into_iter()
                    .nth(number as usize - usize::from(number >= 1.0))
                    .filter(|_| number >= 1.0)
                    .map_or(Value::None, Value::Text)
            }
            ActExpr::EnchantLevel(name, item) => match self.eval(item, frame).await? {
                Value::Stack(s) => Value::Number(s.enchantment(name).into()),
                Value::None => Value::None,
                _ => Value::Number(0.0),
            },
            ActExpr::BestTool(block) => {
                let block = self.eval(block, frame).await?;
                let name = match &block {
                    Value::Text(t) => names::exact(t),
                    other => other.kind().map(str::to_owned),
                }
                .filter(|n| names::is_block(n))
                .ok_or_else(|| missing(&block, "a block"))?;
                stack(self.body().best_tool(&name))
            }
            ActExpr::BestWeapon => stack(self.body().best_weapon()),
        })
    }

    /// The slot of exactly this item, if it is still there.
    pub(super) fn own_slot(&self, value: &Value) -> Option<usize> {
        let Value::Stack(wanted) = value else {
            return None;
        };
        let stacks = self.body().stacks();
        let there = stacks.iter().find(|s| s.slot == wanted.slot)?;
        (there.name == wanted.name && there.count == wanted.count)
            .then_some(there.slot)
            .flatten()
    }

    fn sign(&self, value: &Value) -> Vec<String> {
        block_pos(value)
            .ok()
            .and_then(|pos| self.body().sign(pos))
            .unwrap_or_default()
    }

    /// The id of a mob or player.
    fn id_of(&self, value: &Value) -> Option<i32> {
        match value {
            Value::Entity(e) => Some(e.id),
            Value::Text(name) => self.body().find_player(name).map(|e| e.id),
            _ => None,
        }
    }

    pub(super) fn ours_of_bot(&self, prop: ActProp) -> Value {
        use ActProp as P;
        match prop {
            P::Effects => texts(
                self.body()
                    .effects()
                    .into_iter()
                    .map(|(name, level, _)| format!("{} {level}", words(&name))),
            ),
            P::HotbarSlot
            | P::Saturation
            | P::Experience
            | P::LevelProgress
            | P::Absorption
            | P::Air
            | P::ArmourPoints
            | P::Target
            | P::GameMode => self.body().stat(prop),
            P::Worn(_) | P::Armour | P::OffHand => self.worn(None, prop),
            P::Vehicle | P::Passengers | P::CustomName => self.body().trait_of(None, prop),
            _ => Value::None,
        }
    }

    fn worn(&self, who: Option<i32>, prop: ActProp) -> Value {
        match prop {
            ActProp::Worn(gear) => stack(self.body().worn(who, gear)),
            ActProp::OffHand => stack(self.body().worn(who, Gear::OffHand)),
            _ => stacks(
                [Gear::Head, Gear::Chest, Gear::Legs, Gear::Feet]
                    .into_iter()
                    .filter_map(|gear| self.body().worn(who, gear)),
            ),
        }
    }

    pub(super) fn ours_of(&self, prop: ActProp, of: &Value) -> Value {
        use ActProp as P;
        if let Value::Stack(s) = of {
            let number = |n: i32| Value::Number(n.into());
            let wears = |n: i32| {
                if s.max_damage > 0 {
                    number(n)
                } else {
                    Value::None
                }
            };
            return match prop {
                P::Durability => wears(s.max_damage - s.damage),
                P::MaxDurability => wears(s.max_damage),
                P::DamageValue => wears(s.damage),
                P::Enchantments => texts(
                    s.enchantments
                        .iter()
                        .map(|(name, level)| format!("{} {level}", words(name))),
                ),
                P::CustomName => s.custom_name.clone().map_or(Value::None, Value::Text),
                P::Lore => texts(s.lore.clone()),
                P::MaxStack => number(s.max_stack),
                P::SlotNumber => s.slot.map_or(Value::None, |n| Value::Number(n as f64)),
                _ => Value::None,
            };
        }
        if prop == P::Lines {
            return texts(self.sign(of));
        }
        let Some(id) = self.id_of(of) else {
            return Value::None;
        };
        match prop {
            P::Worn(_) | P::Armour | P::OffHand => self.worn(Some(id), prop),
            P::Vehicle | P::Passengers | P::CustomName | P::Owner => {
                self.body().trait_of(Some(id), prop)
            }
            _ => Value::None,
        }
    }

    pub(super) async fn act_cond(&self, cond: &ActCond, frame: &Frame) -> Did<bool> {
        Ok(match cond {
            ActCond::HasEffect(name) => self
                .body()
                .effects()
                .iter()
                .any(|(effect, ..)| name.as_ref().is_none_or(|n| n == effect)),
            ActCond::Enchanted(item, name) => match self.eval(item, frame).await? {
                Value::Stack(s) => match name {
                    Some(name) => s.enchantment(name) > 0,
                    None => !s.enchantments.is_empty(),
                },
                _ => false,
            },
            ActCond::Wearing(who, item) => {
                let Some(who) = self.someone(who, frame).await? else {
                    return Ok(false);
                };
                let item = item_name(&self.eval(item, frame).await?)?;
                [Gear::Head, Gear::Chest, Gear::Legs, Gear::Feet]
                    .into_iter()
                    .filter_map(|gear| self.body().worn(who, gear))
                    .any(|s| groups::fits(&s.name, &item))
            }
            ActCond::Holding {
                who,
                item,
                off_hand,
            } => {
                let Some(who) = self.someone(who, frame).await? else {
                    return Ok(false);
                };
                let item = item_name(&self.eval(item, frame).await?)?;
                let gear = if *off_hand { Gear::OffHand } else { Gear::Hand };
                self.body()
                    .worn(who, gear)
                    .is_some_and(|s| groups::fits(&s.name, &item))
            }
            ActCond::Is(who, state) => {
                if matches!(who, Expr::Bot) {
                    return Ok(match state {
                        State::Player => true,
                        state => self.body().is(None, *state),
                    });
                }
                let value = self.eval(who, frame).await?;
                match state {
                    State::Damaged => matches!(&value, Value::Stack(s) if s.damage > 0),
                    State::Edible => value.kind().is_some_and(|k| groups::fits(k, "#food")),
                    State::Ripe | State::Powered => {
                        let Ok(pos) = block_pos(&value) else {
                            return Ok(false);
                        };
                        self.body().block_is(pos, *state).unwrap_or(false)
                    }
                    State::Hostile => match &value {
                        Value::Entity(e) => names::is_monster(&e.kind),
                        _ => false,
                    },
                    State::Player => match &value {
                        Value::Entity(e) => e.kind == "player",
                        value => self.id_of(value).is_some(),
                    },
                    state => self
                        .id_of(&value)
                        .is_some_and(|id| self.body().is(Some(id), *state)),
                }
            }
        })
    }

    /// The outer `None` is nobody, the inner one the bot.
    async fn someone(&self, who: &Expr, frame: &Frame) -> Did<Option<Option<i32>>> {
        if matches!(who, Expr::Bot) {
            return Ok(Some(None));
        }
        let value = self.eval(who, frame).await?;
        Ok(self.id_of(&value).map(Some))
    }
}
