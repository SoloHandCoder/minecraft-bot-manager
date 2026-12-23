//! One item with everything the game says about it.

use azalea::registry::{
    Registry,
    builtin::Attribute,
    data::Enchantment,
    item::{ItemComponentsExt, ItemStack, components},
};

use crate::bot::short;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    pub name: String,
    pub count: i32,
    /// Where the bot carries it, counted from 0 as in Skript.
    pub slot: Option<usize>,
    pub damage: i32,
    /// 0 if it can't wear out.
    pub max_damage: i32,
    pub enchantments: Vec<(String, i32)>,
    pub custom_name: Option<String>,
    pub lore: Vec<String>,
    pub max_stack: i32,
}

impl Stack {
    pub fn read(item: &ItemStack, slot: Option<usize>) -> Option<Self> {
        let item = item.as_present()?;
        let mut enchantments: Vec<(String, i32)> = item
            .get_component::<components::Enchantments>()
            .map(|e| &e.levels)
            .into_iter()
            .chain(
                item.get_component::<components::StoredEnchantments>()
                    .map(|e| &e.enchantments),
            )
            .flatten()
            .map(|(kind, level)| (short(&kind.clone().into_ident().to_string()), *level))
            .collect();
        enchantments.sort();
        Some(Self {
            name: short(&item.kind.to_string()),
            count: item.count,
            slot,
            damage: item
                .get_component::<components::Damage>()
                .map_or(0, |d| d.amount),
            max_damage: item
                .get_component::<components::MaxDamage>()
                .map_or(0, |d| d.amount),
            enchantments,
            custom_name: item
                .get_component::<components::CustomName>()
                .map(|n| n.name.to_string()),
            lore: item
                .get_component::<components::Lore>()
                .map(|l| l.lines.iter().map(ToString::to_string).collect())
                .unwrap_or_default(),
            max_stack: item.max_stack_size(),
        })
    }

    /// The level of an enchantment, or 0.
    pub fn enchantment(&self, name: &str) -> i32 {
        self.enchantments
            .iter()
            .find(|(n, _)| n == name)
            .map_or(0, |(_, level)| *level)
    }
}

/// How much of something an item gives when worn or held, such as armour.
pub fn bonus(item: &ItemStack, wanted: Attribute) -> f64 {
    item.get_component::<components::AttributeModifiers>()
        .map_or(0.0, |all| {
            all.modifiers
                .iter()
                .filter(|m| m.kind == wanted)
                .map(|m| m.modifier.amount)
                .sum()
        })
}

pub fn is_enchantment(name: &str) -> bool {
    Enchantment::ALL_IDENTS
        .iter()
        .any(|known| known.path() == name)
}

pub fn is_effect(name: &str) -> bool {
    use azalea::registry::builtin::MobEffect;
    (0..=MobEffect::MAX_ID)
        .filter_map(|id| MobEffect::from_id(Default::default(), id).ok())
        .any(|effect| short(&effect.to_string()) == name)
}
