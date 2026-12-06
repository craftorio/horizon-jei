//! The source pages' cards: World Gen, the drops, the loot tables, the trades and How To Get It.

use super::card_parts::*;
use super::client::{CATEGORIES, STEP, TEXT};
use super::index::{self, DIMENSIONS, Drop, Index, Source, WORLD};
use super::known::*;
use super::math::{percent, trim_count};
use crate::vanilla::Ctx;
use crate::view::{Card, Graph, Role};
use mod_api::*;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The category `id` of the source pages, which start at `base`.
pub(super) fn cat(base: usize, id: &str) -> usize {
    base + CATEGORIES.iter().position(|c| c.0 == id).unwrap_or(0)
}

/// Most likely first, then by item.
pub(super) fn sort_drops(list: &mut [(String, Drop)]) {
    list.sort_by(|a, b| b.1.chance.total_cmp(&a.1.chance).then_with(|| a.0.cmp(&b.0)))
}

/// World Gen: each ore's graph, then where other blocks generate.
pub(super) fn world_gen(
    cx: &Ctx<'_>,
    index: &Index,
    by_block: &BTreeMap<String, Vec<(String, Drop)>>,
    base: usize,
    tags: &mut HashMap<String, Vec<ItemKey>>,
    cards: &mut Vec<Card>,
) {
    let world = cat(base, "jei:world_gen");
    let mut graphed: HashSet<(String, usize)> = HashSet::new();
    let mut ore_blocks: Vec<&String> = index.ores.keys().collect();
    ore_blocks.sort();
    for block in ore_blocks {
        let Some(key) = cx.key(block) else { continue };
        let mut ores = index.ores[block].clone();
        ores.sort_by(|a, b| {
            a.dimension
                .cmp(&b.dimension)
                .then_with(|| a.biomes.is_some().cmp(&b.biomes.is_some()))
        });
        let mut drops: Vec<(String, Drop)> = by_block.get(block).cloned().unwrap_or_default();
        drops.retain(|(_, d)| d.flags & (index::SILK | index::SHEARS) == 0);
        sort_drops(&mut drops);
        for ore in ores {
            graphed.insert((block.clone(), ore.dimension));
            let mut c = Card::new(world, [160.0, 92.0], &format!("jei:world_gen/{}", short(block)));
            c.slot([1.0, 1.0], Role::Output, vec![(key, 1)]);
            for (i, (item, d)) in drops.iter().filter(|(i, _)| i != block).take(3).enumerate() {
                let list = stacks(cx, tags, item, d.high.max(1));
                if !list.is_empty() {
                    drop_slot(&mut c, [141.0 - i as f32 * STEP, 1.0], list, d);
                }
            }
            let scope = match &ore.biomes {
                None => "All biomes".to_owned(),
                Some(b) => biome_list(b.iter(), index.biome_counts[ore.dimension]),
            };
            c.texts.push((
                [22.0, 2.0],
                format!("\u{2}jei.source.dimension.{}\u{3}", ore.dimension),
                TEXT,
            ));
            c.texts.push(([22.0, 11.0], clip(&scope, 24), 0xFF60_6060));
            let (bottom, height) = WORLD[ore.dimension];
            c.graph = Some(Graph {
                rect: [1.0, 22.0, 158.0, 34.0],
                values: ore.layers.clone(),
                bottom,
                top: bottom + height - 1,
            });
            c.texts.push((
                [1.0, 72.0],
                format!(
                    "\u{2}jei.source.ore.share\u{3}{}\u{3}{}\u{3}{}",
                    percent(ore.share),
                    ore.low,
                    ore.high
                ),
                TEXT,
            ));
            c.texts.push((
                [1.0, 82.0],
                format!(
                    "\u{2}jei.source.ore.peak\u{3}{}\u{3}{}",
                    ore.peak,
                    trim_count(ore.per_chunk)
                ),
                TEXT,
            ));
            cards.push(c);
        }
    }
    let mut natural: Vec<(&String, &index::Natural)> = index.natural.iter().collect();
    natural.sort_by(|a, b| a.0.cmp(b.0));
    for (block, n) in natural {
        let Some(key) = cx.key(block) else { continue };
        let mut lines: Vec<String> = Vec::new();
        for d in &n.terrain {
            lines.push(format!("{}: part of the terrain", DIMENSIONS[*d]));
        }
        for (d, biomes) in &n.biomes {
            if !graphed.contains(&(block.clone(), *d)) && !n.terrain.contains(d) {
                lines.push(format!(
                    "{}: {}",
                    DIMENSIONS[*d],
                    biome_list(biomes.iter(), index.biome_counts[*d])
                ));
            }
        }
        if !n.structures.is_empty() {
            let list: Vec<&str> = n.structures.iter().map(String::as_str).collect();
            lines.push(format!("In structures: {}", list.join(", ")));
        }
        if lines.is_empty() {
            continue;
        }
        let mut c = Card::new(world, [160.0, 20.0], &format!("jei:natural/{}", short(block)));
        c.slot([1.0, 1.0], Role::Output, vec![(key, 1)]);
        c.texts
            .push(([22.0, 5.0], "\u{2}jei.source.generates\u{3}".to_owned(), TEXT));
        for l in lines {
            c.texts.push(([0.0, 0.0], format!("\u{1}{l}"), TEXT));
        }
        cards.push(c);
    }
}

/// Block Drops: one card a block, its drops beside it.
pub(super) fn block_drops(
    cx: &Ctx<'_>,
    by_block: BTreeMap<String, Vec<(String, Drop)>>,
    base: usize,
    tags: &mut HashMap<String, Vec<ItemKey>>,
    cards: &mut Vec<Card>,
) {
    let blocks = cat(base, "jei:block_drops");
    for (block, mut list) in by_block {
        // A block that simply drops itself, as JEI's own lists never show: only blocks that need a tool
        // (silk touch, shears), drop something else, or drop by chance or in numbers get a card.
        let plain = |(item, d): &(String, Drop)| {
            *item == block
                && d.flags & (index::SILK | index::SHEARS) == 0
                && d.chance >= 1.0
                && d.low <= 1
                && d.high <= 1
        };
        if list.iter().all(plain) {
            continue;
        }
        sort_drops(&mut list);
        let first = list.first().map(|(i, _)| i.clone());
        let icon = cx.key(&block).or_else(|| first.and_then(|i| cx.key(&i)));
        let Some(icon) = icon else { continue };
        let per_row = 5;
        let rows = list.len().div_ceil(per_row).max(1);
        let mut c = Card::new(
            blocks,
            [52.0 + per_row as f32 * STEP, 24.0 + rows as f32 * 28.0 - 6.0],
            &format!("jei:block_drops/{}", short(&block)),
        );
        let (ns, path) = block.split_once(':').unwrap_or(("minecraft", &block));
        c.texts
            .push(([1.0, 1.0], format!("\u{2}%s\u{3}\u{1}block.{ns}.{path}"), TEXT));
        c.slot([1.0, 15.0], Role::Input, vec![(icon, 1)]);
        c.arrow = Some([22.0, 14.0]);
        for (i, (item, d)) in list.iter().enumerate() {
            let list = stacks(cx, tags, item, d.high.max(1));
            if list.is_empty() {
                continue;
            }
            let at = [52.0 + (i % per_row) as f32 * STEP, 15.0 + (i / per_row) as f32 * 28.0];
            drop_slot(&mut c, at, list, d);
        }
        cards.push(c);
    }
}

/// Mob Drops: one card a mob, drawn, with where it spawns and its drops; its spawn egg goes in.
pub(super) fn mob_drops(
    cx: &Ctx<'_>,
    index: &Index,
    by_mob: BTreeMap<String, Vec<(String, Drop)>>,
    base: usize,
    tags: &mut HashMap<String, Vec<ItemKey>>,
    cards: &mut Vec<Card>,
) {
    let mobs = cat(base, "jei:mob_drops");
    for (mob, mut list) in by_mob {
        sort_drops(&mut list);
        let mut seen = HashSet::new();
        list.retain(|(i, _)| seen.insert(i.clone()));
        for (item, m, note) in CODE_DROPS {
            if *m == mob && !list.iter().any(|(i, _)| i == item) {
                list.push((
                    (*item).to_owned(),
                    Drop {
                        source: Source::Mob(mob.clone()),
                        chance: 0.0,
                        low: 1,
                        high: 1,
                        flags: index::MAYBE,
                    },
                ));
                let _ = note;
            }
        }
        let per_row = 5;
        let rows = list.len().div_ceil(per_row).max(1);
        let height = (46.0 + rows as f32 * 28.0).max(80.0);
        let mut c = Card::new(
            mobs,
            [46.0 + per_row as f32 * STEP, height],
            &format!("jei:mob_drops/{}", short(&mob)),
        );
        c.entity = Some((mob.clone(), String::new(), [1.0, 1.0, 40.0, 56.0]));
        c.texts.push(([46.0, 2.0], entity_name(&mob), TEXT));
        let (category, by_dim) = index.spawns.get(&mob).cloned().unwrap_or_default();
        let mut parts = Vec::new();
        for (d, biomes) in by_dim.iter().enumerate() {
            if !biomes.is_empty() {
                let l = biome_list(biomes.iter(), index.biome_counts[d]);
                parts.push(if l == "All biomes" { DIMENSIONS[d].to_owned() } else { l });
            }
        }
        if let Some(list) = index.structure_spawns.get(&mob) {
            let list: Vec<&str> = list.iter().map(String::as_str).collect();
            parts.push(format!("in {}", list.join(", ")));
        }
        if parts.is_empty()
            && let Some((_, placed)) = PLACED.iter().find(|(m, _)| *m == mob)
        {
            parts.push((*placed).to_owned());
        }
        let spawn = if parts.is_empty() {
            "Spawns: other ways (events, spawners)".to_owned()
        } else {
            format!("Spawns: {}", parts.join("; "))
        };
        let mut info = vec![clip(&spawn, 26)];
        if spawn.chars().count() > 26 {
            c.hovers.push(([46.0, 11.0, 120.0, 10.0], vec![spawn.clone()]));
        }
        match category.as_str() {
            "monster" => info.push("\u{2}jei.source.light.dark\u{3}".to_owned()),
            "creature" => info.push("\u{2}jei.source.light.bright\u{3}".to_owned()),
            _ => {}
        }
        info.push(format!("\u{2}jei.source.xp\u{3}{}", experience(&mob, &category)));
        for (i, line) in info.into_iter().enumerate() {
            c.texts.push(([46.0, 12.0 + i as f32 * 10.0], line, 0xFF60_6060));
        }
        if let Some(egg) = cx.key(&format!("{mob}_spawn_egg")) {
            c.slot([12.0, 60.0], Role::Input, vec![(egg, 1)]);
        }
        for (i, (item, d)) in list.iter().enumerate() {
            let stacks_of = stacks(cx, tags, item, d.high.max(1));
            if stacks_of.is_empty() {
                continue;
            }
            let at = [46.0 + (i % per_row) as f32 * STEP, 46.0 + (i / per_row) as f32 * 28.0];
            if d.chance <= 0.0 {
                // A drop the game's code makes (a creeper's discs): its note instead of a chance.
                let note = CODE_DROPS
                    .iter()
                    .find(|(i, m, _)| *i == item && *m == mob)
                    .map_or("", |n| n.2);
                c.slot(at, Role::Output, stacks_of);
                c.hovers
                    .push(([at[0] - 1.0, at[1] - 1.0, 18.0, 18.0], vec![note.to_owned()]));
            } else {
                drop_slot(&mut c, at, stacks_of, d);
            }
        }
        cards.push(c);
    }
}
