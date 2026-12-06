//! The loot tables, Villager Trades and How To Get It pages.

use super::card_parts::*;
use super::client::{STEP, TEXT};
use super::index::{Drop, Group, Index};
use super::known::*;
use super::math::title_case;
use super::pages::{cat, sort_drops};
use crate::vanilla::Ctx;
use crate::view::{Card, Role};
use mod_api::*;
use std::collections::{BTreeMap, HashMap};

/// Chests, archaeology, fishing, bartering, shearing and the other tables: one card a table.
pub(super) fn tables(
    cx: &Ctx<'_>,
    by_table: BTreeMap<(Group, String), Vec<(String, Drop)>>,
    base: usize,
    tags: &mut HashMap<String, Vec<ItemKey>>,
    cards: &mut Vec<Card>,
) {
    for ((group, id), mut list) in by_table {
        let category = cat(
            base,
            match group {
                Group::Chest => "jei:chest_loot",
                Group::Archaeology => "jei:archaeology",
                Group::Fishing => "jei:fishing",
                Group::Barter => "jei:bartering",
                Group::Shearing => "jei:shearing",
                Group::Other => "jei:other_sources",
            },
        );
        sort_drops(&mut list);
        let path = short(&id);
        let path = [
            "gameplay/",
            "chests/",
            "archaeology/",
            "shearing/",
            "pots/",
            "dispensers/",
            "spawners/",
        ]
        .iter()
        .find_map(|p| path.strip_prefix(p))
        .unwrap_or(path);
        let per_row = 7;
        let rows = list.len().div_ceil(per_row).max(1);
        let mut c = Card::new(category, [per_row as f32 * STEP, 14.0 + rows as f32 * 28.0], &id);
        c.texts.push(([1.0, 1.0], title_case(&path.replace('/', " ")), TEXT));
        for (i, (item, d)) in list.iter().enumerate() {
            let s = stacks(cx, tags, item, d.high.max(1));
            if s.is_empty() {
                continue;
            }
            let at = [1.0 + (i % per_row) as f32 * STEP, 13.0 + (i / per_row) as f32 * 28.0];
            drop_slot(&mut c, at, s, d);
        }
        cards.push(c);
    }
}

/// Villager Trades: one card a trade, the villager of its profession drawn.
pub(super) fn villager_trades(cx: &Ctx<'_>, index: &Index, base: usize, cards: &mut Vec<Card>) {
    let trades = cat(base, "jei:villager_trades");
    for t in &index.trades {
        let Some(gives) = cx.key(&t.gives.0) else { continue };
        let wandering = t.who == "wandering_trader";
        let mut c = Card::new(
            trades,
            [140.0, 48.0],
            &format!("jei:trade/{}/{}", t.who, short(&t.gives.0)),
        );
        let (kind, spec) = if wandering {
            ("minecraft:wandering_trader".to_owned(), String::new())
        } else {
            (
                "minecraft:villager".to_owned(),
                format!("villager:{}:{}", t.who, t.level.unwrap_or(1)),
            )
        };
        c.entity = Some((kind, spec, [1.0, 1.0, 26.0, 46.0]));
        // The profession, and under it the level by the merchant screen's own names: the work station's icon
        // takes the card's top right, so both stay within the 94 pixels before it.
        let who = if wandering {
            "entity.minecraft.wandering_trader".to_owned()
        } else {
            format!("entity.minecraft.villager.{}", t.who)
        };
        c.texts.push(([30.0, 2.0], format!("\u{2}%s\u{3}\u{1}{who}"), TEXT));
        if let Some(l) = t.level.filter(|_| !wandering) {
            c.texts.push((
                [30.0, 11.0],
                format!("\u{2}%s\u{3}\u{1}merchant.level.{}", l.clamp(1, 5)),
                0xFF60_6060,
            ));
        }
        for (i, (item, n)) in t.wants.iter().enumerate().take(2) {
            if let Some(k) = cx.key(item) {
                c.slot([30.0 + i as f32 * STEP, 24.0], Role::Input, vec![(k, *n)]);
            }
        }
        c.arrow = Some([74.0, 23.0]);
        c.slot([106.0, 24.0], Role::Output, vec![(gives, t.gives.1)]);
        if let Some((_, block)) = WORK_STATIONS.iter().find(|(w, _)| *w == t.who)
            && let Some(k) = cx.key(&format!("minecraft:{block}"))
        {
            c.slot([124.0, 2.0], Role::Other, vec![(k, 1)]);
        }
        cards.push(c);
    }
}

/// How To Get It: what no table says.
pub(super) fn how_to_get(cx: &Ctx<'_>, base: usize, cards: &mut Vec<Card>) {
    let how = cat(base, "jei:how_to_get");
    let mut notes: Vec<(String, &str)> = SPECIAL.iter().map(|(i, n)| ((*i).to_owned(), *n)).collect();
    for id in cx.ids.keys() {
        if id.ends_with("_spawn_egg") {
            notes.push((id.clone(), "Creative mode only."));
        }
    }
    // Concrete has no recipe: its powder hardens where it touches water. The powder goes in, so its uses find it.
    let mut concrete: Vec<&String> = cx.ids.keys().filter(|id| id.ends_with("_concrete_powder")).collect();
    concrete.sort();
    for powder in concrete {
        let hard = powder.trim_end_matches("_powder");
        let (Some(p), Some(k)) = (cx.key(powder), cx.key(hard)) else {
            continue;
        };
        let mut c = Card::new(how, [160.0, 20.0], &format!("jei:how_to_get/{}", short(hard)));
        c.slot([1.0, 1.0], Role::Input, vec![(p, 1)]);
        c.arrow = Some([22.0, 0.0]);
        c.slot([52.0, 1.0], Role::Output, vec![(k, 1)]);
        c.texts.push((
            [0.0, 0.0],
            "\u{1}Concrete powder hardens into concrete where it touches water.".to_owned(),
            TEXT,
        ));
        cards.push(c);
    }
    notes.sort();
    for (item, note) in notes {
        let Some(k) = cx.key(&item) else { continue };
        let mut c = Card::new(how, [160.0, 20.0], &format!("jei:how_to_get/{}", short(&item)));
        c.slot([1.0, 1.0], Role::Output, vec![(k, 1)]);
        c.texts.push(([0.0, 0.0], format!("\u{1}{note}"), TEXT));
        cards.push(c);
    }
}
