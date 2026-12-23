//! Reads the lines about using, fighting, crafting and events.

use super::{super::item, *};
use crate::script::act_ast::*;

/// What the word after an event can narrow it down to.
#[derive(Clone, Copy, PartialEq)]
enum About {
    Nothing,
    Block,
    Item,
    Entity,
    Effect,
}

struct EventSyntax {
    phrases: &'static [&'static str],
    event: ActEvent,
    about: About,
    /// The names after `event-` of what it brings.
    values: &'static [&'static str],
}

const fn event_syntax(
    phrases: &'static [&'static str],
    event: ActEvent,
    about: About,
    values: &'static [&'static str],
) -> EventSyntax {
    EventSyntax {
        phrases,
        event,
        about,
        values,
    }
}

const EVENTS: &[EventSyntax] = &[
    event_syntax(
        &["respawn", "bot respawn"],
        ActEvent::Respawn,
        About::Nothing,
        &[],
    ),
    event_syntax(
        &["world change", "bot world change"],
        ActEvent::WorldChange,
        About::Nothing,
        &[],
    ),
    event_syntax(
        &["health change"],
        ActEvent::HealthChange,
        About::Nothing,
        &["health", "change"],
    ),
    event_syntax(
        &["heal", "healing"],
        ActEvent::Heal,
        About::Nothing,
        &["health", "change"],
    ),
    event_syntax(
        &[
            "hunger change",
            "food change",
            "food level change",
            "hunger level change",
            "hunger bar change",
            "food bar change",
        ],
        ActEvent::HungerChange,
        About::Nothing,
        &["food", "change"],
    ),
    event_syntax(
        &["level change", "bot level change"],
        ActEvent::LevelChange,
        About::Nothing,
        &["level", "change"],
    ),
    event_syntax(
        &["experience change", "xp change"],
        ActEvent::ExperienceChange,
        About::Nothing,
        &["experience", "change"],
    ),
    event_syntax(
        &["potion effect start", "potion effect"],
        ActEvent::EffectStart,
        About::Effect,
        &["effect", "level", "time"],
    ),
    event_syntax(
        &["potion effect end"],
        ActEvent::EffectEnd,
        About::Effect,
        &["effect"],
    ),
    event_syntax(
        &["pickup", "pick up", "picking up", "item pickup"],
        ActEvent::Pickup,
        About::Item,
        &["item"],
    ),
    event_syntax(
        &[
            "inventory change",
            "inventory slot change",
            "bot inventory change",
        ],
        ActEvent::InventoryChange,
        About::Item,
        &["item", "old-item", "slot"],
    ),
    event_syntax(
        &[
            "held item change",
            "item held change",
            "tool change",
            "bot's held item change",
        ],
        ActEvent::HeldItemChange,
        About::Item,
        &["item", "old-item", "slot"],
    ),
    event_syntax(
        &["tool break", "item break"],
        ActEvent::ToolBreak,
        About::Item,
        &["item"],
    ),
    event_syntax(
        &["block break", "block breaking", "break", "breaking"],
        ActEvent::Break,
        About::Block,
        &["block", "player", "location"],
    ),
    event_syntax(
        &["block place", "block placing", "place", "placing"],
        ActEvent::Place,
        About::Block,
        &["block", "location"],
    ),
    event_syntax(
        &["block change"],
        ActEvent::BlockChange,
        About::Block,
        &["block", "location"],
    ),
    event_syntax(
        &["chest open", "chest opening"],
        ActEvent::ChestOpen,
        About::Nothing,
        &["block", "location"],
    ),
    event_syntax(
        &["chest close", "chest closing"],
        ActEvent::ChestClose,
        About::Nothing,
        &["block", "location"],
    ),
    event_syntax(
        &["inventory open", "inventory opened"],
        ActEvent::ScreenOpen,
        About::Nothing,
        &["title"],
    ),
    event_syntax(
        &["inventory close", "inventory closed"],
        ActEvent::ScreenClose,
        About::Nothing,
        &["title"],
    ),
    event_syntax(
        &["entity spawn", "mob spawn", "spawn", "spawning"],
        ActEvent::Spawn,
        About::Entity,
        &["entity"],
    ),
    event_syntax(
        &["entity death", "mob death", "death"],
        ActEvent::EntityDeath,
        About::Entity,
        &["entity"],
    ),
    event_syntax(
        &["entity damage", "mob damage", "damage"],
        ActEvent::EntityDamage,
        About::Entity,
        &["entity", "attacker", "cause"],
    ),
    event_syntax(
        &["mount", "vehicle enter", "bot mount"],
        ActEvent::Mount,
        About::Entity,
        &["entity"],
    ),
    event_syntax(
        &["dismount", "vehicle exit", "bot dismount"],
        ActEvent::Dismount,
        About::Entity,
        &["entity"],
    ),
    event_syntax(
        &["explosion", "explode"],
        ActEvent::Explosion,
        About::Nothing,
        &["location"],
    ),
    event_syntax(
        &["private message", "whisper", "direct message"],
        ActEvent::Whisper,
        About::Nothing,
        &["player", "message"],
    ),
    event_syntax(
        &["server message", "system message"],
        ActEvent::ServerMessage,
        About::Nothing,
        &["message"],
    ),
    event_syntax(&["title"], ActEvent::Title, About::Nothing, &["message"]),
    event_syntax(
        &["action bar", "actionbar"],
        ActEvent::ActionBar,
        About::Nothing,
        &["message"],
    ),
    event_syntax(
        &["boss bar", "bossbar"],
        ActEvent::BossBar,
        About::Nothing,
        &["message"],
    ),
    event_syntax(
        &["arrive", "arrival", "bot arrive"],
        ActEvent::Arrive,
        About::Nothing,
        &["location"],
    ),
];

/// Weather has a filter in the phrase itself.
const WEATHER: &[(&[&str], &str)] = &[
    (&["rain start", "rain"], "rain"),
    (&["rain stop", "rain end"], "clear"),
    (&["thunder start", "thunder"], "thunder"),
    (&["weather change"], ""),
];

fn values_of(event: ActEvent) -> &'static [&'static str] {
    match event {
        ActEvent::Near(_) | ActEvent::Away(_) => &["entity", "player"],
        ActEvent::Weather => &["weather"],
        ActEvent::At(_) => &[],
        event => EVENTS
            .iter()
            .find(|e| e.event == event)
            .map_or(&[], |e| e.values),
    }
}

/// An event of ours and the names it is limited to.
pub(super) fn event(tokens: &[Token]) -> Parsed<Option<(Event, Vec<String>)>> {
    let mut line = Phrase::new(tokens);
    if line.word("at") {
        let time = time_of_day(&mut line)?;
        line.end()?;
        return Ok(Some((Event::Act(ActEvent::At(time)), vec![])));
    }
    if !line.word("on") {
        return Ok(None);
    }
    let start = line.at;
    for (phrases, weather) in WEATHER {
        for phrase in *phrases {
            if line.phrase(phrase) && line.done() {
                let filter = if weather.is_empty() {
                    vec![]
                } else {
                    vec![(*weather).to_owned()]
                };
                return Ok(Some((Event::Act(ActEvent::Weather), filter)));
            }
            line.at = start;
        }
    }
    for known in EVENTS {
        for phrase in known.phrases {
            line.at = start;
            if !line.phrase(phrase) {
                continue;
            }
            let filter = if line.done() {
                // These alone are about the bot.
                if matches!(*phrase, "death" | "damage") {
                    return Ok(None);
                }
                vec![]
            } else if known.about == About::Nothing {
                continue;
            } else {
                let of = line.one_of(&["of", "to"]);
                match filter(&mut line, known.about) {
                    Ok(filter) if line.done() => filter,
                    Ok(_) if of => return Err(format!("didn't understand {}", line.rest())),
                    Err(e) if of => return Err(e),
                    _ => continue,
                }
            };
            return Ok(Some((Event::Act(known.event), filter)));
        }
    }
    line.at = start;
    near(&mut line)
}

/// `on player coming within 10 blocks` and `on player leaving 10 blocks`.
fn near(line: &mut Phrase) -> Parsed<Option<(Event, Vec<String>)>> {
    let Ok(name) = filter_name(line, About::Entity) else {
        return Ok(None);
    };
    let away = if line.one_of(&["coming within", "comes within", "come within", "within"]) {
        false
    } else if line.one_of(&["leaving", "leaves", "going beyond", "goes beyond"])
        && matches!(line.peek(), Some(Token::Number(_)))
    {
        true
    } else {
        return Ok(None);
    };
    let Some(Token::Number(range)) = line.peek() else {
        return Err("say how close, such as within 10 blocks".into());
    };
    line.at += 1;
    line.one_of(&["blocks", "block"]);
    line.end()?;
    if !(1.0..=128.0).contains(range) {
        return Err("the distance has to be from 1 to 128 blocks".into());
    }
    let event = if away {
        ActEvent::Away(*range)
    } else {
        ActEvent::Near(*range)
    };
    Ok(Some((Event::Act(event), name.into_iter().collect())))
}

fn filter(line: &mut Phrase, about: About) -> Parsed<Vec<String>> {
    let mut names = Vec::new();
    let mut any = false;
    loop {
        match filter_name(line, about)? {
            Some(name) => names.push(name),
            None => any = true,
        }
        if !(line.word("or") || line.word("and") || line.sign(",")) {
            break;
        }
        line.word("or");
    }
    if any {
        names.clear();
    }
    Ok(names)
}

/// A name an event is about, or `None` for any.
fn filter_name(line: &mut Phrase, about: About) -> Parsed<Option<String>> {
    line.one_of(&["a", "an", "the"]);
    let name = match about {
        About::Nothing => None,
        About::Block => {
            if line.one_of(&["any block", "block", "blocks"]) {
                return Ok(None);
            }
            line.name(names::is_block)
        }
        About::Item => {
            if line.one_of(&["any item", "item", "items"]) {
                return Ok(None);
            }
            line.name(names::is_item)
        }
        About::Entity => {
            if line.one_of(&["any entity", "entity", "entities", "any mob", "mob", "mobs"]) {
                return Ok(None);
            }
            if line.one_of(&["any monster", "monster", "monsters", "hostile mob"]) {
                return Ok(Some("#monster".into()));
            }
            line.name(names::is_entity)
        }
        About::Effect => line.name(item::is_effect),
    };
    match name {
        Some(name) => Ok(Some(name)),
        None => {
            let what = match about {
                About::Block => "block",
                About::Item => "item",
                About::Effect => "potion effect",
                _ => "mob",
            };
            Err(format!("there is no {what} called {}", line.rest()))
        }
    }
}

/// `18:00`, `6:30 pm`, `noon` or `midnight`, in ticks since 6:00.
fn time_of_day(line: &mut Phrase) -> Parsed<u32> {
    let how = "write a time such as at 18:00";
    if line.word("noon") {
        return Ok(6000);
    }
    if line.word("midnight") {
        return Ok(18000);
    }
    let number = |line: &mut Phrase| match line.peek() {
        Some(Token::Number(n)) if n.fract() == 0.0 => {
            line.at += 1;
            Ok(*n)
        }
        _ => Err(how.to_owned()),
    };
    let mut hour = number(line)?;
    let minute = if line.sign(":") { number(line)? } else { 0.0 };
    let half = if line.word("pm") {
        Some(12.0)
    } else if line.word("am") {
        Some(0.0)
    } else {
        None
    };
    if let Some(half) = half {
        if !(1.0..=12.0).contains(&hour) {
            return Err(how.into());
        }
        hour = hour % 12.0 + half;
    }
    if !(0.0..=24.0).contains(&hour) || !(0.0..60.0).contains(&minute) {
        return Err(how.into());
    }
    let ticks = (hour + 18.0) * 1000.0 + minute * 1000.0 / 60.0;
    Ok(ticks.floor() as u32 % 24000)
}

const OFF_HAND: &[&str] = &["off hand", "offhand", "off-hand"];

pub(super) fn prop(line: &mut Phrase) -> Option<Prop> {
    // Longer phrases before the ones they start with.
    const PROPS: &[(&[&str], ActProp)] = &[
        (
            &["armour points", "armor points", "armour value"],
            ActProp::ArmourPoints,
        ),
        (&["helmet"], ActProp::Worn(Gear::Head)),
        (&["chestplate"], ActProp::Worn(Gear::Chest)),
        (&["leggings"], ActProp::Worn(Gear::Legs)),
        (&["boots"], ActProp::Worn(Gear::Feet)),
        (&["armour", "armor"], ActProp::Armour),
        (
            &[
                "off hand item",
                "offhand item",
                "off-hand item",
                "off hand tool",
                "offhand tool",
                "off-hand tool",
            ],
            ActProp::OffHand,
        ),
        (OFF_HAND, ActProp::OffHand),
        (
            &["max durability", "maximum durability"],
            ActProp::MaxDurability,
        ),
        (&["durability"], ActProp::Durability),
        (&["damage value"], ActProp::DamageValue),
        (&["enchantments"], ActProp::Enchantments),
        (&["custom name", "display name"], ActProp::CustomName),
        (&["lore"], ActProp::Lore),
        (&["max stack size", "maximum stack size"], ActProp::MaxStack),
        (
            &["current hotbar slot", "hotbar slot", "held slot"],
            ActProp::HotbarSlot,
        ),
        (&["slot"], ActProp::SlotNumber),
        (&["saturation"], ActProp::Saturation),
        (&["level progress"], ActProp::LevelProgress),
        (
            &["total experience", "experience", "xp"],
            ActProp::Experience,
        ),
        (&["absorption"], ActProp::Absorption),
        (&["remaining air", "oxygen", "air"], ActProp::Air),
        (&["gamemode", "game mode"], ActProp::GameMode),
        (
            &["active potion effects", "potion effects"],
            ActProp::Effects,
        ),
        (&["vehicle"], ActProp::Vehicle),
        (&["passengers", "passenger"], ActProp::Passengers),
        (&["target"], ActProp::Target),
        (&["owner", "tamer"], ActProp::Owner),
        (&["lines", "text"], ActProp::Lines),
    ];
    PROPS
        .iter()
        .find(|(words, _)| line.one_of(words))
        .map(|(_, prop)| Prop::Act(*prop))
}

fn state(line: &mut Phrase) -> Option<(State, bool)> {
    const STATES: &[(&[&str], State, bool)] = &[
        (&["a baby", "baby"], State::Baby, true),
        (&["an adult", "adult"], State::Adult, true),
        (&["on fire", "burning", "ignited"], State::OnFire, true),
        (&["tamed", "tame"], State::Tamed, true),
        (
            &["hostile", "a monster", "a hostile mob"],
            State::Hostile,
            true,
        ),
        (&["a player"], State::Player, true),
        (&["sneaking", "crouching"], State::Sneaking, true),
        (&["sprinting"], State::Sprinting, true),
        (&["swimming"], State::Swimming, true),
        (&["gliding"], State::Gliding, true),
        (&["sleeping", "asleep"], State::Sleeping, true),
        (&["awake"], State::Sleeping, false),
        (&["sitting"], State::Sitting, true),
        (&["invisible"], State::Invisible, true),
        (&["visible"], State::Invisible, false),
        (&["glowing"], State::Glowing, true),
        (&["sheared"], State::Sheared, true),
        (&["charged"], State::Charged, true),
        (&["saddled"], State::Saddled, true),
        (&["riding"], State::Riding, true),
        (&["damaged"], State::Damaged, true),
        (&["edible"], State::Edible, true),
        (&["fully grown", "ripe"], State::Ripe, true),
        (&["open", "opened"], State::Open, true),
        (&["closed"], State::Open, false),
        (
            &["turned on", "switched on", "powered"],
            State::Powered,
            true,
        ),
        (
            &["turned off", "switched off", "unpowered"],
            State::Powered,
            false,
        ),
    ];
    STATES
        .iter()
        .find(|(words, ..)| line.one_of(words))
        .map(|(_, state, holds)| (*state, *holds))
}

const FROM_CHEST: &[&str] = &[
    "of chest",
    "of the chest",
    "in chest",
    "in the chest",
    "from chest",
    "from the chest",
];

/// `slot`, however it is put, when a number follows.
fn slot_word(line: &mut Phrase) -> bool {
    let start = line.at;
    line.word("the");
    line.one_of(&["item in", "items in"]);
    line.word("the");
    line.word("hotbar");
    if line.word("slot") && !is_word(line, 0, "of") && !line.done() {
        return true;
    }
    line.at = start;
    false
}

impl Scope {
    /// One of our effects, or `None` with the line where it was.
    pub(super) fn act_effect(&mut self, line: &mut Phrase) -> Parsed<Option<Statement>> {
        let start = line.at;
        let effect = self.act_effect_inner(line)?;
        if effect.is_none() {
            line.at = start;
        }
        Ok(effect)
    }

    fn act_effect_inner(&mut self, line: &mut Phrase) -> Parsed<Option<Statement>> {
        use ActEffect as A;
        let Some(verb) = line.any_word() else {
            return Ok(None);
        };
        let effect = match verb.to_lowercase().as_str() {
            "place" => {
                let item = self.expr(line)?;
                let spot = if line.one_of(&["at", "in"]) {
                    Spot::At
                } else if line.one_of(&["on top of", "onto", "on", "above"]) {
                    Spot::On
                } else if line.one_of(&["against", "next to"]) {
                    Spot::Against
                } else if line.one_of(&["below", "under"]) {
                    Spot::Below
                } else {
                    return Err(format!(
                        "say where to place it: at, on, below or against something{}",
                        line.before()
                    ));
                };
                A::Place {
                    item,
                    spot,
                    target: self.place(line)?,
                }
            }
            "use" | "click" | "right-click" | "interact" | "right" => {
                return self.use_item(line).map(|e| e.map(Statement::act));
            }
            "press" | "push" | "pull" | "flip" | "ring" => {
                return Ok(Some(Statement::Use(self.place(line)?)));
            }
            "left" => {
                line.expect(&["click on", "click"])?;
                A::LeftClick(self.place(line)?)
            }
            "left-click" | "punch" => {
                line.word("on");
                A::LeftClick(self.place(line)?)
            }
            "feed" | "breed" => {
                let first = self.expr(line)?;
                if line.word("with") {
                    let item = TendItem::Given(self.expr(line)?);
                    A::Tend {
                        item,
                        targets: first,
                    }
                } else if line.word("to") {
                    A::Tend {
                        item: TendItem::Given(first),
                        targets: self.expr(line)?,
                    }
                } else {
                    A::Tend {
                        item: TendItem::Food,
                        targets: first,
                    }
                }
            }
            "shear" => A::Tend {
                item: TendItem::Fixed("shears"),
                targets: self.expr(line)?,
            },
            "milk" => A::Tend {
                item: TendItem::Fixed("bucket"),
                targets: self.expr(line)?,
            },
            "tame" => {
                let targets = self.expr(line)?;
                let item = line.word("with").then(|| self.expr(line)).transpose()?;
                A::Tend {
                    item: TendItem::Taming(item),
                    targets,
                }
            }
            "ride" | "mount" => A::Ride(self.expr(line)?),
            "dismount" => A::Dismount,
            "get" if line.one_of(&["off", "down"]) => A::Dismount,
            "get" if line.phrase("out of bed") => A::WakeUp,
            "wake" if line.word("up") => A::WakeUp,
            "sleep" => {
                let bed = line.word("in").then(|| self.place(line)).transpose()?;
                A::Sleep(bed)
            }
            "plant" => {
                let item = self.expr(line)?;
                line.expect(&["on", "at", "in"])?;
                A::Plant {
                    item,
                    target: self.place(line)?,
                }
            }
            "harvest" => {
                let target = self.place(line)?;
                let replant = line.one_of(&["and replant", "and replanting", "replanting"]);
                line.word("it");
                A::Harvest { target, replant }
            }
            "fill" => {
                line.one_of(&["blocks between", "between", "from"]);
                let from = self.place(line)?;
                line.expect(&["to", "and"])?;
                let to = self.place(line)?;
                line.expect(&["with"])?;
                A::Fill {
                    from,
                    to,
                    item: self.expr(line)?,
                }
            }
            "turn" | "switch" => {
                if verb.eq_ignore_ascii_case("switch") && line.word("to") {
                    if !slot_word(line) {
                        return Err("write switch to slot, and its number".into());
                    }
                    return Ok(Some(Statement::act(A::SelectSlot(self.expr(line)?))));
                }
                let on = if line.word("on") {
                    true
                } else if line.word("off") {
                    false
                } else {
                    return Ok(None);
                };
                A::Switch {
                    target: self.place(line)?,
                    on: Some(on),
                }
            }
            "activate" | "deactivate" => A::Switch {
                on: Some(verb.eq_ignore_ascii_case("activate")),
                target: self.place(line)?,
            },
            "toggle" => A::Switch {
                target: self.place(line)?,
                on: None,
            },
            "close" => {
                let start = line.at;
                if line.done()
                    || line.one_of(&["the chest", "chest", "the inventory", "inventory"])
                        && line.done()
                {
                    return Ok(None);
                }
                line.at = start;
                A::Switch {
                    target: self.place(line)?,
                    on: Some(false),
                }
            }
            "wear" => self.wear(line)?,
            "put" if line.word("on") => self.wear(line)?,
            "make" if line.phrase("bot wear") => self.wear(line)?,
            "equip" => {
                if line.phrase("bot with") || is_word(line, 0, "best") {
                    self.wear(line)?
                } else {
                    A::Equip(self.expr(line)?)
                }
            }
            "take" if line.word("off") => self.take_off(line)?,
            "unequip" => self.take_off(line)?,
            "take" if slot_word(line) => {
                let slot = self.expr(line)?;
                line.expect(&[
                    "from chest",
                    "from the chest",
                    "from it",
                    "out of the chest",
                ])?;
                A::TakeSlot(slot)
            }
            "swap" => {
                if line.one_of(&["hands", "hand items", "held items"]) {
                    A::SwapHands
                } else {
                    if !slot_word(line) {
                        return Err("write swap hands, or swap slot 1 with slot 2".into());
                    }
                    let from = self.expr(line)?;
                    line.expect(&["with", "and"])?;
                    self.other_slot(from, line)?
                }
            }
            "move" if slot_word(line) => {
                let from = self.expr(line)?;
                line.expect(&["to", "into"])?;
                self.other_slot(from, line)?
            }
            "select" => {
                if !slot_word(line) {
                    return Err("write select slot, and its number".into());
                }
                A::SelectSlot(self.expr(line)?)
            }
            "hold" => {
                if slot_word(line) {
                    A::SelectSlot(self.expr(line)?)
                } else {
                    let item = self.expr(line)?;
                    if !line.one_of(&["in the", "in"]) {
                        return Ok(None);
                    }
                    line.expect(OFF_HAND)?;
                    A::HoldOffHand(item)
                }
            }
            "drop" | "throw" => {
                if slot_word(line) {
                    A::DropSlot(self.expr(line)?)
                } else if line.one_of(&["held item", "the held item", "item in hand"]) {
                    A::DropSlot(Expr::Prop(
                        Prop::Act(ActProp::HotbarSlot),
                        Box::new(Expr::Bot),
                    ))
                } else {
                    return Ok(None);
                }
            }
            "put" => {
                let item = self.amount(line)?;
                if !line.one_of(&["in slot", "into slot", "in the slot"]) {
                    return Ok(None);
                }
                let slot = self.expr(line)?;
                line.one_of(FROM_CHEST);
                A::PutInSlot { item, slot }
            }
            "craft" => {
                let what = self.expr(line)?;
                let at = line
                    .one_of(&["using", "with", "at", "in", "on"])
                    .then(|| self.place(line))
                    .transpose()?;
                A::Craft { what, at }
            }
            "smelt" | "cook" => {
                let what = self.amount(line)?;
                let (mut at, mut fuel) = (None, None);
                loop {
                    if line.one_of(&["using", "in", "at"]) {
                        at = Some(self.place(line)?);
                    } else if line.word("with") {
                        fuel = Some(self.expr(line)?);
                    } else {
                        break;
                    }
                }
                A::Smelt { what, at, fuel }
            }
            "rename" => {
                let item = self.expr(line)?;
                line.expect(&["to"])?;
                let name = self.expr(line)?;
                let at = line
                    .one_of(&["using", "with", "at", "in", "on"])
                    .then(|| self.place(line))
                    .transpose()?;
                A::Rename { item, name, at }
            }
            "kill" => {
                let target = self.expr(line)?;
                let limit = self.limit(line)?;
                A::Kill { target, limit }
            }
            "attack" | "hit" => {
                let target = self.expr(line)?;
                if !line.one_of(&["until it is dead", "until it dies", "until dead"]) {
                    return Ok(None);
                }
                let limit = self.limit(line)?;
                A::Kill { target, limit }
            }
            "shoot" => {
                line.word("at");
                A::Shoot(self.expr(line)?)
            }
            "block" if line.one_of(&["with the shield", "with shield", "with a shield"]) => {
                line.expect(&["for"])?;
                A::Shield(self.expr(line)?)
            }
            "raise" => {
                line.expect(&["shield", "the shield"])?;
                line.expect(&["for"])?;
                A::Shield(self.expr(line)?)
            }
            _ => return Ok(None),
        };
        Ok(Some(Statement::act(effect)))
    }

    fn use_item(&mut self, line: &mut Phrase) -> Parsed<Option<ActEffect>> {
        line.word("click");
        let start = line.at;
        if line.one_of(&["held item", "the held item", "item in hand"]) {
            if line.word("on") {
                let target = self.place(line)?;
                return Ok(Some(ActEffect::UseItem { item: None, target }));
            }
            if line.word("for") {
                return Ok(Some(ActEffect::UseHeldFor(self.expr(line)?)));
            }
            return Ok(None);
        }
        if let Ok(item) = self.expr(line)
            && line.word("on")
        {
            let target = self.place(line)?;
            return Ok(Some(ActEffect::UseItem {
                item: Some(item),
                target,
            }));
        }
        line.at = start;
        line.word("on");
        if let Ok(target) = self.place(line)
            && line.word("with")
        {
            let item = Some(self.expr(line)?);
            return Ok(Some(ActEffect::UseItem { item, target }));
        }
        Ok(None)
    }

    fn wear(&mut self, line: &mut Phrase) -> Parsed<ActEffect> {
        line.word("the");
        if line.one_of(&["best armour", "best armor"]) {
            return Ok(ActEffect::WearBest);
        }
        Ok(ActEffect::Wear(self.expr(line)?))
    }

    fn take_off(&mut self, line: &mut Phrase) -> Parsed<ActEffect> {
        let all = line.one_of(&[
            "everything",
            "all armour",
            "all armor",
            "all the armour",
            "armour",
            "armor",
        ]);
        Ok(ActEffect::TakeOff(if all {
            None
        } else {
            Some(self.expr(line)?)
        }))
    }

    fn other_slot(&mut self, from: Expr, line: &mut Phrase) -> Parsed<ActEffect> {
        if !slot_word(line) {
            return Err(format!("expected another slot{}", line.before()));
        }
        Ok(ActEffect::MoveSlot {
            from,
            to: self.expr(line)?,
        })
    }

    fn limit(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        line.one_of(&["for up to", "for at most"])
            .then(|| self.expr(line))
            .transpose()
    }

    /// One of our values, or `None` with the line where it was.
    pub(super) fn act_expr(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let start = line.at;
        if slot_word(line) {
            // What follows as `'s` belongs to the item, not the number.
            let number = Box::new(self.primary(line)?);
            if line.one_of(FROM_CHEST) {
                return Ok(Some(Expr::Act(ActExpr::ChestSlot(number))));
            }
            if line.one_of(&["of", "in"]) {
                line.expect(&["bot", "the bot", "inventory", "the inventory"])?;
                if line.sign("'s") {
                    line.expect(&["inventory"])?;
                }
            }
            return Ok(Some(Expr::Act(ActExpr::Slot(number))));
        }
        if line.one_of(&[
            "amount of empty slots",
            "number of empty slots",
            "amount of free slots",
            "number of free slots",
        ]) {
            if line.word("in") {
                line.expect(&["bot", "the bot", "inventory", "the inventory"])?;
                if line.sign("'s") {
                    line.expect(&["inventory"])?;
                }
            }
            return Ok(Some(Expr::Act(ActExpr::EmptySlots)));
        }
        if line.word("line") {
            let number = Box::new(self.owned(line)?);
            line.expect(&["of", "on"])?;
            let sign = Box::new(self.owned(line)?);
            return Ok(Some(Expr::Act(ActExpr::Line(number, sign))));
        }
        if line.one_of(&["best tool for", "best tool to mine", "best tool to break"]) {
            let block = Box::new(self.owned(line)?);
            return Ok(Some(Expr::Act(ActExpr::BestTool(block))));
        }
        if line.word("best") && line.word("weapon") {
            return Ok(Some(Expr::Act(ActExpr::BestWeapon)));
        }
        line.at = start;
        let long = line.one_of(&["enchantment level of", "enchant level of"]);
        if long || line.phrase("level of") {
            if let Some(name) = line.name(item::is_enchantment)
                && line.one_of(&["on", "of"])
            {
                let item = Box::new(self.owned(line)?);
                return Ok(Some(Expr::Act(ActExpr::EnchantLevel(name, item))));
            }
            if long {
                return Err(format!("there is no enchantment called {}", line.rest()));
            }
        }
        line.at = start;
        Ok(None)
    }

    pub(super) fn act_event_value(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let Some(Token::Word(word)) = line.peek() else {
            return Ok(None);
        };
        let word = word.to_lowercase();
        let ours = match self.event {
            Some(Event::Act(event)) => values_of(event),
            _ => &[],
        };
        let name = word.strip_prefix("event-");
        let start = line.at;
        // Skript's names for these two.
        let cause = line.one_of(&["damage cause", "event-cause"]);
        if cause || line.one_of(&["attacker", "event-attacker"]) {
            let name = if cause { "cause" } else { "attacker" };
            if ours.contains(&name) {
                return Ok(Some(Expr::Act(ActExpr::Event(name))));
            }
            if self.event == Some(Event::Damage) {
                return Ok(Some(Expr::Act(if cause {
                    ActExpr::DamageCause
                } else {
                    ActExpr::Attacker
                })));
            }
            line.at = start;
            return Err(format!("event-{name} only works inside on damage"));
        }
        let short = matches!(word.as_str(), "player" | "message");
        if let Some(found) = ours
            .iter()
            .find(|v| name == Some(v) || (short && word == **v))
        {
            line.at += 1;
            return Ok(Some(Expr::Act(ActExpr::Event(found))));
        }
        let Some(name) = name else {
            return Ok(None);
        };
        // Say where it does work.
        let phrases: Vec<&str> = EVENTS
            .iter()
            .filter(|e| e.values.contains(&name))
            .map(|e| e.phrases[0])
            .take(4)
            .collect();
        let old = matches!(name, "player" | "message" | "damage" | "world");
        if old && !matches!(self.event, Some(Event::Act(_))) || phrases.is_empty() {
            return Ok(None);
        }
        Err(format!(
            "event-{name} only works inside events that have it, such as on {}",
            phrases.join(", on ")
        ))
    }

    /// What follows `is` when it is about the state of something.
    pub(super) fn act_is(&mut self, left: Expr, line: &mut Phrase) -> Parsed<Result<Cond, Expr>> {
        if line.word("wearing") {
            let item = self.expr(line)?;
            return Ok(Ok(Cond::Act(ActCond::Wearing(left, item))));
        }
        if line.word("holding") {
            let item = self.expr(line)?;
            let off_hand = line.one_of(&["in the", "in"]);
            if off_hand {
                line.expect(OFF_HAND)?;
            }
            if !off_hand && matches!(left, Expr::Bot) {
                return Ok(Ok(Cond::Holding(item)));
            }
            return Ok(Ok(Cond::Act(ActCond::Holding {
                who: left,
                item,
                off_hand,
            })));
        }
        if line.word("enchanted") {
            let name = if line.word("with") {
                Some(
                    line.name(item::is_enchantment)
                        .ok_or_else(|| format!("there is no enchantment called {}", line.rest()))?,
                )
            } else {
                None
            };
            return Ok(Ok(Cond::Act(ActCond::Enchanted(left, name))));
        }
        Ok(match state(line) {
            Some((state, true)) => Ok(Cond::Act(ActCond::Is(left, state))),
            Some((state, false)) => Ok(Cond::Not(Box::new(Cond::Act(ActCond::Is(left, state))))),
            None => Err(left),
        })
    }

    /// `bot has potion effect speed`.
    pub(super) fn act_has(&mut self, line: &mut Phrase) -> Parsed<Option<Cond>> {
        let start = line.at;
        line.one_of(&["any active", "any", "an active", "the", "a"]);
        if !line.one_of(&["potion effects", "potion effect", "potion", "effect"]) {
            line.at = start;
            return Ok(None);
        }
        // "bot has potion" is about an item.
        if line.done() && is_word(line, -1, "potion") {
            line.at = start;
            return Ok(None);
        }
        line.one_of(&["of"]);
        let effect = line.name(item::is_effect);
        if effect.is_none() && !(line.done() || starts_joining(line)) {
            return Err(format!("there is no potion effect called {}", line.rest()));
        }
        Ok(Some(Cond::Act(ActCond::HasEffect(effect))))
    }
}

fn starts_joining(line: &Phrase) -> bool {
    ["and", "or", "for"].iter().any(|w| is_word(line, 0, w))
        || line.peek() == Some(&Token::Sign(")"))
}

impl Statement {
    fn act(effect: ActEffect) -> Self {
        Self::Act(Box::new(effect))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_of_day_count_from_six_in_the_morning() {
        for (text, ticks) in [
            ("6:00", 0),
            ("18:00", 12000),
            ("0:00", 18000),
            ("6 pm", 12000),
            ("12:30 am", 18500),
            ("noon", 6000),
        ] {
            let tokens = tokens(text).unwrap();
            assert_eq!(time_of_day(&mut Phrase::new(&tokens)), Ok(ticks), "{text}");
        }
        assert!(parse("at 25:00:\n\tjump").is_err());
    }

    #[test]
    fn event_mistakes_are_explained() {
        for (source, expected) in [
            (
                "on break of dimond ore:\n\tjump",
                "there is no block called",
            ),
            ("on death of moon:\n\tjump", "there is no mob called"),
            (
                "on chat:\n\tprint event-block",
                "event-block only works inside",
            ),
            (
                "on heal:\n\tprint event-item",
                "event-item only works inside",
            ),
            (
                "on chat:\n\tprint attacker",
                "event-attacker only works inside",
            ),
            (
                "on break:\n\tprint event-message",
                "event-message only works",
            ),
            (
                "on player coming within 500 blocks:\n\tjump",
                "the distance has",
            ),
        ] {
            let got = parse(source).expect_err(source);
            assert!(got.contains(expected), "{source:?} gave {got:?}");
        }
    }
}
