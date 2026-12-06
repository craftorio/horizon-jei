//! The order of the item list. Horizon gives mods no creative tabs, so JEI sorts the registry itself: Minecraft
//! first, then each mod by its id; inside a mod, blocks, plain items, tools, weapons, armour, then food. Inside a
//! kind the registry order stays (a mod registers its oak things together, so they stay together).
//!
//! The kind comes from what the client knows of an item: the block it places, its default components (`food`,
//! `equippable`, `tool`, `weapon`, `blocks_attacks`, `max_damage`) and vanilla's item tags.

use mod_api::*;
use std::collections::HashSet;

/// The kinds of items, in the list's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Block,
    Item,
    Tool,
    Weapon,
    Armour,
    Food,
}

/// What the client knows of one item, for its kind.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Facts {
    /// It places the block of its own id (a seed places a crop of another id: not a block).
    pub block: bool,
    pub food: bool,
    /// Worn on the head, chest, legs, feet or a mob's body.
    pub armour: bool,
    /// A sword, bow, crossbow, trident, mace or shield.
    pub weapon: bool,
    /// A mining tool, a fishing rod, shears, or another item that wears out.
    pub tool: bool,
}

/// An item's kind. When an item is two kinds, the first of block, food, armour, weapon, tool wins (a cake is a
/// block, a sword is a weapon though it also cuts cobwebs).
pub(crate) fn kind_of(f: Facts) -> Kind {
    if f.block {
        Kind::Block
    } else if f.food {
        Kind::Food
    } else if f.armour {
        Kind::Armour
    } else if f.weapon {
        Kind::Weapon
    } else if f.tool {
        Kind::Tool
    } else {
        Kind::Item
    }
}

/// The list's order: Minecraft, then mods by id; then kind; then the registry order (the input's order).
pub(crate) fn sort<K: Copy>(items: &mut [(K, String, Kind)]) {
    items.sort_by(|a, b| rank(&a.1, a.2).cmp(&rank(&b.1, b.2)));
}

fn rank(id: &str, kind: Kind) -> (bool, &str, Kind) {
    let ns = id.split_once(':').map_or("minecraft", |(ns, _)| ns);
    (ns != "minecraft", ns, kind)
}

/// Vanilla's item tags that say weapon or tool.
const WEAPON_TAGS: [&str; 6] = [
    "minecraft:swords",
    "minecraft:enchantable/sword",
    "minecraft:enchantable/bow",
    "minecraft:enchantable/crossbow",
    "minecraft:enchantable/trident",
    "minecraft:enchantable/mace",
];
const TOOL_TAGS: [&str; 6] = [
    "minecraft:pickaxes",
    "minecraft:axes",
    "minecraft:shovels",
    "minecraft:hoes",
    "minecraft:enchantable/mining",
    "minecraft:enchantable/fishing",
];
const ARMOUR_SLOTS: [&str; 5] = ["head", "chest", "legs", "feet", "body"];

/// The members of the item tags `names`, as the client has them now.
fn members(host: &dyn ClientHost, names: &[&str]) -> HashSet<ItemKey> {
    let tags = host.tags();
    names
        .iter()
        .filter_map(|n| Identifier::parse(n).ok())
        .filter_map(|id| tags.key(&id))
        .filter_map(|t| tags.items(t))
        .flatten()
        .collect()
}

/// Sorts `items` (registry order) into the list's order.
pub(crate) fn list_order(host: &dyn ClientHost, items: Vec<ItemKey>) -> Vec<ItemKey> {
    let weapons = members(host, &WEAPON_TAGS);
    let tools = members(host, &TOOL_TAGS);
    let has = |k: ItemKey, c: &str| host.item_default_component(k, c).is_some();
    let mut keyed: Vec<(ItemKey, String, Kind)> = items
        .into_iter()
        .map(|k| {
            let id = k.id(host);
            let slot = match host.item_default_component(k, "minecraft:equippable") {
                Some(Tag::Compound(c)) => c.iter().find_map(|(name, v)| match v {
                    Tag::String(s) if name.to_string_lossy() == "slot" => Some(s.to_string_lossy()),
                    _ => None,
                }),
                _ => None,
            };
            let facts = Facts {
                block: host.item_block(k).is_some_and(|b| host.block_key(&id) == Some(b)),
                food: has(k, "minecraft:food"),
                armour: slot.is_some_and(|s| ARMOUR_SLOTS.contains(&s.as_str())),
                weapon: weapons.contains(&k)
                    || has(k, "minecraft:weapon") && !tools.contains(&k)
                    || has(k, "minecraft:blocks_attacks"),
                tool: tools.contains(&k) || has(k, "minecraft:tool") || host.max_damage(k).unwrap_or(0) > 0,
            };
            (k, id, kind_of(facts))
        })
        .collect();
    sort(&mut keyed);
    keyed.into_iter().map(|(k, _, _)| k).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(n: u32, id: &str, kind: Kind) -> (u32, String, Kind) {
        (n, id.to_owned(), kind)
    }

    /// Minecraft first, then mods by id; blocks, items, tools, weapons, armour, food; registry order inside.
    #[test]
    fn the_list_goes_by_mod_then_kind_then_registry() {
        let mut items = vec![
            e(0, "zeta:oak_chair", Kind::Block),
            e(1, "minecraft:bread", Kind::Food),
            e(2, "gourmets_cuisine:chicken_soup", Kind::Food),
            e(3, "minecraft:oak_log", Kind::Block),
            e(4, "minecraft:iron_sword", Kind::Weapon),
            e(5, "minecraft:stick", Kind::Item),
            e(6, "gourmets_kitchen:iron_knife", Kind::Tool),
            e(7, "minecraft:iron_helmet", Kind::Armour),
            e(8, "minecraft:oak_planks", Kind::Block),
            e(9, "gourmets_cuisine:cooking_oil", Kind::Item),
            e(10, "minecraft:iron_pickaxe", Kind::Tool),
            e(11, "gourmets_cuisine:pie_block", Kind::Block),
        ];
        sort(&mut items);
        let order: Vec<u32> = items.iter().map(|i| i.0).collect();
        assert_eq!(order, vec![3, 8, 5, 10, 4, 7, 1, 11, 9, 2, 6, 0]);
    }

    #[test]
    fn a_block_wins_then_food_armour_weapon_tool() {
        let all = Facts {
            block: true,
            food: true,
            armour: true,
            weapon: true,
            tool: true,
        };
        assert_eq!(kind_of(all), Kind::Block);
        assert_eq!(kind_of(Facts { block: false, ..all }), Kind::Food);
        let sword = Facts {
            weapon: true,
            tool: true,
            ..Facts::default()
        };
        assert_eq!(kind_of(sword), Kind::Weapon);
        assert_eq!(kind_of(Facts::default()), Kind::Item);
        assert!(Kind::Block < Kind::Item && Kind::Item < Kind::Tool && Kind::Armour < Kind::Food);
    }
}
