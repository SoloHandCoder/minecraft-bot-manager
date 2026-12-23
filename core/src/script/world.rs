//! Lets scripts act through a real bot.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    str::FromStr,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use azalea::{
    BlockPos, Client, Vec3, WalkDirection,
    block::BlockStates,
    container::{
        handle::{ContainerError, ContainerHandle},
        slot_ref::SlotRef,
    },
    core::entity_id::MinecraftEntityId,
    ecs::entity::Entity as EcsEntity,
    entity::{
        Position,
        metadata::{Health, ItemItem, VillagerVillagerData},
    },
    pathfinder::{
        PathfinderClientExt, PathfinderOpts,
        goals::{BlockPosGoal, Goal, RadiusGoal, ReachBlockPosGoal},
    },
    player::GameProfileComponent,
    registry::builtin::{BlockKind, ItemKind},
    world::WorldName,
};
use tokio::{
    sync::{
        Mutex,
        broadcast::{self, error::RecvError},
    },
    time::{Instant, sleep, timeout},
};

use super::{
    groups,
    interp::{Body, Chosen, Did, GameEvent, Walk, Wanted},
    names,
    near::{BlockSearch, FoundBlock},
    value::{Entity, Trade, Value},
};
use crate::{
    bot::{Session, inventory, short},
    trade::{self, MaxStack, Trading},
};

#[path = "world_act.rs"]
mod world_act;
pub(super) use world_act::{find, own_gear, slots};
#[path = "world_move.rs"]
mod world_move;
#[path = "world_near.rs"]
mod world_near;

const TICK: Duration = Duration::from_millis(50);
/// How close to get to a block to use it. The game allows 4.5, but from there a
/// look at something small, like a lever, can end inside its block without
/// touching it, and Azalea then doesn't click it.
const BLOCK_REACH: f64 = 3.5;
const ENTITY_REACH: f64 = 2.5;
const WALK_LIMIT: Duration = Duration::from_secs(120);
/// The longest message a server accepts.
const CHAT_LIMIT: usize = 256;

pub struct BotBody {
    /// Tells the scripts of a bot apart.
    id: u64,
    session: Session,
    events: Mutex<broadcast::Receiver<GameEvent>>,
    chest: RefCell<Option<Rc<ContainerHandle>>>,
    /// How often the script said to stop moving. A walk that sees this change
    /// ends, since Azalea may never report that it has.
    stops: Cell<u32>,
    legs: world_move::Legs,
}

/// Stops walking and digging. Azalea acts on this in its next update, and a
/// walk that starts before then would never finish.
fn let_go(session: &Session) {
    session.client.force_stop_pathfinding();
    session.client.left_click_mine(false);
    session.client.walk(WalkDirection::None);
    session.client.set_jumping(false);
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn vec3([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

fn block([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn item_kind(name: &str) -> Did<ItemKind> {
    if let Some(group) = name.strip_prefix('#') {
        return Err(format!("say which {} exactly", group.replace('_', " ")));
    }
    ItemKind::from_str(name).map_err(|_| format!("there is no item called {name}"))
}

pub(super) fn describe(client: &Client, entity: EcsEntity) -> Option<Entity> {
    let e = client.entity_ref_for(entity);
    // It may have left since we looked.
    let (Ok(id), Ok(pos), Ok(kind)) = (e.minecraft_id(), e.position(), e.kind()) else {
        return None;
    };
    let name = e
        .get_component::<GameProfileComponent>()
        .map(|p| p.name.clone());
    let profession = e
        .get_component::<VillagerVillagerData>()
        .map(|v| short(&v.profession.to_string()));
    let item = e
        .get_component::<ItemItem>()
        .map(|i| (short(&i.kind().to_string()), i.count()));
    Some(Entity {
        id: id.0,
        kind: short(&kind.to_string()),
        name,
        profession,
        item,
        pos: [pos.x, pos.y, pos.z],
    })
}

impl BotBody {
    /// How long to wait between two clicks. Servers before 1.17 ignore a click
    /// until the one before it is settled.
    pub(super) fn click_pause(&self) -> Duration {
        match self.session.translated {
            true => TICK * 4,
            false => Duration::ZERO,
        }
    }

    pub fn new(session: Session) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            events: Mutex::new(session.events.subscribe()),
            legs: world_move::Legs::new(session.walks.clone()),
            session,
            chest: RefCell::new(None),
            stops: Cell::new(0),
        }
    }

    fn client(&self) -> &Client {
        &self.session.client
    }

    fn describe(&self, entity: EcsEntity) -> Option<Entity> {
        describe(self.client(), entity)
    }

    fn entities(&self, range: f64, keep: impl Fn(&Entity) -> bool) -> Vec<Entity> {
        let client = self.client();
        let world = client.component::<WorldName>().map(|name| name.clone());
        let (Ok(here), Ok(world)) = (client.position(), world) else {
            return vec![];
        };
        // Azalea's `nearest_entities` locks its world twice at once, which
        // freezes the bot for good if something else wants to change it then.
        let mut nearest: Vec<(EcsEntity, f64)> = {
            let mut ecs = client.ecs.write();
            let mut all = ecs.query::<(EcsEntity, &WorldName, &Position)>();
            all.iter(&ecs)
                .filter(|(_, name, _)| **name == world)
                .map(|(id, _, pos)| (id, pos.distance_squared_to(here)))
                .collect()
        };
        nearest.sort_by(|a, b| a.1.total_cmp(&b.1));
        nearest
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| *id != client.entity)
            .filter_map(|id| self.describe(id))
            .take_while(|e| vec3(e.pos).distance_to(here) <= range)
            .filter(keep)
            .collect()
    }

    fn lookup(&self, id: i32) -> Did<EcsEntity> {
        self.client()
            .entity_id_by_minecraft_id(MinecraftEntityId(id))
            .ok()
            .flatten()
            .ok_or_else(|| "it is gone".into())
    }

    /// Walks to the goal. True if the bot got there.
    async fn walk<G: Goal + Clone>(&self, goal: G, dig: bool, limit: Duration) -> bool {
        let client = self.client();
        let arrived = || {
            client
                .position()
                .is_ok_and(|p| goal.success(BlockPos::from(p)))
        };
        let walk = self.legs.start();
        if arrived() {
            return true;
        }
        let stops = self.stops.get();
        client.start_goto_with_opts(
            goal.clone(),
            PathfinderOpts::new()
                .allow_mining(dig)
                .retry_on_no_path(false),
        );
        // The request is picked up on the next update.
        sleep(TICK * 2).await;
        let deadline = Instant::now() + limit;
        while !client.is_goto_target_reached() {
            if self.stops.get() != stops || self.legs.is_replaced(walk) {
                return false;
            }
            if Instant::now() > deadline {
                client.stop_pathfinding();
                self.sneak_again();
                return false;
            }
            sleep(TICK).await;
        }
        self.sneak_again();
        // Let it land and settle before measuring.
        sleep(TICK * 2).await;
        arrived()
    }

    async fn walk_to_entity(&self, id: i32, walk: &Walk) -> Did<bool> {
        let client = self.client();
        let range = walk.range.unwrap_or(ENTITY_REACH);
        let deadline = Instant::now() + walk.limit;
        let stops = self.stops.get();
        // It may walk off while we walk to it, so check again on arrival.
        loop {
            let entity = self.lookup(id)?;
            let pos = client.entity_ref_for(entity).position().map_err(text)?;
            let here = client.position().map_err(text)?;
            if pos.distance_to(here) <= range + 0.5 {
                return Ok(true);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            let step = left.min(Duration::from_secs(5));
            let goal = RadiusGoal::new(pos, range.max(0.5) as f32);
            let arrived = self.walk(goal, walk.dig, step).await;
            let now = client.position().map_err(text)?;
            if self.stops.get() != stops
                || self.legs.were_replaced()
                || (!arrived && now.distance_to(here) < 0.5)
            {
                return Ok(false);
            }
        }
    }

    async fn reach_block(&self, pos: BlockPos, dig: bool, limit: Duration) -> Did {
        let client = self.client();
        let eye = client.eye_position().map_err(text)?;
        if pos.center().distance_to(eye) < BLOCK_REACH {
            return Ok(());
        }
        let chunks = client.world().map_err(text)?.read().chunks.clone();
        let goal = ReachBlockPosGoal::new_with_distance(pos, BLOCK_REACH - 0.1, chunks);
        if self.walk(goal, dig, limit).await {
            Ok(())
        } else {
            Err(self.legs.why())
        }
    }

    async fn open_trades(&self, villager: &Entity) -> Did<Trading> {
        self.close().await;
        let target = Value::Entity(Box::new(villager.clone()));
        let walk = Walk {
            range: None,
            dig: false,
            limit: WALK_LIMIT,
        };
        self.go_to(&target, walk).await?;
        self.look_at(&target).await?;
        Trading::open(&self.session, self.lookup(villager.id)?).await
    }

    fn screen(&self) -> Did<Rc<ContainerHandle>> {
        self.chest
            .borrow()
            .clone()
            .ok_or_else(|| "no chest is open. Use open first".into())
    }
}

impl Body for BotBody {
    async fn next_event(&self) -> Option<GameEvent> {
        let mut events = self.events.lock().await;
        loop {
            match events.recv().await {
                Ok(event) => return Some(event),
                // Too much happened at once, so some of it is lost.
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return None,
            }
        }
    }

    fn username(&self) -> String {
        self.client().username()
    }

    fn world(&self) -> Option<String> {
        let name = self.client().component::<WorldName>().ok()?;
        Some(short(&name.to_string()).replace('_', " "))
    }

    fn position(&self) -> Option<[f64; 3]> {
        self.client().position().ok().map(|p| [p.x, p.y, p.z])
    }

    fn health(&self) -> Option<f64> {
        self.client().health().ok().map(f64::from)
    }

    fn food(&self) -> Option<f64> {
        self.client().hunger().ok().map(|h| h.food.into())
    }

    fn level(&self) -> Option<f64> {
        self.client().experience().ok().map(|e| e.level.into())
    }

    fn inventory(&self) -> Vec<(String, i32)> {
        let (items, _) = inventory(self.client()).unwrap_or_default();
        items.into_iter().map(|i| (i.name, i.count)).collect()
    }

    fn held_item(&self) -> Option<(String, i32)> {
        let (items, held) = inventory(self.client())?;
        items
            .into_iter()
            .find(|i| i.slot == usize::from(held))
            .map(|i| (i.name, i.count))
    }

    fn has_room(&self) -> bool {
        self.inventory().len() < 36
    }

    fn block_at(&self, pos: [i32; 3]) -> Option<String> {
        let world = self.client().world().ok()?;
        let state = world.read().get_block_state(block(pos))?;
        Some(short(&BlockKind::from(state).to_string()))
    }

    fn find_blocks(&self, name: &str, range: f64, limit: usize) -> Vec<[i32; 3]> {
        let client = self.client();
        let kinds = groups::blocks(name);
        let (false, Ok(here), Ok(world)) = (kinds.is_empty(), client.position(), client.world())
        else {
            return vec![];
        };
        let world = world.read();
        let from = BlockPos::from(here);
        // Results come nearest first by steps along the axes, which can be up
        // to √3 times the straight distance.
        let steps = (range * 1.8).ceil() as u32;
        let mut found: Vec<BlockPos> = world
            .find_blocks(from, BlockStates::from_iter(kinds))
            .take_while(|pos| (*pos - from).length_manhattan() <= steps)
            .filter(|pos| pos.center().distance_to(here) <= range)
            // Enough to sort properly without collecting every stone in sight.
            .take(limit.saturating_mul(4).max(256))
            .collect();
        found.sort_by(|a, b| {
            a.center()
                .distance_squared_to(here)
                .total_cmp(&b.center().distance_squared_to(here))
        });
        found.truncate(limit);
        found.into_iter().map(|p| [p.x, p.y, p.z]).collect()
    }

    fn find_entities(&self, wanted: Wanted, range: f64) -> Vec<Entity> {
        self.entities(range, |e| match wanted {
            Wanted::Any => e.kind != "item",
            Wanted::Kind(kind) => e.kind == kind,
            Wanted::Monster => names::is_monster(&e.kind),
            Wanted::Villager(None) => e.kind == "villager",
            Wanted::Villager(job) => e.profession.as_deref() == job,
            Wanted::Dropped(None) => e.item.is_some(),
            Wanted::Dropped(Some(name)) => e
                .item
                .as_ref()
                .is_some_and(|(item, _)| groups::fits(item, name)),
        })
    }

    fn find_player(&self, name: &str) -> Option<Entity> {
        self.entities(f64::INFINITY, |e| {
            e.name
                .as_ref()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
        .into_iter()
        .next()
    }

    fn refresh(&self, id: i32) -> Option<Entity> {
        self.describe(self.lookup(id).ok()?)
    }

    fn entity_health(&self, id: i32) -> Option<f64> {
        let entity = self.lookup(id).ok()?;
        self.client()
            .entity_ref_for(entity)
            .get_component::<Health>()
            .map(|h| h.0.into())
    }

    async fn say(&self, text: &str) -> Did {
        let text = text.replace(['\n', '\r'], " ");
        if text.trim().is_empty() {
            return Ok(());
        }
        if text.chars().count() > CHAT_LIMIT {
            return Err(format!("messages can be up to {CHAT_LIMIT} characters"));
        }
        self.client().chat(text);
        // Servers kick players who send messages too quickly.
        sleep(Duration::from_millis(250)).await;
        Ok(())
    }

    async fn go_to(&self, target: &Value, walk: Walk) -> Did {
        let arrived = match target {
            Value::Entity(e) => self.walk_to_entity(e.id, &walk).await?,
            Value::Block { pos, .. } if walk.range.is_none() => {
                return self.reach_block(block(*pos), walk.dig, walk.limit).await;
            }
            other => {
                let place = vec3(other.place().ok_or("that isn't a place")?);
                match walk.range {
                    Some(range) => {
                        let goal = RadiusGoal::new(place, range.max(0.5) as f32);
                        self.walk(goal, walk.dig, walk.limit).await
                    }
                    None => {
                        let goal = BlockPosGoal(BlockPos::from(place));
                        self.walk(goal, walk.dig, walk.limit).await
                    }
                }
            }
        };
        if arrived {
            Ok(())
        } else {
            Err(self.legs.why())
        }
    }

    async fn follow(&self, target: &Entity, distance: f64, time: Duration) -> Did {
        let client = self.client();
        let started = Instant::now();
        self.legs.start();
        let stops = self.stops.get();
        let mut missing_since = None;
        while started.elapsed() < time && self.stops.get() == stops {
            // Players get a new id when they die or come back into view.
            let found = match &target.name {
                Some(name) => self.find_player(name),
                None => self.refresh(target.id),
            };
            if let Some(found) = found {
                missing_since = None;
                let pos = vec3(found.pos);
                let here = client.position().map_err(text)?;
                if pos.distance_to(here) > distance + 1.0 {
                    client.start_goto_with_opts(
                        RadiusGoal::new(pos, distance as f32),
                        PathfinderOpts::new()
                            .allow_mining(false)
                            .retry_on_no_path(false),
                    );
                }
            } else {
                let since = *missing_since.get_or_insert_with(Instant::now);
                if since.elapsed() > Duration::from_secs(10) {
                    client.stop_pathfinding();
                    let target = Value::Entity(Box::new(target.clone()));
                    return Err(format!("lost sight of {target}"));
                }
            }
            sleep(Duration::from_millis(500)).await;
        }
        client.stop_pathfinding();
        self.sneak_again();
        Ok(())
    }

    async fn stop_moving(&self) {
        self.stops.set(self.stops.get().wrapping_add(1));
        self.legs.start();
        let_go(&self.session);
        sleep(TICK * 3).await;
        self.sneak_again();
    }

    fn jump(&self) {
        self.client().jump();
    }

    async fn look_at(&self, target: &Value) -> Did {
        let client = self.client();
        let pos = match target {
            Value::Entity(e) => client
                .entity_ref_for(self.lookup(e.id)?)
                .eye_position()
                .map_err(text)?,
            other => vec3(other.place().ok_or("that isn't a place")?),
        };
        client.look_at(pos);
        sleep(TICK * 2).await;
        Ok(())
    }

    async fn mine(&self, at: [i32; 3]) -> Did {
        let client = self.client();
        let pos = block(at);
        let world = client.world().map_err(text)?;
        let state = || world.read().get_block_state(pos).unwrap_or_default();
        let before = state();
        if before.is_air() {
            return Err("there is no block there".into());
        }
        self.reach_block(pos, false, WALK_LIMIT).await?;
        let there = || BlockKind::from(state()) == BlockKind::from(before);
        // Older servers can disagree about the time it took, so try those twice.
        for _ in 0..if self.session.translated { 2 } else { 1 } {
            // Gives up on blocks that can't be broken, such as bedrock.
            let _ = timeout(Duration::from_secs(60), client.mine_with_auto_tool(pos)).await;
            client.left_click_mine(false);
            // The server puts the block back if it disagrees that it broke.
            sleep(TICK * 5).await;
            if !there() {
                break;
            }
        }
        if there() {
            return Err("the block didn't break".into());
        }
        self.broke(pos, before.into());
        Ok(())
    }

    async fn use_on(&self, target: &Value) -> Did {
        let client = self.client();
        if let Value::Entity(e) = target {
            let walk = Walk {
                range: None,
                dig: false,
                limit: WALK_LIMIT,
            };
            self.go_to(target, walk).await?;
            self.look_at(target).await?;
            client.entity_interact(self.lookup(e.id)?);
        } else {
            let place = target.place().ok_or("that isn't a block or mob")?;
            let pos = BlockPos::from(vec3(place));
            self.reach_block(pos, false, WALK_LIMIT).await?;
            client.look_at(pos.center());
            sleep(TICK * 2).await;
            client.block_interact(pos);
        }
        sleep(TICK * 4).await;
        Ok(())
    }

    async fn attack(&self, target: &Entity) -> Did {
        let client = self.client();
        let value = Value::Entity(Box::new(target.clone()));
        let walk = Walk {
            range: None,
            dig: false,
            limit: Duration::from_secs(30),
        };
        self.go_to(&value, walk).await?;
        while client.has_attack_cooldown() {
            sleep(TICK).await;
        }
        let entity = self.lookup(target.id)?;
        let distance = client.entity_ref_for(entity).distance_to_client();
        if !distance.is_ok_and(|d| d <= 3.5) {
            return Err("it got out of reach".into());
        }
        self.look_at(&value).await?;
        client.attack(entity);
        sleep(TICK).await;
        Ok(())
    }

    async fn hold(&self, item: &str) -> Did {
        self.take_in_hand(&Chosen::of(item)).await
    }

    async fn use_held(&self, time: Duration) -> Did {
        self.client().start_use_item();
        sleep(time).await;
        Ok(())
    }

    async fn drop(&self, item: Option<&str>, count: i32) -> Did<i32> {
        let kinds = item.map(groups::items);
        // Throwing goes through the bot's own inventory screen.
        self.close().await;
        let screen = self.client().get_container().map_err(text)?;
        let mut left = count;
        let mut dropped = 0;
        for slot in screen.player_slots().map_err(text)? {
            let stack = slot.item().map_err(text)?;
            let wanted =
                stack.is_present() && kinds.as_ref().is_none_or(|k| k.contains(&stack.kind()));
            if !wanted || left <= 0 {
                continue;
            }
            let amount = stack.count().min(left);
            if amount == stack.count() {
                slot.throw_all();
            } else {
                for _ in 0..amount {
                    slot.throw_one();
                    // The server ignores all but one of these per tick.
                    sleep(TICK).await;
                }
            }
            left -= amount;
            dropped += amount;
            sleep(TICK).await;
        }
        Ok(dropped)
    }

    async fn open(&self, at: [i32; 3]) -> Did {
        self.close().await;
        let client = self.client();
        let pos = block(at);
        self.reach_block(pos, false, WALK_LIMIT).await?;
        client.look_at(pos.center());
        sleep(TICK * 2).await;
        let _standing = self.stand().await;
        let handle = client
            .open_container_at(pos)
            .await
            .map_err(|_| "it didn't open")?;
        // The contents arrive just after the screen opens.
        sleep(TICK * 4).await;
        *self.chest.borrow_mut() = Some(Rc::new(handle));
        Ok(())
    }

    async fn close(&self) {
        // The screen closes when its handle is dropped.
        let open = self.chest.borrow_mut().take();
        if open.is_some() {
            drop(open);
            sleep(TICK * 2).await;
        }
    }

    fn chest_items(&self) -> Did<Vec<(String, i32)>> {
        let mut items = Vec::new();
        for slot in self.screen()?.contents().map_err(text)? {
            let stack = slot.item().map_err(text)?;
            if stack.is_present() {
                items.push((short(&stack.kind().to_string()), stack.count()));
            }
        }
        Ok(items)
    }

    async fn move_items(&self, item: Option<&str>, count: i32, taking: bool) -> Did<i32> {
        let screen = self.screen()?;
        let wanted = item.map(groups::items);
        let mut kinds = Vec::new();
        let slots = if taking {
            screen.contents()
        } else {
            screen.player_slots()
        };
        for slot in slots.map_err(text)? {
            let stack = slot.item().map_err(text)?;
            if stack.is_present()
                && !kinds.contains(&stack.kind())
                && wanted.as_ref().is_none_or(|w| w.contains(&stack.kind()))
            {
                kinds.push(stack.kind());
            }
        }
        let mut moved = 0;
        for kind in kinds {
            moved += move_items(&screen, kind, count - moved, taking, self.click_pause()).await?;
        }
        Ok(moved)
    }

    async fn trades(&self, villager: &Entity) -> Did<Vec<Trade>> {
        let trading = self.open_trades(villager).await?;
        let amount = |a: trade::Amount| (short(&a.item.to_string()), a.count);
        Ok(trading
            .offers
            .iter()
            .map(|o| Trade {
                result: amount(o.result),
                price: amount(o.cost),
                price_b: o.cost_b.map(amount),
                left: if o.sold_out {
                    0
                } else {
                    (o.max_uses - o.uses).max(0)
                },
            })
            .collect())
    }

    async fn trade(
        &self,
        villager: &Entity,
        item: &str,
        buying: bool,
        count: i32,
        max_price: Option<i32>,
    ) -> Did<i32> {
        let kind = item_kind(item)?;
        let name = item.replace('_', " ");
        let mut trading = self.open_trades(villager).await?;
        let (buy, sell) = if buying {
            (Some(kind), None)
        } else {
            (None, Some(kind))
        };
        let verb = if buying { "sell" } else { "buy" };
        let index = trade::find_offer(&trading.offers, buy, sell)
            .ok_or_else(|| format!("this villager doesn't {verb} {name}"))?;
        let offer = trading.offers[index].clone();
        if offer.sold_out {
            return Err(format!("the villager's {name} trade is used up for now"));
        }
        if max_price.is_some_and(|max| offer.cost.count > max) {
            let price = format!(
                "{} {}",
                offer.cost.count,
                short(&offer.cost.item.to_string())
            );
            return Err(format!(
                "too expensive: it costs {}",
                price.replace('_', " ")
            ));
        }
        let each = match offer.cost_b {
            _ if buying => offer.result.count,
            Some(b) if offer.cost.item != kind => b.count,
            _ => offer.cost.count,
        }
        .max(1);
        // Buying rounds up to get enough; selling never gives away more than
        // was asked.
        let times = if buying {
            count.max(0) / each + i32::from(count % each > 0)
        } else {
            count.max(0) / each
        };
        if times == 0 && count > 0 {
            return Err(format!("the villager buys {each} {name} at a time"));
        }
        let times_wanted = times.unsigned_abs();
        let mut done = 0;
        if self.session.translated {
            // An old server only tells us everything again when it is opened anew.
            while trading.trade(index, 1).await? > 0 {
                done += 1;
                if done >= times_wanted {
                    break;
                }
                drop(trading);
                sleep(TICK * 5).await;
                trading = self.open_trades(villager).await?;
                if trading.offers.len() <= index {
                    break;
                }
            }
        } else {
            done = trading.trade(index, times_wanted).await?;
        }
        // The server hands back leftover payment once the screen closes.
        drop(trading);
        sleep(TICK * 5).await;
        if done == 0 && times > 0 {
            return Err("the bot can't pay for it, or has no room".into());
        }
        Ok(done as i32 * each)
    }

    fn search_blocks(&self, search: &BlockSearch) -> Did<Vec<FoundBlock>> {
        world_near::search(self.client(), search)
    }

    fn sees(&self, target: &Value) -> bool {
        self.sees_now(target).unwrap_or(false)
    }

    fn looks_at(&self, id: i32, target: Option<&Value>) -> bool {
        self.looks_at_now(id, target).unwrap_or(false)
    }
}

/// Moves items between a container and the bot, returning how many moved.
///
/// Azalea has `take` for this, but the pinned version reports a full inventory
/// after the first stack.
/// Moves everything in a slot to others, like a shift click. Servers before 1.17
/// pick other slots for that than we would guess, so there each click is made
/// by hand.
async fn quick_move(slot: &SlotRef, to: &[SlotRef], pause: Duration) -> Result<(), ContainerError> {
    if pause.is_zero() {
        slot.shift_click();
        return Ok(());
    }
    let stack = slot.item()?;
    let mut left = stack.count();
    // Piles that are already there first, then empty slots.
    let mut targets = Vec::new();
    for empty in [false, true] {
        for target in to {
            let there = target.item()?;
            let room = match (there.is_empty(), empty) {
                (true, true) => stack.max_stack(),
                (false, false) if there.is_compatible(&stack) => stack.max_stack() - there.count(),
                _ => 0,
            };
            if room > 0 && left > 0 {
                targets.push(target);
                left -= room;
            }
        }
    }
    if targets.is_empty() {
        return Ok(());
    }
    slot.left_click();
    sleep(pause).await;
    for target in targets {
        target.left_click();
        sleep(pause).await;
    }
    if left > 0 {
        slot.left_click();
        sleep(pause).await;
    }
    Ok(())
}

async fn move_items(
    screen: &ContainerHandle,
    kind: ItemKind,
    wanted: i32,
    taking: bool,
    pause: Duration,
) -> Did<i32> {
    let start = trade::count_items(screen, kind).map_err(text)?;
    let (from, to) = if taking {
        (screen.contents(), screen.player_slots())
    } else {
        (screen.player_slots(), screen.contents())
    };
    let (from, to) = (from.map_err(text)?, to.map_err(text)?);
    let mut left = wanted;
    for slot in from {
        let stack = slot.item().map_err(text)?;
        if stack.kind() != kind || left <= 0 {
            continue;
        }
        if stack.count() <= left {
            quick_move(&slot, &to, pause).await.map_err(text)?;
            sleep(TICK * 2).await;
            let after = slot.item().map_err(text)?;
            let remaining = if after.kind() == kind {
                after.count()
            } else {
                0
            };
            left -= stack.count() - remaining;
            if remaining > 0 {
                break; // No more room.
            }
        } else {
            // Pick up the stack, put items down one by one, return the rest.
            slot.left_click();
            sleep(pause).await;
            'placing: for target in &to {
                loop {
                    let there = target.item().map_err(text)?;
                    let fits = there.is_empty()
                        || (there.is_compatible(&stack) && !there.stack_limit_reached());
                    if !fits {
                        break;
                    }
                    if left == 0 {
                        break 'placing;
                    }
                    target.right_click();
                    sleep(pause).await;
                    left -= 1;
                }
            }
            slot.left_click();
        }
    }
    // Count what the server agrees with rather than what we clicked.
    sleep(TICK * 5).await;
    let end = trade::count_items(screen, kind).map_err(text)?;
    Ok((end - start).abs())
}
