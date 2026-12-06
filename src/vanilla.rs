//! Vanilla's recipe categories, laid out as JEI lays them out (`CraftingRecipeCategory`, `AbstractCookingCategory`,
//! `StoneCuttingRecipeCategory`, `SmithingRecipeCategory`), from the recipes in force as the fork's API gives them
//! (`Host::recipes_of_type`). Shaped recipes are read from their file so each ingredient keeps its cell.

use crate::view::{Card, Category, Role};
use mod_api::serde_json::Value;
use mod_api::*;
use std::collections::HashMap;

mod recipe_card;

pub(crate) use recipe_card::*;

pub(crate) const CRAFTING: &str = "minecraft:crafting";

/// The built-in categories: (id, title key, icon, recipe types). Sunrise lists recipes by recipe type, as
/// vanilla's `RecipeManager` does: every `crafting_*` serializer is `minecraft:crafting`, every `smithing_*`
/// `minecraft:smithing`; a card tells them apart by its file's `type` ([`serializer`]).
pub(crate) const CATEGORIES: &[(&str, &str, &str, &[&str])] = &[
    (
        CRAFTING,
        "jei.category.crafting",
        "minecraft:crafting_table",
        &["minecraft:crafting"],
    ),
    (
        "minecraft:smelting",
        "jei.category.smelting",
        "minecraft:furnace",
        &["minecraft:smelting"],
    ),
    (
        "minecraft:blasting",
        "jei.category.blasting",
        "minecraft:blast_furnace",
        &["minecraft:blasting"],
    ),
    (
        "minecraft:smoking",
        "jei.category.smoking",
        "minecraft:smoker",
        &["minecraft:smoking"],
    ),
    (
        "minecraft:campfire_cooking",
        "jei.category.campfire",
        "minecraft:campfire",
        &["minecraft:campfire_cooking"],
    ),
    (
        "minecraft:stonecutting",
        "jei.category.stonecutter",
        "minecraft:stonecutter",
        &["minecraft:stonecutting"],
    ),
    (
        "minecraft:smithing",
        "jei.category.smithing",
        "minecraft:smithing_table",
        &["minecraft:smithing"],
    ),
    ("minecraft:fuel", "jei.category.fuel", "minecraft:furnace", &[]),
    (
        "minecraft:brewing",
        "jei.category.brewing",
        "minecraft:brewing_stand",
        &[],
    ),
    (
        "minecraft:compostable",
        "jei.category.compostable",
        "minecraft:composter",
        &[],
    ),
    ("minecraft:anvil", "jei.category.anvil", "minecraft:anvil", &[]),
];

/// More stations for a vanilla category: a campfire's soul twin, the crafter.
fn extra_catalysts(category: &str) -> &'static [&'static str] {
    match category {
        CRAFTING => &["minecraft:crafter"],
        "minecraft:campfire_cooking" => &["minecraft:soul_campfire"],
        "minecraft:anvil" => &["minecraft:chipped_anvil", "minecraft:damaged_anvil"],
        _ => &[],
    }
}

pub(crate) struct Ctx<'a> {
    pub host: &'a dyn ClientHost,
    pub ids: &'a HashMap<String, ItemKey>,
    pub fuels: &'a [ItemKey],
    /// The registered potions' ids, in registry order (the `minecraft:potion` registry).
    pub potions: &'a [String],
}

impl Ctx<'_> {
    pub(crate) fn key(&self, id: &str) -> Option<ItemKey> {
        let id = if id.contains(':') {
            id.to_owned()
        } else {
            format!("minecraft:{id}")
        };
        self.ids.get(&id).copied()
    }
    /// An ingredient's items, as its display lists them.
    pub(crate) fn ingredient(&self, ing: &Ingredient) -> Vec<(ItemKey, u32)> {
        match ing.item_keys(self.host) {
            Ok(keys) => keys.iter().map(|k| (*k, 1)).collect(),
            Err(_) => ing.order.iter().filter_map(|id| self.key(id)).map(|k| (k, 1)).collect(),
        }
    }
    /// An ingredient from its file's JSON (an id, `#tag`, `{item}`, `{tag}` or a list of them).
    pub(crate) fn ingredient_json(&self, v: &Value) -> Vec<(ItemKey, u32)> {
        if v.is_null() {
            return Vec::new();
        }
        // NeoForge's sized ingredient: {"ingredient": .., "count": n}, and a plain count beside the item.
        let count = v.get("count").and_then(Value::as_u64).unwrap_or(1).max(1) as u32;
        let inner = v.get("ingredient").unwrap_or(v);
        match self.host.recipe_ingredient(&inner.to_string()) {
            Ok(Some(ing)) => self.ingredient(&ing).into_iter().map(|(k, _)| (k, count)).collect(),
            _ => Vec::new(),
        }
    }
    /// A result from its file's JSON (`{id, count}` or a bare id).
    pub(crate) fn result_json(&self, v: &Value) -> Vec<(ItemKey, u32)> {
        if let Some(id) = v.as_str() {
            return self.key(id).map(|k| vec![(k, 1)]).unwrap_or_default();
        }
        let id = v.get("id").or_else(|| v.get("item")).and_then(Value::as_str);
        let count = v.get("count").and_then(Value::as_u64).unwrap_or(1).max(1) as u32;
        id.and_then(|id| self.key(id))
            .map(|k| vec![(k, count)])
            .unwrap_or_default()
    }
    fn stack(&self, s: &ItemStack) -> Vec<(ItemKey, u32)> {
        vec![(s.item(), s.count())]
    }
}

pub(crate) fn categories(cx: &Ctx<'_>) -> Vec<Category> {
    CATEGORIES
        .iter()
        .map(|(id, title, icon, _)| {
            let mut catalysts: Vec<ItemKey> = cx.key(icon).into_iter().collect();
            catalysts.extend(extra_catalysts(id).iter().filter_map(|c| cx.key(c)));
            Category {
                id: (*id).to_owned(),
                title: (*title).to_owned(),
                icon: cx.key(icon),
                catalysts,
            }
        })
        .collect()
}

/// Every vanilla card. `displays` gives a crafting recipe's recipe-book display id, when the server sent it.
pub(crate) fn cards(cx: &Ctx<'_>) -> Vec<Card> {
    let mut out = Vec::new();
    for (index, (category, _, _, kinds)) in CATEGORIES.iter().enumerate() {
        for kind in kinds.iter() {
            for recipe in cx.host.recipes_of_type(kind).iter() {
                if let Some(card) = card(cx, index, category, recipe) {
                    out.push(card);
                }
            }
        }
        if *category == "minecraft:fuel" {
            for fuel in cx.fuels {
                let ticks = cx.host.item_burn_time(*fuel).unwrap_or(0);
                let mut c = Card::new(index, [82.0, 36.0], "");
                c.slot([1.0, 18.0], Role::Input, vec![(*fuel, 1)]);
                c.texts.push((
                    [24.0, 4.0],
                    format!("\u{2}jei.tooltip.burn.ticks\u{3}{ticks}"),
                    0xFF80_8080,
                ));
                c.texts.push((
                    [24.0, 14.0],
                    format!("\u{2}jei.tooltip.burn.items\u{3}{:.1}", ticks as f32 / 200.0),
                    0xFF80_8080,
                ));
                out.push(c);
            }
        }
        if *category == "minecraft:brewing" {
            out.extend(crate::brewing::cards(cx, index));
        }
        if *category == "minecraft:compostable" {
            out.extend(compost_cards(cx, index));
        }
        if *category == "minecraft:anvil" {
            out.extend(anvil_cards(cx, index));
        }
    }
    out
}

/// Every item and its id, in id order (the index's map has none).
fn items_by_id<'a>(cx: &'a Ctx<'_>) -> Vec<(&'a str, ItemKey)> {
    let mut v: Vec<(&str, ItemKey)> = cx.ids.iter().map(|(id, k)| (id.as_str(), *k)).collect();
    v.sort_unstable_by(|a, b| a.0.cmp(b.0));
    v
}

/// JEI's Composting category (`CompostableRecipeCategory`): each item a composter takes, with its chance to raise the
/// level (`ComposterBlock.COMPOSTABLES`, `ItemsHost::item_compost_chance`).
fn compost_cards(cx: &Ctx<'_>, index: usize) -> Vec<Card> {
    let mut out = Vec::new();
    for (_, k) in items_by_id(cx) {
        let Some(chance) = cx.host.item_compost_chance(k).filter(|c| *c > 0.0) else {
            continue;
        };
        let mut c = Card::new(index, [120.0, 18.0], "");
        c.slot([1.0, 1.0], Role::Input, vec![(k, 1)]);
        let pct = (chance * 100.0).round() as u32;
        c.texts.push((
            [24.0, 5.0],
            format!("\u{2}jei.tooltip.compostable\u{3}{pct}%"),
            0xFF80_8080,
        ));
        out.push(c);
    }
    out
}

/// JEI's Anvil repairs (`AnvilRecipeMaker`): for every damageable item, a three-quarters damaged one with a repair
/// material comes out a quarter better, and two such items make one with both durabilities and a 5% bonus. The
/// materials are tested against the item's `repairable` component (`ItemResource::repairable`) among the
/// items of the repair-material tags and the common ingots, gems and the like.
fn anvil_cards(cx: &Ctx<'_>, index: usize) -> Vec<Card> {
    let items = items_by_id(cx);
    let mut materials: Vec<ItemKey> = Vec::new();
    for tag in ["repairs", "tool_materials", "repair"] {
        for k in crate::search::tag_items(cx.host, tag) {
            if !materials.contains(&k) {
                materials.push(k);
            }
        }
    }
    const COMMON: [&str; 12] = [
        "ingot",
        "gem",
        "leather",
        "diamond",
        "scute",
        "membrane",
        "planks",
        "cobblestone",
        "emerald",
        "quartz",
        "crystal",
        "plate",
    ];
    for (id, k) in &items {
        let path = id.split(':').nth(1).unwrap_or(id);
        if COMMON.iter().any(|c| path.contains(c)) && !materials.contains(k) {
            materials.push(*k);
        }
    }
    let damage = |d: u32| format!("{{\"minecraft:damage\":{d}}}");
    let mut out = Vec::new();
    for (_, item) in &items {
        let Some(max) = cx.host.max_damage(*item).filter(|m| *m > 1) else {
            continue;
        };
        let worn = ItemResource::of(&ItemStack::of(*item));
        let repairs: Vec<ItemKey> = materials
            .iter()
            .copied()
            .filter(|m| worn.repairable(cx.host, &ItemResource::of(&ItemStack::of(*m))))
            .collect();
        // The inputs three quarters damaged, as JEI draws them.
        let worn_damage = max * 3 / 4;
        // Damaged + material: one material repairs a quarter of the durability.
        if !repairs.is_empty() {
            let mut c = Card::new(index, [125.0, 18.0], "");
            c.slot([1.0, 1.0], Role::Input, vec![(*item, 1)]);
            if let Some(s) = c.slots.last_mut() {
                s.components = vec![damage(worn_damage)];
            }
            c.slot([50.0, 1.0], Role::Input, repairs.iter().map(|m| (*m, 1)).collect());
            c.slot([108.0, 1.0], Role::Output, vec![(*item, 1)]);
            if let Some(s) = c.slots.last_mut() {
                s.components = vec![damage(worn_damage.saturating_sub(max / 4))];
            }
            c.texts.push(([37.0, 5.0], "+".to_owned(), 0xFF80_8080));
            c.arrow = Some([73.0, 1.0]);
            out.push(c);
        }
        // Damaged + damaged of the same item: both durabilities plus 5% of the maximum.
        let mut c = Card::new(index, [125.0, 18.0], "");
        for x in [1.0, 50.0] {
            c.slot([x, 1.0], Role::Input, vec![(*item, 1)]);
            if let Some(s) = c.slots.last_mut() {
                s.components = vec![damage(worn_damage)];
            }
        }
        let left = (max.saturating_sub(worn_damage) * 2 + max / 20).min(max);
        c.slot([108.0, 1.0], Role::Output, vec![(*item, 1)]);
        if let Some(s) = c.slots.last_mut() {
            s.components = vec![damage(max - left)];
        }
        c.texts.push(([37.0, 5.0], "+".to_owned(), 0xFF80_8080));
        c.arrow = Some([73.0, 1.0]);
        out.push(c);
    }
    // Enchanted books on items (`AnvilRecipeMaker.getBookEnchantmentRecipes`): for every item an enchantment
    // supports, the item and the book at each level make the enchanted item; the book and the result step through
    // the levels together.
    if let Some(book) = cx.key("minecraft:enchanted_book") {
        let enchantments = cx.host.enchantments();
        for (_, item) in &items {
            if *item == book {
                continue;
            }
            for e in &enchantments {
                if e.max_level == 0 || !cx.host.enchantment_supports(&e.id, *item) {
                    continue;
                }
                let levels: Vec<u32> = (1..=e.max_level).collect();
                let id = mod_api::serde_json::Value::String(e.id.clone());
                let mut c = Card::new(index, [125.0, 18.0], "");
                c.slot([1.0, 1.0], Role::Input, vec![(*item, 1)]);
                c.slot([50.0, 1.0], Role::Input, levels.iter().map(|_| (book, 1)).collect());
                if let Some(s) = c.slots.last_mut() {
                    s.components = levels.iter().map(|l| crate::subtypes::book_json(&e.id, *l)).collect();
                }
                c.slot([108.0, 1.0], Role::Output, levels.iter().map(|_| (*item, 1)).collect());
                if let Some(s) = c.slots.last_mut() {
                    s.components = levels
                        .iter()
                        .map(|l| format!("{{\"minecraft:enchantments\":{{{id}:{l}}}}}"))
                        .collect();
                }
                c.texts.push(([37.0, 5.0], "+".to_owned(), 0xFF80_8080));
                c.arrow = Some([73.0, 1.0]);
                out.push(c);
            }
        }
    }
    out
}
