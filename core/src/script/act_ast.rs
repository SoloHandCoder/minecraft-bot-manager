//! The parts of the language about using, fighting, crafting and events.

use super::ast::{Amount, Expr};

/// Things that happen, apart from the ones in [`super::ast::Event`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActEvent {
    Respawn,
    WorldChange,
    HealthChange,
    Heal,
    HungerChange,
    LevelChange,
    ExperienceChange,
    EffectStart,
    EffectEnd,
    Pickup,
    InventoryChange,
    HeldItemChange,
    ToolBreak,
    Break,
    Place,
    BlockChange,
    ChestOpen,
    ChestClose,
    ScreenOpen,
    ScreenClose,
    Spawn,
    EntityDeath,
    EntityDamage,
    Mount,
    Dismount,
    Explosion,
    Weather,
    Whisper,
    ServerMessage,
    Title,
    ActionBar,
    BossBar,
    Arrive,
    /// A time of day, in ticks since 6:00.
    At(u32),
    /// Something came this close.
    Near(f64),
    /// Something that was this close no longer is.
    Away(f64),
}

impl ActEvent {
    /// One bit for each kind of event, to tell quickly who wants what. None for
    /// those the script checks for itself.
    pub fn bit(self) -> u64 {
        use ActEvent::*;
        let place = match self {
            Respawn => 0,
            WorldChange => 1,
            HealthChange => 2,
            Heal => 3,
            HungerChange => 4,
            LevelChange => 5,
            ExperienceChange => 6,
            EffectStart => 7,
            EffectEnd => 8,
            Pickup => 9,
            InventoryChange => 10,
            HeldItemChange => 11,
            ToolBreak => 12,
            Break => 13,
            Place => 14,
            BlockChange => 15,
            ChestOpen => 16,
            ChestClose => 17,
            ScreenOpen => 18,
            ScreenClose => 19,
            Spawn => 20,
            EntityDeath => 21,
            EntityDamage => 22,
            Mount => 23,
            Dismount => 24,
            Explosion => 25,
            Weather => 26,
            Whisper => 27,
            ServerMessage => 28,
            Title => 29,
            ActionBar => 30,
            BossBar => 31,
            Arrive => 32,
            At(_) | Near(_) | Away(_) => return 0,
        };
        1 << place
    }

    pub fn is_checked_for(self) -> bool {
        self.bit() == 0
    }
}

#[derive(Debug)]
pub enum ActEffect {
    Place {
        item: Expr,
        spot: Spot,
        target: Expr,
    },
    /// Holds an item and right-clicks with it. The item can be left out.
    UseItem {
        item: Option<Expr>,
        target: Expr,
    },
    /// Uses an item on all of these mobs.
    Tend {
        item: TendItem,
        targets: Expr,
    },
    Ride(Expr),
    LeftClick(Expr),
    Plant {
        item: Expr,
        target: Expr,
    },
    Harvest {
        target: Expr,
        replant: bool,
    },
    Fill {
        from: Expr,
        to: Expr,
        item: Expr,
    },
    Sleep(Option<Expr>),
    WakeUp,
    Dismount,
    /// Opens, closes or toggles doors, levers and the like.
    Switch {
        target: Expr,
        on: Option<bool>,
    },
    Wear(Expr),
    /// Wears armour, and holds anything else.
    Equip(Expr),
    WearBest,
    TakeOff(Option<Expr>),
    SwapHands,
    HoldOffHand(Expr),
    SelectSlot(Expr),
    MoveSlot {
        from: Expr,
        to: Expr,
    },
    DropSlot(Expr),
    TakeSlot(Expr),
    PutInSlot {
        item: Amount,
        slot: Expr,
    },
    Craft {
        what: Expr,
        at: Option<Expr>,
    },
    Smelt {
        what: Amount,
        at: Option<Expr>,
        fuel: Option<Expr>,
    },
    Rename {
        item: Expr,
        name: Expr,
        at: Option<Expr>,
    },
    Kill {
        target: Expr,
        limit: Option<Expr>,
    },
    Shoot(Expr),
    Shield(Expr),
    UseHeldFor(Expr),
}

#[derive(Debug)]
pub enum TendItem {
    Fixed(&'static str),
    Given(Expr),
    /// Whatever that kind of mob eats.
    Food,
    /// Again and again, until it is tame.
    Taming(Option<Expr>),
}

/// Where to put a block, seen from the target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    At,
    On,
    Against,
    Below,
}

#[derive(Debug)]
pub enum ActExpr {
    /// What an event brings, by the name after `event-`.
    Event(&'static str),
    Attacker,
    DamageCause,
    /// The item in a slot of the bot.
    Slot(Box<Expr>),
    ChestSlot(Box<Expr>),
    EmptySlots,
    Line(Box<Expr>, Box<Expr>),
    EnchantLevel(String, Box<Expr>),
    BestTool(Box<Expr>),
    BestWeapon,
}

/// Something about the bot, a mob, an item or a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActProp {
    Worn(Gear),
    Armour,
    OffHand,
    Durability,
    MaxDurability,
    DamageValue,
    Enchantments,
    CustomName,
    Lore,
    MaxStack,
    SlotNumber,
    HotbarSlot,
    Saturation,
    Experience,
    LevelProgress,
    Absorption,
    Air,
    ArmourPoints,
    GameMode,
    Effects,
    Vehicle,
    Passengers,
    Target,
    Owner,
    Lines,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gear {
    Hand,
    OffHand,
    Head,
    Chest,
    Legs,
    Feet,
    Saddle,
}

#[derive(Debug)]
pub enum ActCond {
    Is(Expr, State),
    Enchanted(Expr, Option<String>),
    Wearing(Expr, Expr),
    Holding {
        who: Expr,
        item: Expr,
        off_hand: bool,
    },
    HasEffect(Option<String>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Baby,
    Adult,
    OnFire,
    Tamed,
    Hostile,
    Player,
    Sneaking,
    Sprinting,
    Swimming,
    Gliding,
    Sleeping,
    Sitting,
    Invisible,
    Glowing,
    Sheared,
    Charged,
    Saddled,
    Riding,
    Damaged,
    Edible,
    Ripe,
    Open,
    Powered,
}
