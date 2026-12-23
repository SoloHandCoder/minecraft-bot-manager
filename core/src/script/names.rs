//! Finds the game's names in plain English: "oak logs" is `oak_log`.

use std::str::FromStr;

use super::groups;
use azalea::registry::builtin::{BlockKind, EntityKind, ItemKind, VillagerProfession};

/// The longest name in the game has seven words.
const MAX_WORDS: usize = 8;

const MONSTERS: &[&str] = &[
    "blaze",
    "bogged",
    "breeze",
    "cave_spider",
    "creaking",
    "creeper",
    "drowned",
    "elder_guardian",
    "endermite",
    "evoker",
    "ghast",
    "guardian",
    "hoglin",
    "husk",
    "magma_cube",
    "phantom",
    "piglin_brute",
    "pillager",
    "ravager",
    "shulker",
    "silverfish",
    "skeleton",
    "slime",
    "spider",
    "stray",
    "vex",
    "vindicator",
    "warden",
    "witch",
    "wither",
    "wither_skeleton",
    "zoglin",
    "zombie",
    "zombie_villager",
    "camel_husk",
    "frostbite",
    "giant",
    "illusioner",
    "parched",
];

pub fn is_monster(kind: &str) -> bool {
    MONSTERS.contains(&kind)
}

pub fn is_block(name: &str) -> bool {
    BlockKind::from_str(name).is_ok() || (name.starts_with('#') && !groups::blocks(name).is_empty())
}
pub fn is_item(name: &str) -> bool {
    ItemKind::from_str(name).is_ok() || (name.starts_with('#') && !groups::items(name).is_empty())
}
pub fn is_entity(name: &str) -> bool {
    EntityKind::from_str(name).is_ok()
}
pub fn is_profession(name: &str) -> bool {
    VillagerProfession::from_str(name).is_ok()
}
fn is_any(name: &str) -> bool {
    is_block(name) || is_item(name) || is_entity(name)
}

/// Matches as many of the words as possible, singular or plural. Returns the
/// game's name and how many words it used.
pub fn longest<'a>(
    words: impl Iterator<Item = &'a str>,
    known: impl Fn(&str) -> bool,
) -> Option<(String, usize)> {
    let words: Vec<String> = words.take(MAX_WORDS).map(str::to_lowercase).collect();
    (1..=words.len())
        .rev()
        .find_map(|n| singular(&words[..n].join("_"), &known).map(|name| (name, n)))
}

/// Finds a whole name, such as one held in a variable.
pub fn exact(name: &str) -> Option<String> {
    let name = name.trim().to_lowercase().replace([' ', '-'], "_");
    let name = name.strip_prefix("minecraft:").unwrap_or(&name);
    singular(name, &is_any)
}

fn singular(name: &str, known: &impl Fn(&str) -> bool) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    if name == "steak" || name == "steaks" {
        return known("cooked_beef").then(|| "cooked_beef".to_owned());
    }
    let mut tries = vec![name.to_owned()];
    for (plural, single) in [
        ("ies", "y"),
        ("ves", "f"),
        ("men", "man"),
        ("es", ""),
        ("s", ""),
    ] {
        if let Some(stem) = name.strip_suffix(plural) {
            tries.push(format!("{stem}{single}"));
        }
    }
    // "carrot" is an item, but only "carrots" is a block.
    tries.push(format!("{name}s"));
    tries
        .into_iter()
        .find(|t| known(t))
        .or_else(|| groups::find(name).filter(|t| known(t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(text: &str) -> Option<(String, usize)> {
        longest(text.split(' '), is_any)
    }

    #[test]
    fn names_are_found_in_plain_english() {
        for (text, name, words) in [
            ("oak logs from chest", "oak_log", 2),
            ("Diamond Ore", "diamond_ore", 2),
            ("bookshelves to", "bookshelf", 1),
            ("endermen", "enderman", 1),
            ("cherries", "", 0),
            ("lily of the valley", "lily_of_the_valley", 4),
            ("sweet berries", "sweet_berries", 2),
            ("torches", "torch", 1),
            ("chest", "chest", 1),
            ("glass", "glass", 1),
            ("steak", "cooked_beef", 1),
        ] {
            let expected = (words > 0).then(|| (name.to_owned(), words));
            assert_eq!(find(text), expected, "{text}");
        }
        assert_eq!(exact("Oak Logs").as_deref(), Some("oak_log"));
        assert_eq!(exact("minecraft:stone").as_deref(), Some("stone"));
    }
}
