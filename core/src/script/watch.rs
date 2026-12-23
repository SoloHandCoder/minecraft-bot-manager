//! Notices what happens around a bot, for the events of scripts and for things
//! Azalea doesn't keep track of itself.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use azalea::{
    BlockPos, Client, FormattedText, Vec3,
    block::BlockState,
    client_chat::ChatPacket,
    codec::Codec,
    entity::{ActiveEffects, EntityDataValue, inventory::Inventory},
    protocol::{
        packets::game::{ClientboundGamePacket, c_boss_event::Operation, c_game_event::EventType},
        simdnbt::owned::NbtCompound,
    },
    registry::{
        Holder, Registry,
        builtin::{BlockEntityKind, BlockKind, EntityKind, MobEffect},
        data::{DamageKind, WorldClock},
        item::{ItemStack, components::EquipmentSlot},
    },
};
use parking_lot::Mutex;
use tokio::sync::broadcast;

use super::{
    act_ast::{ActEvent, Gear},
    interp::{GameEvent, Happening},
    item::Stack,
    value::{Entity, Value},
    world,
};
use crate::bot::short;

/// The most things of one kind to remember. Servers with more than this in
/// view are rare, and only the rest is forgotten.
const REMEMBER: usize = 4096;
/// The most events to pass on in one tick.
const PER_TICK: usize = 64;
/// How near a block has to be for a change to it to count.
const NEAR: f64 = 16.0;
const TICKS_PER_DAY: u64 = 24000;

/// What scripts can ask about the world around the bot.
#[derive(Default)]
pub struct Watch {
    /// What all running scripts together wait for.
    wanted: AtomicU64,
    /// The same for each script.
    scripts: Mutex<HashMap<u64, u64>>,
    seen: Mutex<Seen>,
}

#[derive(Default)]
struct Seen {
    equipment: HashMap<i32, HashMap<u8, ItemStack>>,
    passengers: HashMap<i32, Vec<i32>>,
    signs: HashMap<BlockPos, Vec<String>>,
    clock: Option<(f64, f64, Instant)>,
    attacker: Option<Entity>,
    cause: Option<String>,
    /// The last text above the hotbar, where the game says why something fails.
    notice: Option<(String, Instant)>,
}

fn remember<K: std::hash::Hash + Eq, V>(map: &mut HashMap<K, V>, key: K, value: V) {
    if map.len() < REMEMBER || map.contains_key(&key) {
        map.insert(key, value);
    }
}

impl Watch {
    /// Says which events a script waits for, or none once it has ended.
    pub fn want(&self, script: u64, events: u64) {
        let mut scripts = self.scripts.lock();
        if events == 0 {
            scripts.remove(&script);
        } else {
            scripts.insert(script, events);
        }
        let all = scripts.values().fold(0, |all, events| all | events);
        self.wanted.store(all, Ordering::Relaxed);
    }

    pub fn wants(&self, event: ActEvent) -> bool {
        self.wanted.load(Ordering::Relaxed) & event.bit() != 0
    }

    pub fn equipment(&self, id: i32, slot: EquipmentSlot) -> Option<Stack> {
        let seen = self.seen.lock();
        Stack::read(seen.equipment.get(&id)?.get(&(slot as u8))?, None)
    }

    pub fn passengers(&self, id: i32) -> Vec<i32> {
        self.seen
            .lock()
            .passengers
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn vehicle(&self, id: i32) -> Option<i32> {
        self.seen
            .lock()
            .passengers
            .iter()
            .find(|(_, riders)| riders.contains(&id))
            .map(|(vehicle, _)| *vehicle)
    }

    pub fn sign(&self, pos: BlockPos) -> Option<Vec<String>> {
        self.seen.lock().signs.get(&pos).cloned()
    }

    pub fn attacker(&self) -> Option<Entity> {
        self.seen.lock().attacker.clone()
    }

    pub fn damage_cause(&self) -> Option<String> {
        self.seen.lock().cause.clone()
    }

    /// In ticks since 6:00. The server only says now and then.
    pub fn time_of_day(&self) -> Option<u32> {
        let (ticks, rate, at) = self.seen.lock().clock?;
        let now = ticks + at.elapsed().as_secs_f64() * 20.0 * rate;
        Some((now as u64 % TICKS_PER_DAY) as u32)
    }

    /// Why the game refused something, if it said so since then.
    pub fn notice_since(&self, since: Instant) -> Option<String> {
        self.seen
            .lock()
            .notice
            .as_ref()
            .filter(|(_, at)| *at >= since)
            .map(|(text, _)| text.clone())
    }
}

/// What the bot was like a tick ago.
#[derive(Default)]
struct Before {
    health: Option<f32>,
    food: Option<u32>,
    level: Option<u32>,
    experience: Option<u32>,
    effects: Option<HashMap<MobEffect, i32>>,
    slots: Option<(Vec<ItemStack>, usize)>,
    screen: Option<i32>,
    title: String,
}

/// Turns what the server sends into events. Runs with the connection.
pub struct Watcher {
    watch: Arc<Watch>,
    events: broadcast::Sender<GameEvent>,
    before: Before,
    /// The last thing the bot had in each place that can wear out.
    gear: HashMap<u8, Stack>,
    /// Items lying around, to know what was picked up.
    items: HashMap<i32, ItemStack>,
    /// Who is digging where.
    digging: HashMap<BlockPos, i32>,
    /// Where something was just put, until the server says what.
    placed: HashMap<BlockPos, Instant>,
    chests: HashMap<BlockPos, bool>,
    last_chest: Option<(BlockPos, bool, Instant)>,
    raining: bool,
    thunder: bool,
    respawned: Option<(ActEvent, Instant)>,
    sent: usize,
}

impl Watcher {
    pub fn new(watch: Arc<Watch>, events: broadcast::Sender<GameEvent>) -> Self {
        Self {
            watch,
            events,
            before: Before::default(),
            gear: HashMap::new(),
            items: HashMap::new(),
            digging: HashMap::new(),
            placed: HashMap::new(),
            chests: HashMap::new(),
            last_chest: None,
            raining: false,
            thunder: false,
            respawned: None,
            sent: 0,
        }
    }

    fn wants(&self, event: ActEvent) -> bool {
        self.watch.wants(event)
    }

    fn send(&mut self, event: ActEvent, about: Option<String>, values: Vec<(&'static str, Value)>) {
        if self.wants(event) && self.sent < PER_TICK {
            self.sent += 1;
            let happening = Happening {
                event,
                about,
                values,
            };
            // Fails if no script runs any more, which is fine.
            let _ = self.events.send(GameEvent::Act(Arc::new(happening)));
        }
    }

    fn send_text(&mut self, event: ActEvent, text: &FormattedText) {
        if self.wants(event) {
            let text = text.to_string();
            if !text.is_empty() {
                self.send(event, None, vec![("message", Value::Text(text))]);
            }
        }
    }

    fn send_entity(&mut self, event: ActEvent, entity: Option<Entity>) {
        if let Some(entity) = entity {
            let about = Some(entity.kind.clone());
            let values = vec![("entity", Value::Entity(Box::new(entity)))];
            self.send(event, about, values);
        }
    }

    pub fn chat(&mut self, packet: &ChatPacket) {
        let (sender, message) = packet.split_sender_and_content();
        if packet.is_whisper() {
            if let Some(sender) = sender {
                self.send(
                    ActEvent::Whisper,
                    Some(sender.clone()),
                    vec![
                        ("player", Value::Text(sender)),
                        ("message", Value::Text(message)),
                    ],
                );
            }
        } else if let ChatPacket::System(p) = packet {
            if p.overlay {
                self.send_text(ActEvent::ActionBar, &p.content);
                self.watch.seen.lock().notice = Some((message, Instant::now()));
            } else if sender.is_none() {
                self.send_text(ActEvent::ServerMessage, &p.content);
            }
        }
    }

    pub fn packet(&mut self, client: &Client, packet: &ClientboundGamePacket) {
        use ClientboundGamePacket as P;
        match packet {
            P::SetEquipment(p) => {
                let mut seen = self.watch.seen.lock();
                if seen.equipment.len() < REMEMBER || seen.equipment.contains_key(&p.entity_id.0) {
                    let worn = seen.equipment.entry(p.entity_id.0).or_default();
                    for (slot, item) in &p.slots.slots {
                        worn.insert(*slot as u8, item.clone());
                    }
                }
            }
            P::SetPassengers(p) => {
                let me = my_id(client);
                let riders: Vec<i32> = p.passengers.iter().map(|id| id.0).collect();
                let rides = me.is_some_and(|me| riders.contains(&me));
                let rode = me.and_then(|me| self.watch.vehicle(me)) == Some(p.vehicle.0);
                {
                    let mut seen = self.watch.seen.lock();
                    if riders.is_empty() {
                        seen.passengers.remove(&p.vehicle.0);
                    } else {
                        remember(&mut seen.passengers, p.vehicle.0, riders);
                    }
                }
                if rides != rode {
                    let event = if rides {
                        ActEvent::Mount
                    } else {
                        ActEvent::Dismount
                    };
                    if self.wants(event) {
                        self.send_entity(event, world::find(client, p.vehicle.0));
                    }
                }
            }
            P::RemoveEntities(p) => {
                let me = my_id(client);
                for id in &p.entity_ids {
                    let ridden =
                        me.is_some() && me.and_then(|me| self.watch.vehicle(me)) == Some(id.0);
                    if ridden && self.wants(ActEvent::Dismount) {
                        self.send_entity(ActEvent::Dismount, world::find(client, id.0));
                    }
                    let mut seen = self.watch.seen.lock();
                    seen.equipment.remove(&id.0);
                    seen.passengers.remove(&id.0);
                    self.items.remove(&id.0);
                }
            }
            P::AddEntity(p) => {
                if p.entity_type == EntityKind::Item {
                    remember(&mut self.items, p.id.0, ItemStack::Empty);
                } else if p.entity_type != EntityKind::ExperienceOrb && self.wants(ActEvent::Spawn)
                {
                    let name = client
                        .tab_list()
                        .ok()
                        .and_then(|list| Some(list.get(&p.uuid)?.profile.name.clone()));
                    self.send_entity(
                        ActEvent::Spawn,
                        Some(Entity {
                            id: p.id.0,
                            kind: short(&p.entity_type.to_string()),
                            name,
                            profession: None,
                            item: None,
                            pos: [p.position.x, p.position.y, p.position.z],
                        }),
                    );
                }
            }
            P::SetEntityData(p) => {
                if let Some(known) = self.items.get_mut(&p.id.0) {
                    for data in &p.packed_items.0 {
                        if let EntityDataValue::ItemStack(item) = &data.value {
                            *known = item.clone();
                        }
                    }
                }
            }
            P::TakeItemEntity(p) => {
                if my_id(client) == Some(p.player_id.0) && self.wants(ActEvent::Pickup) {
                    let item = self
                        .items
                        .get(&(p.item_id as i32))
                        .and_then(|i| Stack::read(i, None));
                    if let Some(mut item) = item {
                        item.count = p.amount as i32;
                        self.send(
                            ActEvent::Pickup,
                            Some(item.name.clone()),
                            vec![("item", Value::Stack(Box::new(item)))],
                        );
                    }
                }
            }
            P::DamageEvent(p) => self.damage(
                client,
                p.entity_id.0,
                p.source_type_id,
                p.source_cause_id.0.map(|id| id.0),
            ),
            P::EntityEvent(p) => {
                let me = my_id(client) == Some(p.entity_id.0);
                match p.event_id {
                    3 if !me && self.wants(ActEvent::EntityDeath) => {
                        self.send_entity(ActEvent::EntityDeath, world::find(client, p.entity_id.0));
                    }
                    47..=52 if me => {
                        let gear = match p.event_id {
                            47 => Gear::Hand,
                            48 => Gear::OffHand,
                            49 => Gear::Head,
                            50 => Gear::Chest,
                            51 => Gear::Legs,
                            _ => Gear::Feet,
                        };
                        if let Some(item) = self.gear.remove(&(gear as u8)) {
                            self.send(
                                ActEvent::ToolBreak,
                                Some(item.name.clone()),
                                vec![("item", Value::Stack(Box::new(item)))],
                            );
                        }
                    }
                    _ => {}
                }
            }
            P::LevelEvent(p) if p.event_type == 2001 => {
                let digger = self.digging.remove(&p.pos);
                if self.wants(ActEvent::Break) {
                    let kind = BlockState::try_from(p.data).map(BlockKind::from);
                    if let Ok(kind) = kind {
                        let digger = digger
                            .and_then(|id| world::find(client, id)?.name)
                            .map_or(Value::None, Value::Text);
                        let (about, mut values) = block_values(p.pos, kind);
                        values.push(("player", digger));
                        self.send(ActEvent::Break, about, values);
                    }
                }
            }
            P::BlockDestruction(p) if self.wants(ActEvent::Break) => {
                remember(&mut self.digging, p.pos, p.id.0);
            }
            P::Sound(p) if self.wants(ActEvent::Place) => {
                let name = match &p.sound {
                    Holder::Reference(kind) => kind.to_string(),
                    Holder::Direct(custom) => custom.sound_id.to_string(),
                };
                if name.ends_with(".place") || name.contains(".plant") {
                    let pos = BlockPos::new(p.x >> 3, p.y >> 3, p.z >> 3);
                    remember(&mut self.placed, pos, Instant::now());
                }
            }
            P::BlockUpdate(p) => self.block(client, p.pos, p.block_state),
            P::SectionBlocksUpdate(p) => {
                if self.placed.is_empty()
                    && !self.wants(ActEvent::BlockChange)
                    && self.watch.seen.lock().signs.is_empty()
                {
                    return;
                }
                for change in &p.states {
                    self.block(client, p.section_pos + change.pos, change.state);
                }
            }
            P::BlockEvent(p) => {
                let chest = matches!(
                    p.block,
                    BlockKind::Chest | BlockKind::TrappedChest | BlockKind::EnderChest
                ) || p.block.to_string().ends_with("chest")
                    || p.block.to_string().ends_with("shulker_box");
                if chest && p.action_id == 1 {
                    self.chest(p.pos, p.block, p.action_parameter > 0);
                }
            }
            P::OpenScreen(p) => self.before.title = p.title.to_string(),
            P::GameEvent(p) => match p.event {
                EventType::StartRaining => self.weather(true, self.thunder),
                EventType::StopRaining => self.weather(false, false),
                EventType::ThunderLevelChange => self.weather(self.raining, p.param > 0.9),
                _ => {}
            },
            P::SetTime(p) => {
                if let Some(clock) = p.clock_updates.get(&WorldClock::Overworld) {
                    let ticks = clock.total_ticks as f64 + f64::from(clock.partial_tick);
                    self.watch.seen.lock().clock =
                        Some((ticks, f64::from(clock.rate), Instant::now()));
                }
            }
            P::Explode(p) => {
                self.send(
                    ActEvent::Explosion,
                    None,
                    vec![(
                        "location",
                        Value::Place([p.center.x, p.center.y, p.center.z]),
                    )],
                );
            }
            P::SetTitleText(p) => self.send_text(ActEvent::Title, &p.text),
            P::SetActionBarText(p) => {
                self.send_text(ActEvent::ActionBar, &p.text);
                self.watch.seen.lock().notice = Some((p.text.to_string(), Instant::now()));
            }
            P::BossEvent(p) => match &p.operation {
                Operation::Add(add) => self.send_text(ActEvent::BossBar, &add.name),
                Operation::UpdateName(name) => self.send_text(ActEvent::BossBar, name),
                _ => {}
            },
            P::Respawn(p) => {
                // Nothing is kept after a death, but it is when changing worlds.
                let event = if p.data_to_keep & 1 == 0 {
                    ActEvent::Respawn
                } else {
                    ActEvent::WorldChange
                };
                self.respawned = Some((event, Instant::now()));
                let before = Before {
                    title: std::mem::take(&mut self.before.title),
                    ..Before::default()
                };
                self.before = before;
                self.items.clear();
                self.digging.clear();
                self.placed.clear();
                self.chests.clear();
                let mut seen = self.watch.seen.lock();
                seen.equipment.clear();
                seen.passengers.clear();
                seen.signs.clear();
            }
            P::LevelChunkWithLight(p) => {
                for block in &p.chunk_data.block_entities {
                    if !is_sign(block.kind) {
                        continue;
                    }
                    let pos = BlockPos::new(
                        p.x * 16 + i32::from(block.packed_xz >> 4),
                        i32::from(block.y as i16),
                        p.z * 16 + i32::from(block.packed_xz & 15),
                    );
                    if let Some(tag) = &block.tag.0 {
                        remember(&mut self.watch.seen.lock().signs, pos, sign_lines(tag));
                    }
                }
            }
            P::ForgetLevelChunk(p) => {
                self.watch
                    .seen
                    .lock()
                    .signs
                    .retain(|pos, _| pos.x >> 4 != p.pos.x || pos.z >> 4 != p.pos.z);
            }
            P::BlockEntityData(p) => {
                if is_sign(p.block_entity_type)
                    && let azalea::protocol::simdnbt::owned::Nbt::Some(tag) = &p.tag
                {
                    remember(&mut self.watch.seen.lock().signs, p.pos, sign_lines(tag));
                }
            }
            _ => {}
        }
    }

    fn damage(&mut self, client: &Client, id: i32, kind: u32, cause: Option<i32>) {
        let me = my_id(client) == Some(id);
        if !me && !self.wants(ActEvent::EntityDamage) {
            return;
        }
        let kind = client
            .world()
            .ok()
            .and_then(|w| {
                w.read()
                    .registries
                    .contents
                    .protocol_id_to_identifier(&DamageKind::NAME, kind)
            })
            .map(|name| short(&name.to_string()).replace('_', " "));
        let attacker = cause.and_then(|id| world::find(client, id));
        if me {
            let mut seen = self.watch.seen.lock();
            seen.attacker = attacker;
            seen.cause = kind;
        } else if let Some(entity) = world::find(client, id) {
            let about = Some(entity.kind.clone());
            let values = vec![
                ("entity", Value::Entity(Box::new(entity))),
                (
                    "attacker",
                    attacker.map_or(Value::None, |a| Value::Entity(Box::new(a))),
                ),
                ("cause", kind.map_or(Value::None, Value::Text)),
            ];
            self.send(ActEvent::EntityDamage, about, values);
        }
    }

    fn block(&mut self, client: &Client, pos: BlockPos, state: BlockState) {
        let kind = BlockKind::from(state);
        if !short(&kind.to_string()).ends_with("sign") {
            self.watch.seen.lock().signs.remove(&pos);
        }
        let near = |client: &Client| {
            client
                .position()
                .is_ok_and(|here| pos.center().distance_to(here) <= NEAR)
        };
        if !state.is_air()
            && let Some(at) = self.placed.remove(&pos)
            && at.elapsed() < Duration::from_secs(1)
        {
            let (about, values) = block_values(pos, kind);
            self.send(ActEvent::Place, about, values);
        }
        if self.wants(ActEvent::BlockChange) && near(client) {
            let (about, values) = block_values(pos, kind);
            self.send(ActEvent::BlockChange, about, values);
        }
    }

    fn chest(&mut self, pos: BlockPos, kind: BlockKind, open: bool) {
        let was = self.chests.get(&pos).copied().unwrap_or(false);
        if open {
            remember(&mut self.chests, pos, true);
        } else {
            self.chests.remove(&pos);
        }
        if was == open {
            return;
        }
        // Both halves of a large chest say so.
        let twin = self.last_chest.is_some_and(|(other, was_open, at)| {
            was_open == open
                && at.elapsed() < Duration::from_millis(100)
                && (other - pos).length_manhattan() == 1
        });
        self.last_chest = Some((pos, open, Instant::now()));
        if !twin {
            let (_, values) = block_values(pos, kind);
            let event = if open {
                ActEvent::ChestOpen
            } else {
                ActEvent::ChestClose
            };
            self.send(event, None, values);
        }
    }

    fn weather(&mut self, raining: bool, thunder: bool) {
        let name = |raining, thunder| match (raining, thunder) {
            (true, true) => "thunder",
            (true, false) => "rain",
            _ => "clear",
        };
        let before = name(self.raining, self.thunder);
        (self.raining, self.thunder) = (raining, thunder);
        let now = name(raining, thunder);
        if now != before {
            let values = vec![("weather", Value::Text(now.to_owned()))];
            // When only the thunder ends, the rain doesn't start.
            let about = (before != "thunder" || now != "rain").then(|| now.to_owned());
            self.send(ActEvent::Weather, about, values);
        }
    }

    pub fn tick(&mut self, client: &Client) {
        use ActEvent as E;
        self.sent = 0;
        self.placed
            .retain(|_, at| at.elapsed() < Duration::from_secs(1));
        if self.digging.len() > 256 {
            self.digging.clear();
        }
        if let Some((event, at)) = self.respawned
            && at.elapsed() > Duration::from_millis(500)
            && client.health().is_ok_and(|h| h > 0.0)
        {
            self.respawned = None;
            self.send(event, None, vec![]);
        }
        if self.watch.wanted.load(Ordering::Relaxed) == 0 {
            // So that the next script doesn't hear of old changes.
            let title = std::mem::take(&mut self.before.title);
            self.before = Before {
                title,
                ..Before::default()
            };
            return;
        }

        let health = client.health().ok();
        if let (Some(now), Some(before)) = (health, self.before.health)
            && now != before
        {
            let values = || {
                vec![
                    ("health", Value::Number(tidy(now))),
                    ("change", Value::Number(tidy(now - before))),
                ]
            };
            self.send(E::HealthChange, None, values());
            if now > before && before > 0.0 {
                self.send(E::Heal, None, values());
            }
        }
        self.before.health = health;

        let food = client.hunger().ok().map(|h| h.food);
        self.count_change(E::HungerChange, "food", food, self.before.food);
        self.before.food = food;

        let (level, total) = client
            .experience()
            .map(|e| (Some(e.level), Some(e.total)))
            .unwrap_or_default();
        self.count_change(E::LevelChange, "level", level, self.before.level);
        self.count_change(
            E::ExperienceChange,
            "experience",
            total,
            self.before.experience,
        );
        (self.before.level, self.before.experience) = (level, total);

        if self.wants(E::EffectStart) || self.wants(E::EffectEnd) {
            self.effects(client);
        }
        if [E::InventoryChange, E::HeldItemChange, E::ToolBreak]
            .into_iter()
            .any(|e| self.wants(e))
        {
            self.slots(client);
        }
        if self.wants(E::ScreenOpen) || self.wants(E::ScreenClose) {
            let now = client.component::<Inventory>().ok().map(|i| i.id);
            if let (Some(now), Some(before)) = (now, self.before.screen)
                && now != before
            {
                let title = Value::Text(self.before.title.clone());
                let event = if now == 0 {
                    E::ScreenClose
                } else {
                    E::ScreenOpen
                };
                self.send(event, None, vec![("title", title)]);
            }
            self.before.screen = now;
        }
    }

    fn count_change(
        &mut self,
        event: ActEvent,
        name: &'static str,
        now: Option<u32>,
        before: Option<u32>,
    ) {
        if let (Some(now), Some(before)) = (now, before)
            && now != before
        {
            let change = f64::from(now) - f64::from(before);
            let values = vec![
                (name, Value::Number(now.into())),
                ("change", Value::Number(change)),
            ];
            self.send(event, None, values);
        }
    }

    fn effects(&mut self, client: &Client) {
        let Ok(now) = client.component::<ActiveEffects>().map(|effects| {
            effects
                .0
                .iter()
                .map(|(kind, data)| (*kind, (data.amplifier + 1, data.duration)))
                .collect::<HashMap<_, _>>()
        }) else {
            return;
        };
        let levels = now
            .iter()
            .map(|(kind, (level, _))| (*kind, *level))
            .collect();
        let Some(before) = self.before.effects.replace(levels) else {
            return;
        };
        for (kind, (level, ticks)) in &now {
            if before.get(kind) != Some(level) {
                let name = short(&kind.to_string());
                let mut values = vec![
                    ("effect", Value::Text(name.replace('_', " "))),
                    ("level", Value::Number((*level).into())),
                ];
                // Some last forever.
                if *ticks >= 0 {
                    values.push(("time", Value::Span(f64::from(*ticks) / 20.0)));
                }
                self.send(ActEvent::EffectStart, Some(name), values);
            }
        }
        for kind in before.keys().filter(|k| !now.contains_key(k)) {
            let name = short(&kind.to_string());
            let values = vec![("effect", Value::Text(name.replace('_', " ")))];
            self.send(ActEvent::EffectEnd, Some(name), values);
        }
    }

    fn slots(&mut self, client: &Client) {
        let Some((now, held)) = world::slots(client) else {
            return;
        };
        for gear in [
            Gear::Hand,
            Gear::OffHand,
            Gear::Head,
            Gear::Chest,
            Gear::Legs,
            Gear::Feet,
        ] {
            let item = world::own_gear(client, gear).filter(|i| i.max_damage > 0);
            if let Some(item) = item {
                self.gear.insert(gear as u8, item);
            }
        }
        let after = (now, held);
        let Some((before, was_held)) = self.before.slots.replace(after.clone()) else {
            return;
        };
        let (now, held) = after;
        let value = |item: &ItemStack, slot| {
            Stack::read(item, Some(slot)).map_or(Value::None, |s| Value::Stack(Box::new(s)))
        };
        let values = |old: &ItemStack, new: &ItemStack, slot: usize| {
            vec![
                ("item", value(new, slot)),
                ("old-item", value(old, slot)),
                ("slot", Value::Number(slot as f64)),
            ]
        };
        let about = |old: &ItemStack, new: &ItemStack| {
            let item = if new.is_present() { new } else { old };
            Some(short(&item.kind().to_string()))
        };
        for (slot, (old, new)) in before.iter().zip(&now).enumerate() {
            if old != new {
                self.send(
                    ActEvent::InventoryChange,
                    about(old, new),
                    values(old, new, slot),
                );
            }
        }
        if let (Some(old), Some(new)) = (before.get(was_held), now.get(held))
            && (held != was_held || old.kind() != new.kind())
        {
            self.send(
                ActEvent::HeldItemChange,
                about(old, new),
                values(old, new, held),
            );
        }
    }
}

fn my_id(client: &Client) -> Option<i32> {
    client.minecraft_id().ok().map(|id| id.0)
}

/// Health comes with the tiny errors of small floating point numbers.
fn tidy(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}

pub fn block_values(
    pos: BlockPos,
    kind: BlockKind,
) -> (Option<String>, Vec<(&'static str, Value)>) {
    let name = short(&kind.to_string());
    let center: Vec3 = pos.center();
    let block = Value::Block {
        pos: [pos.x, pos.y, pos.z],
        name: name.clone(),
    };
    let place = Value::Place([center.x, f64::from(pos.y), center.z]);
    (Some(name), vec![("block", block), ("location", place)])
}

fn is_sign(kind: BlockEntityKind) -> bool {
    matches!(kind, BlockEntityKind::Sign | BlockEntityKind::HangingSign)
}

/// The four lines on the front, then those on the back if it has any.
fn sign_lines(tag: &NbtCompound) -> Vec<String> {
    let side = |name: &str| -> Vec<String> {
        let Some(messages) = tag.compound(name).and_then(|side| side.list("messages")) else {
            return vec![];
        };
        messages
            .as_nbt_tags()
            .iter()
            .map(|line| {
                // Lists of mixed things have some of them wrapped.
                let line = line.compound().and_then(|c| c.get("")).unwrap_or(line);
                FormattedText::codec_read(line)
                    .map(|text| text.to_string())
                    .unwrap_or_default()
            })
            .take(4)
            .collect()
    };
    let mut lines = side("front_text");
    let back = side("back_text");
    if back.iter().any(|line| !line.is_empty()) {
        lines.resize(4, String::new());
        lines.extend(back);
    }
    lines
}
