//! Groups of similar things, such as "any log" or "sword".
//!
//! Inside the language a group is a name that starts with `#`, so it can be
//! used wherever the name of one block or item can.

use std::str::FromStr;

use azalea::registry::{
    Registry,
    builtin::{BlockKind, ItemKind},
    holder::{
        default::VANILLA_TAGS,
        tags::{elements::TagElements, key::TagKey},
    },
    item::{ItemComponentsExt, components},
};

/// Groups that work without "any" in front, and the game's tags for them.
const PLAIN: &[(&str, &[&str])] = &[
    ("log", &["logs"]),
    ("plank", &["planks"]),
    ("wool", &["wool"]),
    ("leaf", &["leaves"]),
    ("sapling", &["saplings"]),
    ("flower", &["flowers"]),
    ("crop", &["crops"]),
    ("sword", &["swords"]),
    ("pickaxe", &["pickaxes"]),
    ("axe", &["axes"]),
    ("shovel", &["shovels"]),
    ("hoe", &["hoes"]),
    ("spear", &["spears"]),
    ("helmet", &["head_armor"]),
    ("chestplate", &["chest_armor"]),
    ("leggings", &["leg_armor"]),
    ("boots", &["foot_armor"]),
    (
        "armour",
        &["head_armor", "chest_armor", "leg_armor", "foot_armor"],
    ),
    (
        "ore",
        &[
            "ores",
            "coal_ores",
            "copper_ores",
            "diamond_ores",
            "emerald_ores",
            "gold_ores",
            "iron_ores",
            "lapis_ores",
            "redstone_ores",
        ],
    ),
    ("door", &["doors"]),
    ("trapdoor", &["trapdoors"]),
    ("fence_gate", &["fence_gates"]),
    ("fence", &["fences"]),
    ("button", &["buttons"]),
    ("sign", &["all_signs", "signs", "hanging_signs"]),
    ("bed", &["beds"]),
    ("boat", &["boats", "chest_boats"]),
    ("slab", &["slabs"]),
    ("stairs", &["stairs"]),
    ("dye", &["dyes"]),
    ("shulker_box", &["shulker_boxes"]),
    ("food", &[]),
];

/// Other words for the same group.
const ALSO: &[(&str, &str)] = &[
    ("leaves", "leaf"),
    ("armor", "armour"),
    ("gate", "fence_gate"),
    ("gates", "fence_gate"),
    ("tree", "log"),
    ("trees", "log"),
];

/// The group a name stands for, such as `#log` for "logs" or "any log".
pub fn find(name: &str) -> Option<String> {
    let any = name.strip_prefix("any_");
    let name = any.unwrap_or(name);
    let name = ALSO
        .iter()
        .find(|(word, _)| *word == name)
        .map_or(name, |(_, group)| group);
    let singular = name.strip_suffix('s').unwrap_or(name);
    if let Some((group, _)) = PLAIN.iter().find(|(g, _)| *g == name || *g == singular) {
        return Some(format!("#{group}"));
    }
    any?;
    [name.to_owned(), format!("{name}s"), format!("{name}es")]
        .into_iter()
        .find(|tag| !tag_items(tag).is_empty() || !tag_blocks(tag).is_empty())
        .map(|tag| format!("#{tag}"))
}

fn tagged<R: Registry>(tag: &str) -> Vec<R> {
    TagKey::<R>::new_checked(tag)
        .and_then(|key| VANILLA_TAGS.get(&key))
        .map(|all: &TagElements<R>| all.into_iter().collect())
        .unwrap_or_default()
}

fn tag_items(tag: &str) -> Vec<ItemKind> {
    tagged(tag)
}

fn tag_blocks(tag: &str) -> Vec<BlockKind> {
    tagged(tag)
}

fn members<R: Registry>(name: &str) -> Option<Vec<R>> {
    let group = name.strip_prefix('#')?;
    let tags = PLAIN
        .iter()
        .find(|(g, _)| *g == group)
        .map_or(std::slice::from_ref(&group), |(_, tags)| tags);
    Some(tags.iter().flat_map(|tag| tagged(tag)).collect())
}

pub fn is_food(item: ItemKind) -> bool {
    item.get_component::<components::Food>().is_some()
}

/// The items a name stands for: one, or all of a group.
pub fn items(name: &str) -> Vec<ItemKind> {
    if name == "#food" {
        return (0..=ItemKind::MAX_ID)
            .filter_map(|id| ItemKind::from_id(Default::default(), id).ok())
            .filter(|item| is_food(*item))
            .collect();
    }
    members(name).unwrap_or_else(|| ItemKind::from_str(name).into_iter().collect())
}

/// The blocks a name stands for: one, or all of a group.
pub fn blocks(name: &str) -> Vec<BlockKind> {
    members(name).unwrap_or_else(|| BlockKind::from_str(name).into_iter().collect())
}

/// Whether something is what a name stands for.
pub fn fits(name: &str, wanted: &str) -> bool {
    if name == wanted {
        return true;
    }
    if !wanted.starts_with('#') {
        return false;
    }
    if wanted == "#food" {
        return ItemKind::from_str(name).is_ok_and(is_food);
    }
    ItemKind::from_str(name).is_ok_and(|i| items(wanted).contains(&i))
        || BlockKind::from_str(name).is_ok_and(|b| blocks(wanted).contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_have_plain_names() {
        for (name, group, member) in [
            ("log", "#log", "birch_log"),
            ("logs", "#log", "oak_log"),
            ("any_log", "#log", "spruce_log"),
            ("sword", "#sword", "diamond_sword"),
            ("leaves", "#leaf", "oak_leaves"),
            ("helmets", "#helmet", "iron_helmet"),
            ("armor", "#armour", "golden_boots"),
            ("ore", "#ore", "deepslate_diamond_ore"),
            ("any_food", "#food", "bread"),
            ("doors", "#door", "iron_door"),
            ("any_coal", "#coals", "charcoal"),
            ("any_fish", "#fishes", "cod"),
            ("beds", "#bed", "red_bed"),
        ] {
            assert_eq!(find(name).as_deref(), Some(group), "{name}");
            assert!(fits(member, group), "{member} in {group}");
            assert!(!fits("dirt", group), "{group}");
        }
        assert_eq!(find("nonsense"), None);
        assert_eq!(find("any_nonsense"), None);
        assert_eq!(find("coal"), None);
        for (group, _) in PLAIN {
            let name = format!("#{group}");
            assert!(
                !items(&name).is_empty() || !blocks(&name).is_empty(),
                "{name}"
            );
        }
    }
}
