//! What a script can look for around a place, and which names go together.

use std::{collections::BTreeSet, sync::LazyLock};

use azalea::block::{BlockState, BlockStateIntegerRepr};

use super::{
    ast::{Cond, Expr, Find, Prop},
    groups, names,
};

/// How far `nearby` reaches.
pub const NEARBY: f64 = 16.0;

pub const INNERMOST: usize = usize::MAX;

#[derive(Debug)]
pub enum NearExpr {
    Search(Box<Search>),
    /// The values of a list for which something holds.
    Filter(Expr, Cond),
    /// The value a `where [...]` is looking at, and its place in the list. They
    /// can be inside each other, so this says which: 0 is the outermost, and
    /// [`INNERMOST`] the one closest by.
    Input(usize),
    InputIndex(usize),
    Sorted(Expr, Order),
    /// A property of each thing in a list.
    Each(Prop, Expr),
    /// From each thing in a list to a place.
    Distances(Expr, Expr),
    Connected(Connected, Expr),
}

#[derive(Debug)]
pub enum NearCond {
    /// Holds for at least one of a list, or for every one of it.
    Some(Expr, Cond),
    Every(Expr, Cond),
    Sees(Expr),
    LooksAt(Expr, Expr),
    IsA(Expr, Vec<Kind>),
    /// Within a shape of a radius around a place.
    InShape(Expr, Shape, Expr, Expr),
}

#[derive(Debug)]
pub struct Search {
    pub kinds: Vec<Kind>,
    pub pick: Pick,
    pub shape: Shape,
    pub radius: Radius,
    /// The bot, if there is none.
    pub center: Option<Expr>,
    pub heights: Option<Heights>,
    /// Touches air.
    pub exposed: bool,
    /// Has nothing but air above it.
    pub surface: bool,
    pub only: Option<Cond>,
}

#[derive(Debug)]
pub enum Radius {
    /// As far as `nearest` looks.
    Usual,
    Nearby,
    /// As far as the bot knows.
    Any,
    Blocks(Expr),
}

/// Which y something may be at.
#[derive(Debug)]
pub enum Heights {
    At(Expr),
    Between(Expr, Expr),
    Above(Expr),
    Below(Expr),
}

#[derive(Debug)]
pub enum Kind {
    Known(Find),
    Mob,
    Animal,
    /// Entities by the game's names.
    Entities(Vec<String>),
    Blocks(BlockKinds),
}

#[derive(Clone, Debug, PartialEq)]
pub enum BlockKinds {
    /// Air too.
    Any,
    NotAir,
    /// What the bot can't walk through.
    Solid,
    Named(Vec<String>),
    /// Fully grown.
    Ripe(Vec<String>),
    /// Water or lava that isn't flowing, such as a bucket picks up.
    Source(String),
    /// Two blocks of air above something to stand on.
    Spot,
}

#[derive(Debug)]
pub enum Pick {
    All,
    /// One, unless it says how many.
    Nearest(Option<Expr>),
    Furthest(Option<Expr>),
    /// `2nd nearest`
    Nth(Expr),
    /// The one with the least or, if true, the most of something.
    Most(By, bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Sphere,
    Cube,
    /// At the same height only.
    Flat,
    /// At any height.
    Column,
}

#[derive(Debug)]
pub struct Order {
    pub by: By,
    pub from: Option<Expr>,
    pub down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    Distance,
    Health,
    Name,
    Height,
    Amount,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Connected {
    Same,
    /// Also the ore in the other kind of stone.
    Vein,
    Tree,
}

/// What the bot is asked to look for among blocks.
pub struct BlockSearch<'a> {
    pub kinds: &'a [&'a BlockKinds],
    pub from: [f64; 3],
    pub range: f64,
    pub shape: Shape,
    pub heights: (f64, f64),
    pub exposed: bool,
    pub surface: bool,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FoundBlock {
    pub pos: [i32; 3],
    pub name: &'static str,
}

impl Shape {
    /// How far away something is as this shape measures it, or `None` if it is
    /// at the wrong height.
    pub fn measure(self, from: [f64; 3], to: [f64; 3]) -> Option<f64> {
        let [x, y, z] = [0, 1, 2].map(|i| to[i] - from[i]);
        match self {
            Self::Sphere => Some((x * x + y * y + z * z).sqrt()),
            Self::Cube => {
                let steps = [0, 1, 2].map(|i| (to[i].floor() - from[i].floor()).abs());
                Some(steps.into_iter().fold(0.0, f64::max))
            }
            Self::Flat => (to[1].floor() == from[1].floor()).then_some(x.hypot(z)),
            Self::Column => Some(x.hypot(z)),
        }
    }
}

const ANIMALS: &[&str] = &[
    "allay",
    "armadillo",
    "axolotl",
    "bat",
    "bee",
    "camel",
    "cat",
    "chicken",
    "cod",
    "cow",
    "dolphin",
    "donkey",
    "fox",
    "frog",
    "glow_squid",
    "goat",
    "happy_ghast",
    "horse",
    "llama",
    "mooshroom",
    "mule",
    "nautilus",
    "ocelot",
    "panda",
    "parrot",
    "pig",
    "polar_bear",
    "pufferfish",
    "rabbit",
    "salmon",
    "sheep",
    "skeleton_horse",
    "sniffer",
    "squid",
    "strider",
    "tadpole",
    "trader_llama",
    "tropical_fish",
    "turtle",
    "wolf",
    "zombie_horse",
];

/// Mobs that are neither animals nor always hostile.
const OTHER_MOBS: &[&str] = &[
    "copper_golem",
    "ender_dragon",
    "enderman",
    "iron_golem",
    "piglin",
    "snow_golem",
    "sulfur_cube",
    "villager",
    "wandering_trader",
    "zombie_nautilus",
    "zombified_piglin",
];

pub const CROPS: &[&str] = &["wheat", "carrots", "potatoes", "beetroots", "nether_wart"];

const FLOWERS: &[&str] = &[
    "allium",
    "azure_bluet",
    "blue_orchid",
    "closed_eyeblossom",
    "cornflower",
    "dandelion",
    "lilac",
    "lily_of_the_valley",
    "open_eyeblossom",
    "orange_tulip",
    "oxeye_daisy",
    "peony",
    "pink_tulip",
    "poppy",
    "red_tulip",
    "rose_bush",
    "sunflower",
    "torchflower",
    "white_tulip",
    "wither_rose",
];

pub fn is_animal(kind: &str) -> bool {
    ANIMALS.contains(&kind)
}

pub fn is_mob(kind: &str) -> bool {
    is_animal(kind) || names::is_monster(kind) || OTHER_MOBS.contains(&kind)
}

/// The name of the block each state belongs to.
pub static STATE_NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    (0..=u32::from(BlockState::MAX_ID))
        .map(|id| BlockState::try_from(id).map_or("air", |s: BlockState| s.to_trait().id()))
        .collect()
});

static BLOCK_NAMES: LazyLock<BTreeSet<&'static str>> =
    LazyLock::new(|| STATE_NAMES.iter().copied().collect());

pub fn state_name(state: BlockState) -> &'static str {
    let id: BlockStateIntegerRepr = state.id();
    STATE_NAMES.get(usize::from(id)).copied().unwrap_or("air")
}

pub fn is_air(name: &str) -> bool {
    matches!(name, "air" | "cave_air" | "void_air")
}

/// Every block of a family: `ore` stands for all kinds of ore, and
/// `diamond_ore` for the one in deepslate too.
pub fn block_family(name: &str) -> Vec<String> {
    if let Some(group) = name.strip_prefix('#') {
        let family = block_family(group);
        if !family.is_empty() {
            return family;
        }
        let blocks = groups::blocks(name).into_iter();
        return blocks
            .map(|b| b.to_str().trim_start_matches("minecraft:").to_owned())
            .collect();
    }
    let ending = format!("_{name}");
    let extra: &[&str] = match name {
        "ore" => &["ancient_debris"],
        "log" => &["crimson_stem", "warped_stem"],
        "container" => &["chest", "trapped_chest", "barrel", "hopper"],
        "flower" => FLOWERS,
        "crop" => CROPS,
        _ => &[],
    };
    let shulkers = name == "container";
    BLOCK_NAMES
        .iter()
        .filter(|b| {
            **b == name
                || b.ends_with(&ending)
                || extra.contains(b)
                || (shulkers && b.ends_with("shulker_box"))
        })
        // "flower" shouldn't find the ones in pots.
        .filter(|b| !b.starts_with("potted_"))
        .map(|b| (*b).to_owned())
        .collect()
}

/// Whether two blocks belong to the same vein.
pub fn same_vein(a: &str, b: &str) -> bool {
    let plain = |n: &str| n.strip_prefix("deepslate_").unwrap_or(n).to_owned();
    a == b || (a.ends_with("_ore") && plain(a) == plain(b))
}

pub fn is_log(name: &str) -> bool {
    [
        "_log",
        "_wood",
        "_hyphae",
        "crimson_stem",
        "warped_stem",
        "mangrove_roots",
    ]
    .iter()
    .any(|end| name.ends_with(end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_hold_what_people_expect() {
        for (family, inside, outside) in [
            ("ore", "deepslate_diamond_ore", "coal_block"),
            ("ore", "ancient_debris", "ore"),
            ("diamond_ore", "diamond_ore", "coal_ore"),
            ("log", "warped_stem", "mushroom_stem"),
            ("bed", "red_bed", "bedrock"),
            ("container", "red_shulker_box", "ender_chest"),
            ("#log", "oak_log", "oak_planks"),
            ("#plank", "oak_planks", "oak_log"),
        ] {
            let found = block_family(family);
            assert!(found.iter().any(|n| n == inside), "{family} {inside}");
            assert!(!found.iter().any(|n| n == outside), "{family} {outside}");
        }
        assert!(block_family("dimond_ore").is_empty());
        assert!(same_vein("deepslate_coal_ore", "coal_ore"));
        assert!(!same_vein("iron_ore", "coal_ore"));
    }

    #[test]
    fn mobs_are_real_mobs() {
        for name in ANIMALS.iter().chain(OTHER_MOBS) {
            assert!(names::is_entity(name), "{name}");
        }
    }
}
