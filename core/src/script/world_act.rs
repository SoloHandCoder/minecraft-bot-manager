//! What a real bot does for using, fighting and crafting.

use azalea::{
    block::{BlockState, BlockTrait},
    container::{crafting::CraftingError, handle::ContainerHandleRef, slot_ref::SlotRef},
    core::{direction::Direction, game_type::GameMode, hit_result::HitResult},
    entity::{
        ActiveEffects, Attributes, FluidOnEyes, Physics, Pose,
        inventory::Inventory,
        metadata::{
            AbstractAgeableBaby, AirSupply, BoggedSheared, CurrentlyGlowing, CustomName,
            InSittingPose, Invisible, IsPowered, Owneruuid, PiglinBaby, PlayerAbsorption,
            SheepSheared, SleepingPos, Tame, Tamed, ZoglinBaby, ZombieBaby,
        },
        mining::get_mine_progress,
    },
    physics::collision::BlockWithShape,
    protocol::packets::game::{
        s_interact::{InteractionHand, ServerboundInteract},
        s_player_action::{self, ServerboundPlayerAction},
        s_player_command::{self, ServerboundPlayerCommand},
        s_punch::ServerboundPunch,
        s_rename_item::ServerboundRenameItem,
        s_use_item::ServerboundUseItem,
        s_use_item_on::{BlockHit, ServerboundUseItemOn},
    },
    registry::{
        builtin::Attribute,
        holder::{
            default::{VANILLA_REGISTRY_CONTENTS, VANILLA_TAGS},
            recipe::{Ingredient, RecipeData},
        },
        item::{ItemComponentsExt, ItemStack, components, components::EquipmentSlot},
    },
};

use super::{
    super::{
        act_ast::{ActEvent, ActProp, Gear, Spot, State},
        groups,
        interp::{ActBody, Chosen, Deed, Happening, MoveBody},
        item::{Stack, bonus},
        move_ast::Key,
        watch::block_values,
    },
    *,
};

/// How far to look for a bed, crafting table or furnace that wasn't named.
const LOOK_AROUND: f64 = 32.0;
/// An arrow's speed at full draw, its drag and the pull on it, per tick.
const ARROW: (f64, f64, f64) = (3.0, 0.99, 0.05);
const BOW_RANGE: f64 = 30.0;

/// Fuels in the order to use them up, with how many items each smelts.
const FUELS: &[(&str, f64)] = &[
    ("coal", 8.0),
    ("charcoal", 8.0),
    ("coal_block", 80.0),
    ("dried_kelp_block", 20.0),
    ("blaze_rod", 12.0),
    ("#plank", 1.5),
    ("#log", 1.5),
    ("stick", 0.5),
    ("lava_bucket", 100.0),
];

fn say(name: &str) -> String {
    match name.strip_prefix('#') {
        Some(group) => format!("{} of any kind", group.replace('_', " ")),
        None => name.replace('_', " "),
    }
}

fn lacks(name: &str) -> String {
    format!("the bot has no {}", say(name))
}

/// A mob or player by the number the server gave it.
pub fn find(client: &Client, id: i32) -> Option<Entity> {
    let entity = client
        .entity_id_by_minecraft_id(MinecraftEntityId(id))
        .ok()
        .flatten()?;
    describe(client, entity)
}

/// The bot's 36 main slots with the hotbar first, and which one it holds.
pub fn slots(client: &Client) -> Option<(Vec<ItemStack>, usize)> {
    let inventory = client.component::<Inventory>().ok()?;
    let menu = inventory.menu();
    let mut items = menu.slots()[menu.player_slots_range()].to_vec();
    if items.len() == 36 {
        items.rotate_right(9);
    }
    Some((items, usize::from(inventory.selected_hotbar_slot)))
}

/// Where a piece of armour goes in the bot's own inventory screen.
fn gear_index(gear: Gear) -> Option<usize> {
    match gear {
        Gear::Head => Some(5),
        Gear::Chest => Some(6),
        Gear::Legs => Some(7),
        Gear::Feet => Some(8),
        Gear::OffHand => Some(45),
        Gear::Hand | Gear::Saddle => None,
    }
}

const ARMOUR: [Gear; 4] = [Gear::Head, Gear::Chest, Gear::Legs, Gear::Feet];

fn own_gear_item(client: &Client, gear: Gear) -> Option<ItemStack> {
    let Some(index) = gear_index(gear) else {
        let (items, held) = slots(client)?;
        return (gear == Gear::Hand)
            .then(|| items.get(held).cloned())
            .flatten();
    };
    let inventory = client.component::<Inventory>().ok()?;
    inventory.inventory_menu.slot(index).cloned()
}

pub fn own_gear(client: &Client, gear: Gear) -> Option<Stack> {
    let held = client.selected_hotbar_slot().ok().map(usize::from);
    let slot = held.filter(|_| gear == Gear::Hand);
    Stack::read(&own_gear_item(client, gear)?, slot)
}

fn gear_of(item: &ItemStack) -> Option<Gear> {
    let slot = item.get_component::<components::Equippable>()?.slot;
    match slot {
        EquipmentSlot::Head => Some(Gear::Head),
        EquipmentSlot::Chest => Some(Gear::Chest),
        EquipmentSlot::Legs => Some(Gear::Legs),
        EquipmentSlot::Feet => Some(Gear::Feet),
        _ => None,
    }
}

/// How well armour protects, only to compare pieces.
fn protection(item: &ItemStack) -> f64 {
    let level = Stack::read(item, None).map_or(0, |s| s.enchantment("protection"));
    bonus(item, Attribute::Armor)
        + bonus(item, Attribute::ArmorToughness) / 2.0
        + f64::from(level) / 2.0
}

/// Damage per second, only to compare weapons.
fn strength(item: &ItemStack) -> f64 {
    let level = Stack::read(item, None).map_or(0, |s| s.enchantment("sharpness"));
    let damage = bonus(item, Attribute::AttackDamage);
    if damage <= 0.0 {
        return 0.0;
    }
    let sharp = if level > 0 {
        f64::from(level) / 2.0 + 0.5
    } else {
        0.0
    };
    (1.0 + damage + sharp) * (4.0 + bonus(item, Attribute::AttackSpeed))
}

fn property(state: BlockState, name: &str) -> Option<String> {
    let block = state.to_trait();
    block.get_property(name).map(|value| value.to_string())
}

fn is_open(state: BlockState) -> Option<bool> {
    property(state, "open").map(|v| v == "true")
}

/// How old a crop is when ripe.
fn ripe_age(name: &str) -> Option<&'static str> {
    Some(match name {
        "wheat" | "carrots" | "potatoes" => "7",
        "beetroots" | "nether_wart" | "sweet_berry_bush" => "3",
        "cocoa" => "2",
        _ => return None,
    })
}

/// Whether a block can be put where this one is.
fn makes_way(state: BlockState) -> bool {
    let name = short(&BlockKind::from(state).to_string());
    state.is_air()
        || matches!(
            name.as_str(),
            "water"
                | "lava"
                | "fire"
                | "soul_fire"
                | "short_grass"
                | "tall_grass"
                | "fern"
                | "large_fern"
                | "dead_bush"
                | "short_dry_grass"
                | "tall_dry_grass"
                | "vine"
                | "seagrass"
                | "tall_seagrass"
                | "crimson_roots"
                | "warped_roots"
                | "nether_sprouts"
                | "hanging_roots"
                | "light"
        )
        || (name == "snow" && property(state, "layers").as_deref() == Some("1"))
}

fn is_fluid(state: BlockState) -> bool {
    matches!(BlockKind::from(state), BlockKind::Water | BlockKind::Lava)
}

/// The blocks that can smelt an item.
fn smelters(item: ItemKind) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    for recipe in VANILLA_REGISTRY_CONTENTS.recipe.map.values() {
        let (kind, recipe) = match recipe {
            RecipeData::Smelting(recipe) => ("furnace", recipe),
            RecipeData::Blasting(recipe) => ("blast_furnace", recipe),
            RecipeData::Smoking(recipe) => ("smoker", recipe),
            _ => continue,
        };
        if !kinds.contains(&kind) && recipe.ingredient.allowed.contains(item, &VANILLA_TAGS) {
            kinds.push(kind);
        }
    }
    // The furnace takes everything, so messages are about that.
    kinds.sort_by_key(|kind| *kind != "furnace");
    kinds
}

/// How much higher than the target to aim so that an arrow hits it.
fn arrow_drop(distance: f64) -> f64 {
    let (mut speed, drag, pull) = ARROW;
    let (mut gone, mut fall, mut drop) = (0.0, 0.0, 0.0);
    while gone < distance && speed > 0.1 {
        gone += speed;
        drop += fall;
        speed *= drag;
        fall = fall * drag + pull;
    }
    drop
}

/// Lets go of the use button at the latest when the script ends.
struct Using<'a>(&'a Client);

impl Drop for Using<'_> {
    fn drop(&mut self) {
        self.0.write_packet(ServerboundPlayerAction {
            action: s_player_action::Action::ReleaseUseItem,
            pos: BlockPos::new(0, 0, 0),
            direction: Direction::Down,
            seq: 0,
        });
    }
}

/// Stands up again at the latest when the script ends, unless it sneaked before.
struct Sneaking<'a>(&'a Client, bool);

impl<'a> Sneaking<'a> {
    async fn start(client: &'a Client) -> Self {
        let before = client.crouching();
        client.set_crouching(true);
        sleep(TICK * 2).await;
        Self(client, before)
    }
}

impl Drop for Sneaking<'_> {
    fn drop(&mut self) {
        self.0.set_crouching(self.1);
    }
}

/// Sneaks again afterwards if the script had it sneak.
pub(super) struct Standing<'a>(&'a BotBody);

impl Drop for Standing<'_> {
    fn drop(&mut self) {
        self.0.sneak_again();
    }
}

impl BotBody {
    /// Blocks don't open for someone who sneaks with something in hand.
    pub(super) async fn stand(&self) -> Standing<'_> {
        if self.client().crouching() {
            self.client().set_crouching(false);
            sleep(TICK * 2).await;
        }
        Standing(self)
    }

    /// The server doesn't send the bot what it breaks and places itself.
    pub(super) fn broke(&self, pos: BlockPos, kind: BlockKind) {
        let (about, mut values) = block_values(pos, kind);
        values.push(("player", Value::Text(self.username())));
        self.tell(Happening {
            event: ActEvent::Break,
            about,
            values,
        });
    }

    fn state(&self, pos: BlockPos) -> BlockState {
        self.client()
            .world()
            .ok()
            .and_then(|w| w.read().get_block_state(pos))
            .unwrap_or_default()
    }

    fn ecs_of(&self, who: Option<i32>) -> Option<EcsEntity> {
        match who {
            None => Some(self.client().entity),
            Some(id) => self.lookup(id).ok(),
        }
    }

    fn part<C: azalea::ecs::component::Component + Clone>(&self, who: Option<i32>) -> Option<C> {
        let entity = self.ecs_of(who)?;
        self.client()
            .entity_ref_for(entity)
            .get_component::<C>()
            .map(|c| (*c).clone())
    }

    fn id_of(&self, who: Option<i32>) -> Option<i32> {
        who.or_else(|| self.client().minecraft_id().ok().map(|id| id.0))
    }

    /// Why the game refused, in its own words if it gave any.
    fn refusal(&self, since: std::time::Instant, otherwise: &str) -> String {
        self.session
            .watch
            .notice_since(since)
            .unwrap_or_else(|| otherwise.to_owned())
    }

    fn items(&self) -> Vec<ItemStack> {
        slots(self.client())
            .map(|(items, _)| items)
            .unwrap_or_default()
    }

    fn held_slot(&self) -> usize {
        self.client().selected_hotbar_slot().map_or(0, usize::from)
    }

    /// The slot with a wanted item: the held one if it is, then the hotbar.
    fn slot_of(&self, pick: &Chosen) -> Did<usize> {
        let fits = |item: &ItemStack| {
            item.is_present() && groups::fits(&short(&item.kind().to_string()), &pick.name)
        };
        let items = self.items();
        if let Some(slot) = pick.slot
            && items.get(slot).is_some_and(fits)
        {
            return Ok(slot);
        }
        let held = self.held_slot();
        if items.get(held).is_some_and(fits) {
            return Ok(held);
        }
        items.iter().position(fits).ok_or_else(|| lacks(&pick.name))
    }

    fn count_of(&self, name: &str) -> i32 {
        self.items()
            .iter()
            .filter(|i| i.is_present() && groups::fits(&short(&i.kind().to_string()), name))
            .map(ItemStack::count)
            .sum()
    }

    /// One of the bot's 36 slots in whichever screen is open.
    /// Moves everything in a slot of the open screen to the bot's own slots.
    async fn to_own(&self, slot: &SlotRef) -> Did {
        let own = self.client().get_container().map_err(text)?;
        let own = own.player_slots().map_err(text)?;
        quick_move(slot, &own, self.click_pause())
            .await
            .map_err(text)
    }

    fn own_slot(&self, slot: usize) -> Did<SlotRef> {
        let screen = self.client().get_container().map_err(text)?;
        let slots = screen.player_slots().map_err(text)?;
        slots
            .get((slot + 27) % 36)
            .cloned()
            .ok_or_else(|| "the bot's inventory isn't there".into())
    }

    pub(super) async fn take_in_hand(&self, pick: &Chosen) -> Did {
        let slot = self.slot_of(pick)?;
        let client = self.client();
        if slot < 9 {
            if slot != self.held_slot() {
                client.set_selected_hotbar_slot(slot as u8);
                sleep(TICK * 2).await;
            }
            return Ok(());
        }
        let hand = self.held_slot();
        self.own_slot(slot)?.hotbar_swap(hand as u8);
        sleep(TICK * 2).await;
        Ok(())
    }

    /// Something harmless to click with.
    fn empty_hand(&self) {
        let items = self.items();
        if items.get(self.held_slot()).is_some_and(ItemStack::is_empty) {
            return;
        }
        if let Some(slot) = items.iter().take(9).position(ItemStack::is_empty) {
            self.client().set_selected_hotbar_slot(slot as u8);
        }
    }

    /// The bot's own inventory screen.
    async fn own_screen(&self) -> Did<ContainerHandleRef> {
        self.close().await;
        self.client().get_container().map_err(text)
    }

    async fn come_close(&self, target: &Entity) -> Did<EcsEntity> {
        let value = Value::Entity(Box::new(target.clone()));
        let walk = Walk {
            range: None,
            dig: false,
            limit: Duration::from_secs(60),
        };
        self.go_to(&value, walk).await?;
        self.look_at(&value).await?;
        self.lookup(target.id)
    }

    async fn face_block(&self, pos: BlockPos) -> Did {
        self.reach_block(pos, false, WALK_LIMIT).await?;
        self.client().look_at(pos.center());
        sleep(TICK * 2).await;
        Ok(())
    }

    fn click_mob(&self, target: &Entity) {
        // Azalea's own way sends this twice, which feeds two items.
        self.client().write_packet(ServerboundInteract {
            entity_id: MinecraftEntityId(target.id),
            hand: InteractionHand::MainHand,
            location: Vec3::new(0.0, 0.5, 0.0).into(),
            using_secondary_action: false,
        });
        self.client().write_packet(ServerboundPunch);
    }

    /// Uses what is in the hand without clicking a block or mob.
    fn use_in_air(&self, hand: InteractionHand) {
        let look = self.client().direction().unwrap_or_default();
        self.client().write_packet(ServerboundUseItem {
            hand,
            seq: 0,
            y_rot: look.y_rot(),
            x_rot: look.x_rot(),
        });
    }

    async fn use_item(&self, item: Option<&Chosen>, target: &Value) -> Did {
        if let Value::Entity(e) = target {
            self.come_close(e).await?;
            if let Some(item) = item {
                self.take_in_hand(item).await?;
            }
            self.look_at(target).await?;
            self.click_mob(e);
        } else {
            let place = target.place().ok_or("that isn't a block or mob")?;
            let pos = BlockPos::from(vec3(place));
            if let Some(item) = item {
                self.take_in_hand(item).await?;
            }
            self.face_block(pos).await?;
            self.client().block_interact(pos);
            // These find their own target from where the bot looks.
            let held = own_gear(self.client(), Gear::Hand).map(|s| s.name);
            if held.is_some_and(|n| {
                n.ends_with("bucket")
                    || n.ends_with("boat")
                    || n.ends_with("raft")
                    || n == "lily_pad"
            }) {
                sleep(TICK).await;
                self.use_in_air(InteractionHand::MainHand);
            }
        }
        sleep(TICK * 4).await;
        Ok(())
    }

    /// Whether the bot stands in this block.
    fn stands_in(&self, pos: BlockPos) -> bool {
        self.client().position().is_ok_and(|p| {
            let near = |a: f64, b: i32| a + 0.3 > f64::from(b) && a - 0.3 < f64::from(b) + 1.0;
            near(p.x, pos.x)
                && near(p.z, pos.z)
                && p.y + 1.8 > f64::from(pos.y)
                && p.y < f64::from(pos.y) + 1.0
        })
    }

    async fn step_aside(&self, pos: BlockPos) {
        if !self.stands_in(pos) {
            return;
        }
        let Ok(here) = self.client().position() else {
            return;
        };
        let feet = BlockPos::from(here);
        for side in Direction::HORIZONTAL {
            let next = feet + side.normal();
            let free = |p: BlockPos| self.state(p).is_collision_shape_empty();
            if free(next) && free(next.up(1)) && !free(next.down(1)) {
                self.walk(BlockPosGoal(next), false, Duration::from_secs(3))
                    .await;
                if !self.stands_in(pos) {
                    return;
                }
            }
        }
    }

    async fn place(&self, item: &Chosen, spot: Spot, at: [i32; 3]) -> Did {
        let client = self.client();
        self.slot_of(item)?;
        let given = block(at);
        // Ways to do it: the block to click, the side of it, and where the
        // new one then is.
        let around = |target: BlockPos| {
            let order = [
                Direction::Down,
                Direction::North,
                Direction::South,
                Direction::West,
                Direction::East,
                Direction::Up,
            ];
            order
                .into_iter()
                .map(|to| (target + to.normal(), to.opposite(), target))
                .collect::<Vec<_>>()
        };
        let on_air = makes_way(self.state(given));
        let ways = match spot {
            Spot::At => around(given),
            Spot::On if on_air => around(given),
            Spot::On => vec![(given, Direction::Up, given.up(1))],
            Spot::Below => {
                let mut ways = around(given.down(1));
                ways.rotate_right(1);
                ways
            }
            Spot::Against => {
                if on_air {
                    return Err("there is no block there to place it against".into());
                }
                let eye = client.eye_position().map_err(text)?;
                let mut sides: Vec<_> = Direction::HORIZONTAL
                    .into_iter()
                    .chain([Direction::Up, Direction::Down])
                    .map(|side| (given, side, given + side.normal()))
                    .collect();
                sides[..4].sort_by(|a, b| {
                    let far = |p: BlockPos| p.center().distance_squared_to(eye);
                    far(a.2).total_cmp(&far(b.2))
                });
                sides
            }
        };
        let mut reason = "there is nothing next to it to place it against".to_owned();
        let mut tried = 0;
        for (click, side, target) in ways {
            let there = self.state(target);
            if !makes_way(there) {
                reason = format!(
                    "{} is in the way",
                    short(&BlockKind::from(there).to_string()).replace('_', " ")
                );
                continue;
            }
            let clicked = self.state(click);
            if clicked.is_air() || is_fluid(clicked) {
                continue;
            }
            tried += 1;
            if tried > 3 {
                break;
            }
            self.reach_block(target, false, WALK_LIMIT).await?;
            self.step_aside(target).await;
            // Again after each try, since the last one may have used some up.
            self.take_in_hand(item).await?;
            let half = side.normal_vec3();
            let location = click.center() + Vec3::new(half.x * 0.5, half.y * 0.5, half.z * 0.5);
            // Sneaking keeps chests and the like from opening instead.
            let sneaking = Sneaking::start(client).await;
            client.look_at(location);
            sleep(TICK * 2).await;
            let since = std::time::Instant::now();
            client.write_packet(ServerboundUseItemOn {
                hand: InteractionHand::MainHand,
                block_hit: BlockHit {
                    block_pos: click,
                    direction: side,
                    location,
                    inside: false,
                    world_border: false,
                },
                seq: 0,
            });
            client.write_packet(ServerboundPunch);
            let placed = self
                .until(TICK * 12, || {
                    BlockKind::from(self.state(target)) != BlockKind::from(there)
                })
                .await;
            drop(sneaking);
            if placed {
                let (about, values) = block_values(target, self.state(target).into());
                self.tell(Happening {
                    event: ActEvent::Place,
                    about,
                    values,
                });
                return Ok(());
            }
            reason = self.refusal(since, "it can't be placed there");
        }
        Err(reason)
    }

    async fn switch(&self, at: [i32; 3], on: Option<bool>) -> Did {
        let pos = block(at);
        let read = || {
            let state = self.state(pos);
            is_open(state).or_else(|| property(state, "powered").map(|v| v == "true"))
        };
        let name = short(&BlockKind::from(self.state(pos)).to_string());
        let Some(before) = read() else {
            return Err(format!("{} has nothing to switch", say(&name)));
        };
        if on == Some(before) {
            return Ok(());
        }
        if matches!(name.as_str(), "iron_door" | "iron_trapdoor") {
            return Err("iron doors only open with redstone".into());
        }
        self.face_block(pos).await?;
        let _standing = self.stand().await;
        let since = std::time::Instant::now();
        self.client().block_interact(pos);
        if self.until(TICK * 12, || read() != Some(before)).await {
            Ok(())
        } else {
            Err(self.refusal(since, "nothing happened"))
        }
    }

    async fn wear(&self, pick: &Chosen) -> Did {
        let items = self.items();
        // The best of a group.
        let slot = if pick.slot.is_none() && pick.name.starts_with('#') {
            items
                .iter()
                .enumerate()
                .filter(|(_, i)| {
                    i.is_present() && groups::fits(&short(&i.kind().to_string()), &pick.name)
                })
                .max_by(|a, b| protection(a.1).total_cmp(&protection(b.1)))
                .map(|(slot, _)| slot)
                .ok_or_else(|| lacks(&pick.name))
        } else {
            self.slot_of(pick)
        };
        let slot = match slot {
            Ok(slot) => slot,
            Err(reason) => {
                let worn = ARMOUR
                    .into_iter()
                    .filter_map(|gear| own_gear(self.client(), gear))
                    .any(|s| groups::fits(&s.name, &pick.name));
                return if worn { Ok(()) } else { Err(reason) };
            }
        };
        let item = &items[slot];
        let name = short(&item.kind().to_string());
        let gear = gear_of(item).ok_or_else(|| format!("{} can't be worn", say(&name)))?;
        self.wear_slot(slot, gear).await
    }

    async fn wear_slot(&self, slot: usize, gear: Gear) -> Did {
        let index = gear_index(gear).ok_or("that can't be worn")?;
        let screen = self.own_screen().await?;
        let from = self.own_slot(slot)?;
        let to = screen.slot_ref_for(index);
        let name = from.item().map_err(text)?.kind();
        swap(&from, &to, self.click_pause()).await;
        // The server says so if it disagrees.
        sleep(TICK * 5).await;
        let worn = own_gear_item(self.client(), gear);
        if worn.is_some_and(|item| item.kind() == name) {
            Ok(())
        } else {
            Err("it couldn't be put on".into())
        }
    }

    async fn wear_best(&self) -> Did {
        for gear in ARMOUR {
            let worn = own_gear_item(self.client(), gear).map_or(0.0, |i| protection(&i));
            let best = self
                .items()
                .iter()
                .enumerate()
                .filter(|(_, i)| i.is_present() && gear_of(i) == Some(gear))
                .map(|(slot, i)| (slot, protection(i)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((slot, best)) = best
                && best > worn
            {
                self.wear_slot(slot, gear).await?;
            }
        }
        Ok(())
    }

    async fn take_off(&self, name: Option<&str>) -> Did {
        let screen = self.own_screen().await?;
        let mut taken = 0;
        for gear in ARMOUR {
            let Some(item) = own_gear(self.client(), gear) else {
                continue;
            };
            if name.is_some_and(|n| !groups::fits(&item.name, n)) {
                continue;
            }
            let worn = screen.slot_ref_for(gear_index(gear).unwrap_or(5));
            self.to_own(&worn).await?;
            sleep(TICK * 5).await;
            if own_gear(self.client(), gear).is_some() {
                return Err(format!("{} can't be taken off", say(&item.name)));
            }
            taken += 1;
        }
        match name {
            Some(name) if taken == 0 => Err(format!("the bot isn't wearing {}", say(name))),
            _ => Ok(()),
        }
    }

    async fn sleep_in(&self, bed: Option<[i32; 3]>) -> Did {
        let bed = match bed {
            Some(bed) => bed,
            None => *self
                .find_blocks("#bed", LOOK_AROUND, 1)
                .first()
                .ok_or("there is no bed nearby")?,
        };
        let foot = block(bed);
        let state = self.state(foot);
        let way = property(state, "facing")
            .filter(|_| property(state, "part").as_deref() == Some("foot"));
        let pos = match way.as_deref() {
            Some(way) => match way {
                "north" => foot.north(1),
                "south" => foot.south(1),
                "east" => foot.east(1),
                _ => foot.west(1),
            },
            _ => foot,
        };
        // The game wants the bot within three blocks of the pillow.
        self.walk(RadiusGoal::new(pos.center(), 2.0), false, WALK_LIMIT)
            .await;
        self.face_block(pos).await?;
        let _standing = self.stand().await;
        let since = std::time::Instant::now();
        self.client().block_interact(pos);
        if self
            .until(Duration::from_secs(2), || self.is(None, State::Sleeping))
            .await
        {
            Ok(())
        } else {
            Err(self.refusal(since, "the bot couldn't fall asleep"))
        }
    }

    fn vehicle_of(&self, id: i32) -> Option<i32> {
        self.session.surroundings.lock().vehicle_of(id)
    }

    fn riding(&self) -> Option<i32> {
        self.vehicle_of(self.id_of(None)?)
    }

    async fn ride(&self, target: &Entity) -> Did {
        if self.riding() == Some(target.id) {
            return Ok(());
        }
        if self.riding().is_some() {
            self.dismount().await?;
        }
        self.come_close(target).await?;
        // Sneaking is how to get off.
        self.hold_key(Key::Sneak, false);
        self.empty_hand();
        sleep(TICK * 2).await;
        // The game doesn't let anyone back on for three seconds.
        for _ in 0..5 {
            self.click_mob(target);
            if self
                .until(Duration::from_millis(800), || {
                    self.riding() == Some(target.id)
                })
                .await
            {
                return Ok(());
            }
            self.come_close(target).await?;
        }
        Err(format!("the bot can't ride this {}", say(&target.kind)))
    }

    async fn tame(&self, item: Option<&Chosen>, target: &Entity) -> Did {
        let id = Some(target.id);
        let tame = || self.is(id, State::Tamed);
        if tame() {
            return Ok(());
        }
        let usual = match target.kind.as_str() {
            "wolf" => Some("bone"),
            "cat" => Some("#cat_food"),
            "parrot" => Some("#parrot_food"),
            "horse" | "donkey" | "mule" | "llama" | "trader_llama" => None,
            other if item.is_none() => {
                return Err(format!("a {} can't be tamed", say(other)));
            }
            _ => None,
        };
        let item = item.cloned().or_else(|| usual.map(Chosen::of));
        let deadline = Instant::now() + Duration::from_secs(90);
        while !tame() {
            if Instant::now() > deadline {
                return Err("it still isn't tame".into());
            }
            self.lookup(target.id)?;
            match &item {
                Some(item) => {
                    let now = Value::Entity(Box::new(target.clone()));
                    self.use_item(Some(item), &now).await?;
                    sleep(TICK * 4).await;
                }
                // These throw the bot off until they like it.
                None => {
                    self.ride(target).await?;
                    self.until(Duration::from_secs(20), || {
                        tame() || self.riding().is_none()
                    })
                    .await;
                }
            }
        }
        if item.is_none() && self.riding() == id {
            self.dismount().await?;
        }
        Ok(())
    }

    async fn left_click(&self, at: [i32; 3]) -> Did {
        let pos = block(at);
        self.face_block(pos).await?;
        let direction = match self.client().hit_result() {
            Ok(HitResult::Block(hit)) if hit.block_pos == pos => hit.direction,
            _ => Direction::Up,
        };
        for action in [
            s_player_action::Action::StartDestroyBlock,
            s_player_action::Action::AbortDestroyBlock,
        ] {
            self.client().write_packet(ServerboundPlayerAction {
                action,
                pos,
                direction,
                seq: 0,
            });
        }
        self.client().write_packet(ServerboundPunch);
        sleep(TICK * 2).await;
        Ok(())
    }

    fn swap_hands(&self) {
        self.client().write_packet(ServerboundPlayerAction {
            action: s_player_action::Action::SwapItemWithOffhand,
            pos: BlockPos::new(0, 0, 0),
            direction: Direction::Down,
            seq: 0,
        });
    }

    async fn hold_off_hand(&self, pick: &Chosen) -> Did {
        let there = own_gear(self.client(), Gear::OffHand);
        if pick.slot.is_none() && there.is_some_and(|s| groups::fits(&s.name, &pick.name)) {
            return Ok(());
        }
        let slot = self.slot_of(pick)?;
        let screen = self.own_screen().await?;
        swap(
            &self.own_slot(slot)?,
            &screen.slot_ref_for(45_usize),
            self.click_pause(),
        )
        .await;
        sleep(TICK * 4).await;
        Ok(())
    }

    fn chest_slot(&self, slot: usize) -> Did<SlotRef> {
        let slots = self.screen()?.contents().map_err(text)?;
        let last = slots.len().saturating_sub(1);
        slots
            .get(slot)
            .cloned()
            .ok_or_else(|| format!("the slots here go from 0 to {last}"))
    }

    async fn put_in_slot(&self, item: Option<&str>, count: i32, slot: usize) -> Did {
        let to = self.chest_slot(slot)?;
        let mut left = count;
        let mut moved = 0;
        for (own, stack) in self.items().iter().enumerate() {
            let name = short(&stack.kind().to_string());
            if stack.is_empty() || item.is_some_and(|i| !groups::fits(&name, i)) {
                continue;
            }
            if left <= 0 {
                break;
            }
            let there = to.item().map_err(text)?;
            if there.is_present() && !there.is_compatible(stack) {
                if moved > 0 {
                    break;
                }
                return Err(format!(
                    "there is {} in that slot",
                    say(&short(&there.kind().to_string()))
                ));
            }
            let before = there.count();
            let from = self.own_slot(own)?;
            let pause = self.click_pause();
            from.left_click();
            sleep(pause).await;
            if stack.count() <= left {
                to.left_click();
                sleep(pause).await;
            } else {
                for _ in 0..left {
                    to.right_click();
                    sleep(pause).await;
                }
            }
            from.left_click();
            sleep(TICK * 2).await;
            let now = to.item().map_err(text)?.count() - before;
            moved += now;
            left -= now;
            if now == 0 || item.is_none() {
                break;
            }
        }
        if moved == 0 {
            return Err(match item {
                Some(item) => lacks(item),
                None => "nothing was moved".into(),
            });
        }
        Ok(())
    }

    /// The nearest of these blocks, or the one given if it is one.
    fn machine(&self, given: Option<[i32; 3]>, kinds: &[&str]) -> Did<BlockPos> {
        if let Some(at) = given {
            let name = self.block_at(at).unwrap_or_default();
            return if kinds.contains(&name.as_str()) {
                Ok(block(at))
            } else {
                Err(format!("{} isn't a {}", say(&name), say(kinds[0])))
            };
        }
        kinds
            .iter()
            .filter_map(|kind| self.find_blocks(kind, LOOK_AROUND, 1).first().copied())
            .map(block)
            .min_by(|a, b| {
                let here = self.client().position().unwrap_or_default();
                let far = |p: &BlockPos| p.center().distance_squared_to(here);
                far(a).total_cmp(&far(b))
            })
            .ok_or_else(|| format!("there is no {} nearby", say(kinds[0])))
    }

    async fn craft(&self, name: &str, count: i32, table: Option<[i32; 3]>) -> Did {
        let recipes = &VANILLA_REGISTRY_CONTENTS.recipe;
        // For a group, whichever of its items there is enough for.
        let mut kinds = Vec::new();
        for kind in groups::items(name) {
            let (yields, big) = match recipes.get(kind.into()) {
                Some(RecipeData::CraftingShaped {
                    pattern, result, ..
                }) => {
                    let wide = pattern.pattern.iter().any(|row| row.chars().count() > 2);
                    (result.count, wide || pattern.pattern.len() > 2)
                }
                Some(RecipeData::CraftingShapeless {
                    ingredients,
                    result,
                    ..
                }) => (result.count, ingredients.len() > 4),
                _ => continue,
            };
            kinds.push((kind, yields.max(1), big));
        }
        if kinds.is_empty() {
            return Err(format!("{} can't be crafted", say(name)));
        }
        let needs_table = kinds.iter().all(|(_, _, big)| *big);
        self.close().await;
        let table = if table.is_some() || needs_table {
            let pos = self.machine(table, &["crafting_table"])?;
            self.face_block(pos).await?;
            let _standing = self.stand().await;
            Some(
                self.client()
                    .open_crafting_table_at(pos)
                    .await
                    .map_err(|_| "the crafting table didn't open")?,
            )
        } else {
            None
        };
        sleep(TICK * 2).await;
        let before = self.count_of(name);
        let made = || self.count_of(name) - before;
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut result = Ok(());
        'all: while made() < count && Instant::now() < deadline {
            for (kind, yields, _) in &kinds {
                let was = made();
                let done = match &table {
                    _ if self.session.translated => {
                        let screen = self.client().get_container();
                        match screen {
                            Ok(screen) => self.craft_slowly(&screen, *kind).await,
                            Err(_) => Err(CraftingError::NotACraftingMenu),
                        }
                    }
                    Some(table) => table.craft(*kind).await,
                    None => self.client().craft_2x2(*kind).await,
                };
                match done {
                    Ok(_) => {
                        // Wait for the server to agree before going on.
                        self.until(TICK * 10, || made() >= was + yields).await;
                        sleep(TICK * 2).await;
                        if made() <= was {
                            result = Err("there is no room for more".into());
                            break 'all;
                        }
                        continue 'all;
                    }
                    Err(CraftingError::MissingIngredients | CraftingError::UnusedIngredients) => {}
                    Err(e) => {
                        result = Err(text(e).to_lowercase());
                        break 'all;
                    }
                }
            }
            result = Err(format!(
                "the bot doesn't have what it takes to craft {}{}",
                if made() > 0 { "more " } else { "" },
                say(name)
            ));
            break;
        }
        drop(table);
        sleep(TICK * 4).await;
        result
    }

    /// Makes one of something with a pause after each click, for servers that
    /// ignore clicks in quick succession.
    async fn craft_slowly(
        &self,
        screen: &ContainerHandleRef,
        kind: ItemKind,
    ) -> std::result::Result<ItemStack, CraftingError> {
        let pause = self.click_pause();
        // The result is slot 0 and the grid comes after it, on both screens.
        let width = match screen.menu()?.kind() {
            Some(_) => 3,
            None => 2,
        };
        let allowed = |ingredient: &Ingredient, stack: &ItemStack| {
            stack.is_present() && ingredient.allowed.contains(stack.kind(), &VANILLA_TAGS)
        };
        let mut wanted = Vec::new();
        match VANILLA_REGISTRY_CONTENTS.recipe.get(kind.into()) {
            Some(RecipeData::CraftingShaped { pattern, .. }) => {
                for (y, row) in pattern.pattern.iter().enumerate() {
                    for (x, key) in row.chars().enumerate() {
                        if let Some(ingredient) = pattern.key.get(&key) {
                            if x >= width || y >= width {
                                return Err(CraftingError::UnusedIngredients);
                            }
                            wanted.push((1 + y * width + x, ingredient));
                        }
                    }
                }
            }
            Some(RecipeData::CraftingShapeless { ingredients, .. }) => {
                if ingredients.len() > width * width {
                    return Err(CraftingError::UnusedIngredients);
                }
                wanted.extend(ingredients.iter().enumerate().map(|(i, one)| (1 + i, one)));
            }
            _ => return Err(CraftingError::UnknownRecipeKind),
        }
        for slot in 1..=width * width {
            let slot = screen.slot_ref_for(slot);
            if slot.item()?.is_present() {
                quick_move(&slot, &screen.player_slots()?, pause).await?;
            }
        }
        // Make sure there is enough before moving anything.
        let own = screen.player_slots()?;
        let mut left = Vec::new();
        for slot in &own {
            left.push(slot.item()?.count());
        }
        let mut moves = Vec::new();
        for (to, ingredient) in wanted {
            let mut from = None;
            for (i, slot) in own.iter().enumerate() {
                if left[i] > 0 && allowed(ingredient, &slot.item()?) {
                    from = Some(i);
                    break;
                }
            }
            let from = from.ok_or(CraftingError::MissingIngredients)?;
            left[from] -= 1;
            moves.push((from, to));
        }
        for (from, to) in moves {
            own[from].left_click();
            sleep(pause).await;
            screen.slot_ref_for(to).right_click();
            sleep(pause).await;
            own[from].left_click();
            sleep(pause).await;
        }
        let result = screen.slot_ref_for(0_usize);
        self.until(TICK * 40, || result.item().is_ok_and(|i| i.is_present()))
            .await;
        let made = result.item()?;
        if made.is_empty() {
            return Err(CraftingError::NoResult);
        }
        quick_move(&result, &screen.player_slots()?, pause).await?;
        Ok(made)
    }

    /// Moves some of an item into a slot of the open screen.
    async fn load(&self, name: &str, count: i32, to: &SlotRef) -> Did<i32> {
        let slot = self.slot_of(&Chosen::of(name))?;
        let from = self.own_slot(slot)?;
        let there = from.item().map_err(text)?.count();
        let before = self.count_of(name);
        let pause = self.click_pause();
        from.left_click();
        sleep(pause).await;
        if there <= count {
            to.left_click();
            sleep(pause).await;
        } else {
            for _ in 0..count {
                to.right_click();
                sleep(pause).await;
            }
        }
        from.left_click();
        sleep(TICK * 4).await;
        // Fuel can be gone from its slot already.
        Ok(before - self.count_of(name))
    }

    async fn smelt(
        &self,
        name: &str,
        count: Option<i32>,
        at: Option<[i32; 3]>,
        fuel: Option<&str>,
    ) -> Did {
        let have = self.count_of(name);
        if have == 0 {
            return Err(lacks(name));
        }
        let count = count.unwrap_or(have).min(have);
        let kinds = smelters(self.items()[self.slot_of(&Chosen::of(name))?].kind());
        if kinds.is_empty() {
            return Err(format!("{} can't be smelted", say(name)));
        }
        let pos = self.machine(at, &kinds)?;
        self.close().await;
        self.face_block(pos).await?;
        let _standing = self.stand().await;
        let screen = self
            .client()
            .open_container_at(pos)
            .await
            .map_err(|_| "the furnace didn't open")?;
        sleep(TICK * 4).await;
        let slot = |i: usize| screen.slot_ref_for(i);
        let (input, burning, output) = (slot(0), slot(1), slot(2));
        let amount = |s: &SlotRef| s.item().map(|i| i.count()).map_err(text);
        // Whatever someone left inside would get in the way.
        if amount(&output)? > 0 {
            self.to_own(&output).await?;
            sleep(TICK * 4).await;
        }
        if amount(&input)? > 0 {
            return Err("something else is already in the furnace".into());
        }
        let mut to_load = count;
        let mut finished = 0;
        // How many the fuel so far is enough for.
        let mut covered = 0.0;
        let mut progress = Instant::now();
        let result = loop {
            if to_load > 0 && amount(&input)? == 0 {
                match self.load(name, to_load, &input).await {
                    Ok(0) => break Err(format!("{} can't be smelted here", say(name))),
                    Ok(n) => to_load -= n,
                    Err(e) => break Err(e),
                }
            }
            let waiting = amount(&input)?;
            let done = f64::from(count - to_load - waiting);
            if amount(&burning)? == 0 && waiting > 0 && done >= covered {
                let choice = match fuel {
                    Some(fuel) => FUELS
                        .iter()
                        .find(|(f, _)| groups::fits(fuel, f))
                        .map(|(_, each)| (fuel, *each))
                        .or(Some((fuel, 1.0)))
                        .filter(|(f, _)| self.count_of(f) > 0),
                    None => FUELS
                        .iter()
                        .copied()
                        .find(|(f, _)| self.count_of(f) > 0 && !groups::fits(name, f)),
                };
                if let Some((fuel, each)) = choice {
                    let needed = ((f64::from(count) - done) / each).ceil() as i32;
                    let loaded = self.load(fuel, needed.clamp(1, 64), &burning).await?;
                    if loaded == 0 {
                        break Err(format!("{} doesn't burn", say(fuel)));
                    }
                    covered = done + each * f64::from(loaded);
                } else if property(self.state(pos), "lit").as_deref() != Some("true") {
                    break Err("the bot has no fuel left".into());
                }
            }
            let ready = amount(&output)?;
            let waiting = amount(&input)?;
            if ready > 0 && (waiting == 0 || ready >= 16) {
                self.to_own(&output).await?;
                sleep(TICK * 4).await;
                let left = amount(&output)?;
                if left == ready {
                    break Err("the bot has no room for more".into());
                }
                finished += ready - left;
                progress = Instant::now();
            }
            if finished >= count {
                break Ok(());
            }
            if progress.elapsed() > Duration::from_secs(25) + Duration::from_secs(11) * 16 {
                break Err("the furnace stopped working".into());
            }
            sleep(TICK * 5).await;
        };
        if result.is_err() {
            for slot in [&input, &output] {
                if amount(slot)? > 0 {
                    self.to_own(slot).await?;
                    sleep(TICK * 2).await;
                }
            }
        }
        drop(screen);
        sleep(TICK * 2).await;
        result
    }

    async fn rename(&self, item: &Chosen, name: &str, at: Option<[i32; 3]>) -> Did {
        if name.chars().count() > 50 {
            return Err("names can be up to 50 characters".into());
        }
        let slot = self.slot_of(item)?;
        if self.level().is_none_or(|level| level < 1.0) {
            return Err("renaming costs a level, and the bot has none".into());
        }
        let pos = self.machine(at, &["anvil", "chipped_anvil", "damaged_anvil"])?;
        self.close().await;
        self.face_block(pos).await?;
        let _standing = self.stand().await;
        let screen = self
            .client()
            .open_container_at(pos)
            .await
            .map_err(|_| "the anvil didn't open")?;
        sleep(TICK * 4).await;
        quick_move(
            &self.own_slot(slot)?,
            &[screen.slot_ref_for(0_usize)],
            self.click_pause(),
        )
        .await
        .map_err(text)?;
        sleep(TICK * 4).await;
        self.client().write_packet(ServerboundRenameItem {
            name: name.to_owned(),
        });
        let output = screen.slot_ref_for(2_usize);
        let ready = self
            .until(TICK * 20, || output.item().is_ok_and(|i| i.is_present()))
            .await;
        if ready {
            self.to_own(&output).await?;
            sleep(TICK * 5).await;
        }
        drop(screen);
        sleep(TICK * 4).await;
        if ready {
            Ok(())
        } else {
            Err("the anvil can't do that".into())
        }
    }

    async fn shoot(&self, target: &Entity) -> Did {
        let client = self.client();
        if self.count_of("#arrows") == 0 {
            return Err("the bot has no arrows".into());
        }
        self.take_in_hand(&Chosen::of("bow")).await?;
        let value = Value::Entity(Box::new(target.clone()));
        let walk = Walk {
            range: Some(BOW_RANGE - 5.0),
            dig: false,
            limit: Duration::from_secs(30),
        };
        let place = || -> Did<Vec3> { Ok(vec3(self.refresh(target.id).ok_or("it is gone")?.pos)) };
        let here = || client.eye_position().map_err(text);
        if place()?.distance_to(here()?) > BOW_RANGE {
            self.go_to(&value, walk).await?;
        }
        let aim = || -> Did {
            let entity = self.lookup(target.id)?;
            let eye = client.entity_ref_for(entity).eye_position().map_err(text)?;
            let feet = place()?;
            let middle = Vec3::new(eye.x, (eye.y + feet.y) / 2.0, eye.z);
            let far = middle.distance_to(here()?);
            client.look_at(middle + Vec3::new(0.0, arrow_drop(far), 0.0));
            Ok(())
        };
        aim()?;
        sleep(TICK * 2).await;
        let using = Using(client);
        self.use_in_air(InteractionHand::MainHand);
        for _ in 0..23 {
            aim()?;
            sleep(TICK).await;
        }
        drop(using);
        sleep(TICK * 2).await;
        Ok(())
    }

    async fn shield(&self, time: Duration) -> Did {
        self.hold_off_hand(&Chosen::of("shield")).await?;
        let _using = Using(self.client());
        self.use_in_air(InteractionHand::OffHand);
        sleep(time).await;
        Ok(())
    }
}

/// Swaps what is in two slots.
async fn swap(a: &SlotRef, b: &SlotRef, pause: Duration) {
    a.left_click();
    sleep(pause).await;
    b.left_click();
    sleep(pause).await;
    a.left_click();
}

impl ActBody for BotBody {
    fn listen(&self, events: u64) {
        self.session.watch.want(self.id, events);
    }

    fn tell(&self, happening: Happening) {
        if !self.session.watch.wants(happening.event) {
            return;
        }
        let _ = self
            .session
            .events
            .send(GameEvent::Act(std::sync::Arc::new(happening)));
    }

    async fn perform(&self, deed: Deed) -> Did {
        match deed {
            Deed::Place { item, spot, pos } => self.place(&item, spot, pos).await,
            Deed::UseItem { item, target } => self.use_item(item.as_ref(), &target).await,
            Deed::Tame { item, target } => self.tame(item.as_ref(), &target).await,
            Deed::Ride(target) => self.ride(&target).await,
            Deed::LeftClick(pos) => self.left_click(pos).await,
            Deed::Sleep(bed) => self.sleep_in(bed).await,
            Deed::WakeUp => {
                let id = self.client().minecraft_id().map_err(text)?;
                self.client().write_packet(ServerboundPlayerCommand {
                    id,
                    action: s_player_command::Action::StopSleeping,
                    data: 0,
                });
                self.until(Duration::from_secs(1), || !self.is(None, State::Sleeping))
                    .await;
                Ok(())
            }
            Deed::Switch { pos, on } => self.switch(pos, on).await,
            Deed::Wear(item) => self.wear(&item).await,
            Deed::WearBest => self.wear_best().await,
            Deed::TakeOff(item) => self.take_off(item.as_deref()).await,
            Deed::SwapHands => {
                self.swap_hands();
                sleep(TICK * 4).await;
                Ok(())
            }
            Deed::Hold(item) => self.take_in_hand(&item).await,
            Deed::HoldOffHand(item) => self.hold_off_hand(&item).await,
            Deed::SelectSlot(slot) => {
                self.client().set_selected_hotbar_slot(slot.min(8) as u8);
                sleep(TICK * 2).await;
                Ok(())
            }
            Deed::MoveSlot(from, to) => {
                if from != to {
                    swap(
                        &self.own_slot(from)?,
                        &self.own_slot(to)?,
                        self.click_pause(),
                    )
                    .await;
                    sleep(TICK * 4).await;
                }
                Ok(())
            }
            Deed::DropSlot(slot) => {
                self.close().await;
                let slot = self.own_slot(slot)?;
                if slot.is_empty().map_err(text)? {
                    return Err("that slot is empty".into());
                }
                slot.throw_all();
                sleep(TICK * 2).await;
                Ok(())
            }
            Deed::TakeSlot(slot) => {
                let slot = self.chest_slot(slot)?;
                let before = slot.count().map_err(text)?;
                if before == 0 {
                    return Err("that slot is empty".into());
                }
                self.to_own(&slot).await?;
                sleep(TICK * 4).await;
                if slot.count().map_err(text)? == before {
                    return Err("the bot has no room for it".into());
                }
                Ok(())
            }
            Deed::PutInSlot { item, count, slot } => {
                self.put_in_slot(item.as_deref(), count, slot).await
            }
            Deed::Craft { item, count, table } => self.craft(&item, count, table).await,
            Deed::Smelt {
                item,
                count,
                at,
                fuel,
            } => self.smelt(&item, count, at, fuel.as_deref()).await,
            Deed::Rename { item, name, at } => self.rename(&item, &name, at).await,
            Deed::Shoot(target) => self.shoot(&target).await,
            Deed::Shield(time) => self.shield(time).await,
            Deed::UseHeldFor(time) => {
                let _using = Using(self.client());
                self.use_in_air(InteractionHand::MainHand);
                sleep(time).await;
                Ok(())
            }
        }
    }

    fn stacks(&self) -> Vec<Stack> {
        self.items()
            .iter()
            .enumerate()
            .filter_map(|(slot, item)| Stack::read(item, Some(slot)))
            .collect()
    }

    fn worn(&self, who: Option<i32>, gear: Gear) -> Option<Stack> {
        let Some(id) = who else {
            return own_gear(self.client(), gear);
        };
        let slot = match gear {
            Gear::Hand => EquipmentSlot::Mainhand,
            Gear::OffHand => EquipmentSlot::Offhand,
            Gear::Head => EquipmentSlot::Head,
            Gear::Chest => EquipmentSlot::Chest,
            Gear::Legs => EquipmentSlot::Legs,
            Gear::Feet => EquipmentSlot::Feet,
            Gear::Saddle => EquipmentSlot::Saddle,
        };
        self.session.watch.equipment(id, slot)
    }

    fn chest_slots(&self) -> Did<Vec<Option<Stack>>> {
        self.screen()?
            .contents()
            .map_err(text)?
            .iter()
            .map(|slot| Ok(Stack::read(&slot.item().map_err(text)?, None)))
            .collect()
    }

    fn best_tool(&self, name: &str) -> Option<Stack> {
        let kind = *groups::blocks(name).first()?;
        let block: Box<dyn BlockTrait> = kind.into();
        let items = self.items();
        let speeds = self
            .client()
            .query_self::<(&Physics, &FluidOnEyes, &Attributes, &ActiveEffects), _>(
                |(physics, eyes, attributes, effects)| {
                    let speed = |item: &ItemStack| {
                        get_mine_progress(&*block, item, eyes, physics, attributes, effects)
                    };
                    let hand = speed(&ItemStack::Empty);
                    items
                        .iter()
                        .map(speed)
                        .enumerate()
                        .filter(|(_, s)| *s > hand)
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                },
            )
            .ok()??;
        Stack::read(&items[speeds.0], Some(speeds.0))
    }

    fn best_weapon(&self) -> Option<Stack> {
        let items = self.items();
        let (slot, _) = items
            .iter()
            .map(strength)
            .enumerate()
            .filter(|(_, s)| *s > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        Stack::read(&items[slot], Some(slot))
    }

    fn is(&self, who: Option<i32>, state: State) -> bool {
        let pose = |wanted| self.part::<Pose>(who).is_some_and(|p| p == wanted);
        match state {
            State::Baby | State::Adult => {
                let baby = [
                    self.part::<AbstractAgeableBaby>(who).map(|b| b.0),
                    self.part::<ZombieBaby>(who).map(|b| b.0),
                    self.part::<PiglinBaby>(who).map(|b| b.0),
                    self.part::<ZoglinBaby>(who).map(|b| b.0),
                ]
                .into_iter()
                .flatten()
                .any(|b| b);
                if state == State::Baby {
                    baby
                } else {
                    !baby && self.part::<Health>(who).is_some()
                }
            }
            State::Tamed => {
                self.part::<Tame>(who).is_some_and(|t| t.0)
                    || self.part::<Tamed>(who).is_some_and(|t| t.0)
            }
            State::Sleeping => {
                self.part::<SleepingPos>(who).is_some_and(|s| s.0.is_some()) || pose(Pose::Sleeping)
            }
            State::Sitting => self.part::<InSittingPose>(who).is_some_and(|s| s.0),
            State::Invisible => self.part::<Invisible>(who).is_some_and(|s| s.0),
            State::Glowing => self.part::<CurrentlyGlowing>(who).is_some_and(|s| s.0),
            State::Sheared => {
                self.part::<SheepSheared>(who).is_some_and(|s| s.0)
                    || self.part::<BoggedSheared>(who).is_some_and(|s| s.0)
            }
            State::Charged => self.part::<IsPowered>(who).is_some_and(|s| s.0),
            State::Saddled => self.worn(who, Gear::Saddle).is_some(),
            _ => false,
        }
    }

    fn block_is(&self, pos: [i32; 3], state: State) -> Option<bool> {
        let block = self.state(block(pos));
        let is = |name| property(block, name).map(|v| v == "true");
        match state {
            State::Ripe => {
                let ripe = ripe_age(&short(&BlockKind::from(block).to_string()))?;
                Some(property(block, "age")? == ripe)
            }
            State::Powered => is("powered").or_else(|| is("lit")),
            _ => None,
        }
    }

    fn stat(&self, prop: ActProp) -> Value {
        let client = self.client();
        let number = |n: Option<f64>| {
            n.map_or(Value::None, |n| {
                Value::Number((n * 1000.0).round() / 1000.0)
            })
        };
        match prop {
            ActProp::HotbarSlot => number(Some(self.held_slot() as f64)),
            ActProp::Saturation => number(client.hunger().ok().map(|h| h.saturation.into())),
            ActProp::Experience => number(client.experience().ok().map(|e| e.total.into())),
            ActProp::LevelProgress => number(client.experience().ok().map(|e| e.progress.into())),
            ActProp::Absorption => number(self.part::<PlayerAbsorption>(None).map(|a| a.0.into())),
            ActProp::Air => match self.part::<AirSupply>(None) {
                Some(air) => Value::Span(f64::from(air.0.max(0)) / 20.0),
                None => Value::None,
            },
            ActProp::ArmourPoints => number(Some(
                ARMOUR
                    .into_iter()
                    .filter_map(|gear| own_gear_item(client, gear))
                    .map(|item| bonus(&item, Attribute::Armor))
                    .sum(),
            )),
            ActProp::GameMode => client.component::<GameMode>().map_or(Value::None, |mode| {
                Value::Text(format!("{:?}", *mode).to_lowercase())
            }),
            ActProp::Target => match client.hit_result() {
                Ok(HitResult::Entity(hit)) => {
                    describe(client, hit.entity).map_or(Value::None, |e| Value::Entity(Box::new(e)))
                }
                Ok(HitResult::Block(hit)) if !hit.miss => {
                    let pos = hit.block_pos;
                    Value::Block {
                        pos: [pos.x, pos.y, pos.z],
                        name: short(&BlockKind::from(self.state(pos)).to_string()),
                    }
                }
                _ => Value::None,
            },
            _ => Value::None,
        }
    }

    fn trait_of(&self, who: Option<i32>, prop: ActProp) -> Value {
        let one =
            |id: i32| find(self.client(), id).map_or(Value::None, |e| Value::Entity(Box::new(e)));
        let Some(id) = self.id_of(who) else {
            return Value::None;
        };
        match prop {
            ActProp::Vehicle => self.vehicle_of(id).map_or(Value::None, one),
            ActProp::Passengers => Value::List(
                self.session
                    .surroundings
                    .lock()
                    .riders_of(id)
                    .into_iter()
                    .map(one)
                    .filter(Value::is_set)
                    .collect(),
            ),
            ActProp::CustomName => self
                .part::<CustomName>(who)
                .and_then(|n| n.0)
                .map_or(Value::None, |n| Value::Text(n.to_string())),
            ActProp::Owner => {
                let owner = self.part::<Owneruuid>(who).and_then(|o| o.0);
                let name = owner.and_then(|uuid| {
                    let list = self.client().tab_list().ok()?;
                    Some(list.get(&uuid)?.profile.name.clone())
                });
                name.map_or(Value::None, Value::Text)
            }
            _ => Value::None,
        }
    }

    fn effects(&self) -> Vec<(String, i32, f64)> {
        let mut effects: Vec<_> = self
            .client()
            .component::<ActiveEffects>()
            .map(|all| {
                all.0
                    .iter()
                    .map(|(kind, data)| {
                        let left = f64::from(data.duration) / 20.0;
                        (short(&kind.to_string()), data.amplifier + 1, left)
                    })
                    .collect()
            })
            .unwrap_or_default();
        effects.sort_by(|a: &(String, i32, f64), b| a.0.cmp(&b.0));
        effects
    }

    fn sign(&self, pos: [i32; 3]) -> Option<Vec<String>> {
        self.session.watch.sign(block(pos))
    }

    fn attacker(&self) -> Value {
        self.session
            .watch
            .attacker()
            .map_or(Value::None, |e| Value::Entity(Box::new(e)))
    }

    fn damage_cause(&self) -> Value {
        self.session
            .watch
            .damage_cause()
            .map_or(Value::None, Value::Text)
    }

    fn time_of_day(&self) -> Option<u32> {
        let ticks = self.session.surroundings.lock().time()?;
        Some((ticks % 24_000) as u32)
    }
}

impl Drop for BotBody {
    fn drop(&mut self) {
        self.session.watch.want(self.id, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_goes_in_the_right_furnace() {
        assert_eq!(smelters(ItemKind::RawIron), ["furnace", "blast_furnace"]);
        assert_eq!(smelters(ItemKind::Beef), ["furnace", "smoker"]);
        assert_eq!(smelters(ItemKind::OakLog), ["furnace"]);
        assert!(smelters(ItemKind::Dirt).is_empty());
    }

    #[test]
    fn arrows_drop_more_the_farther_they_fly() {
        assert!(arrow_drop(3.0) < 0.1);
        let (near, far) = (arrow_drop(15.0), arrow_drop(30.0));
        assert!((0.3..1.0).contains(&near), "{near}");
        assert!((2.0..4.0).contains(&far), "{far}");
    }
}
