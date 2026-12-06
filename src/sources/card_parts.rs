//! Small parts of the source pages' cards: drop slots, amounts, names, short texts.

use super::index::{self, Drop};
use super::math::{percent, title_case};
use crate::vanilla::Ctx;
use crate::view::{Card, Role};
use mod_api::serde_json::Value;
use mod_api::*;
use std::collections::HashMap;

/// What a drop needs or gets besides: Silk Touch, shears, Looting, Fortune.
pub(super) fn extras(flags: u8) -> String {
    let mut out = String::new();
    for (bit, text) in [
        (index::SILK, ", Silk Touch"),
        (index::SHEARS, ", shears"),
        (index::PLAYER, ", player kill"),
        (index::FORTUNE, ", more with Fortune"),
        (index::LOOTING, ", more with Looting"),
        (index::MAYBE, ", sometimes"),
    ] {
        if flags & bit != 0 {
            out.push_str(text);
        }
    }
    out
}

pub(super) fn amount(d: &Drop) -> String {
    if d.low == d.high {
        format!("x{}", d.high.max(1))
    } else {
        format!("x{}-{}", d.low, d.high)
    }
}

pub(super) fn short(id: &str) -> &str {
    id.split_once(':').map_or(id, |p| p.1)
}

/// A list of biomes as a line: "All biomes" when it is every one of the dimension.
pub(super) fn biome_list<'a>(biomes: impl Iterator<Item = &'a String>, of: usize) -> String {
    let list: Vec<&String> = biomes.collect();
    if list.len() >= of && of > 0 {
        return "All biomes".to_owned();
    }
    let names: Vec<String> = list.iter().take(6).map(|b| title_case(short(b))).collect();
    let more = list.len().saturating_sub(names.len());
    if more > 0 {
        format!("{} and {more} more", names.join(", "))
    } else {
        names.join(", ")
    }
}

/// An entity's name in the game's language (resolved when drawn).
pub(super) fn entity_name(id: &str) -> String {
    let (ns, path) = id.split_once(':').unwrap_or(("minecraft", id));
    format!("\u{2}%s\u{3}\u{1}entity.{ns}.{path}")
}

/// The item stacks a drop's item stands for: itself, or a tag's items.
pub(super) fn stacks(
    cx: &Ctx<'_>,
    tags: &mut HashMap<String, Vec<ItemKey>>,
    item: &str,
    count: u32,
) -> Vec<(ItemKey, u32)> {
    if let Some(tag) = item.strip_prefix('#') {
        let keys = tags.entry(tag.to_owned()).or_insert_with(|| {
            cx.ingredient_json(&Value::String(format!("#{tag}")))
                .into_iter()
                .map(|(k, _)| k)
                .collect()
        });
        return keys.iter().map(|k| (*k, count)).collect();
    }
    cx.key(item).map(|k| vec![(k, count)]).unwrap_or_default()
}

/// A slot of drops: its stacks, the chance under it, the tooltip saying the count and what it needs.
pub(super) fn drop_slot(c: &mut Card, at: [f32; 2], list: Vec<(ItemKey, u32)>, d: &Drop) {
    let line = format!("{} {}{}", percent(d.chance), amount(d), extras(d.flags));
    let s = c.slot(at, Role::Output, list);
    s.chance = Some(d.chance.min(1.0) as f32);
    c.hovers.push(([at[0] - 1.0, at[1] - 1.0, 18.0, 18.0], vec![line]));
}

/// A line cut to `n` characters.
pub(super) fn clip(text: &str, n: usize) -> String {
    if text.chars().count() <= n {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(n.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// `getBaseExperienceReward` of a kill, for the mobs that differ from their kind.
pub(super) fn experience(mob: &str, category: &str) -> &'static str {
    match short(mob) {
        "ender_dragon" => "500 (12000 the first time)",
        "wither" => "50",
        "ravager" | "piglin_brute" => "20",
        "blaze" | "guardian" | "elder_guardian" | "evoker" | "illusioner" | "breeze" => "10",
        "slime" | "magma_cube" => "by size",
        "villager" | "wandering_trader" | "iron_golem" | "snow_golem" | "allay" | "bat" => "0",
        "zombie" | "husk" | "drowned" | "skeleton" | "stray" | "bogged" | "creeper" | "spider" | "cave_spider"
        | "enderman" | "ghast" | "hoglin" | "zoglin" | "phantom" | "piglin" | "pillager" | "shulker" | "silverfish"
        | "endermite" | "vex" | "vindicator" | "warden" | "witch" | "wither_skeleton" | "zombie_villager"
        | "zombified_piglin" => "5",
        _ if category == "monster" => "5",
        _ => "1-3",
    }
}
