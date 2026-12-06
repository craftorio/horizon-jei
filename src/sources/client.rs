//! The client half of the sources: the server's index arrives on `jei:sources` in parts, and becomes JEI categories
//! and cards (World Gen, Block Drops, Mob Drops, Chest Loot, Archaeology, Fishing, Piglin Bartering, Shearing,
//! Villager Trades, Other Sources, How To Get It), so R and U find them as they find recipes. The pages follow the
//! Horizon JEI kit's (Just Enough Resources' layout).

use super::index::{Drop, Group, Index, Source};
use super::loot_pages::*;
use super::pages::*;
use crate::vanilla::Ctx;
use crate::view::{Card, Category};
use mod_api::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

pub(super) const TEXT: u32 = 0xFF40_4040;
pub(super) const STEP: f32 = 24.0;

/// The index, once every part of a generation arrived.
static INDEX: Mutex<Option<Arc<Index>>> = Mutex::new(None);
/// Bumped when a new index arrives: the cards are made again.
pub(crate) static VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Parts of the generation arriving: generation, total, parts by number.
type Parts = (u64, usize, BTreeMap<usize, Vec<u8>>);
static PARTS: Mutex<Option<Parts>> = Mutex::new(None);
/// When the client last asked.
static ASKED: Mutex<u64> = Mutex::new(0);

/// Asks the server for the index every five seconds until it has one (from `render_frame_pre`).
pub(crate) fn request(host: &mut dyn ClientHost, millis: u64) {
    if INDEX.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return;
    }
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if *asked != 0 && millis < *asked + 5000 {
        return;
    }
    *asked = millis.max(1);
    let _ = host.send_payload_to_server(&PayloadId(super::server::CHANNEL.into()), PayloadBytes(b"?".to_vec()));
}

/// Whether the server's sources index has arrived (`ensure_index` waits for it before the first build).
pub(crate) fn has_index() -> bool {
    INDEX.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// A new world: the index is asked for again.
pub(crate) fn forget() {
    *INDEX.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *PARTS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = 0;
    VERSION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

pub(crate) fn status() -> String {
    match INDEX.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some(i) => format!(
            "sources: {} items' drops, {} ores, {} natural blocks, {} mobs' spawns, {} trades",
            i.drops.len(),
            i.ores.len(),
            i.natural.len(),
            i.spawns.len(),
            i.trades.len()
        ),
        None => {
            let parts = PARTS.lock().unwrap_or_else(|e| e.into_inner());
            match parts.as_ref() {
                Some((g, total, got)) => format!("sources: generation {g}, {} of {total} parts", got.len()),
                None => "sources: none yet".to_owned(),
            }
        }
    }
}

/// `jei:sources` on the client: one part of the index.
pub(crate) struct FromServer;

impl IPayloadHandler for FromServer {
    fn handle(&self, payload: PayloadBytes, _cx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        receive(&payload.0);
        Ok(())
    }
}

fn receive(data: &[u8]) {
    let Some(nl) = data.iter().position(|b| *b == b'\n') else {
        return;
    };
    let head = String::from_utf8_lossy(&data[..nl]);
    let mut nums = head.split(' ').filter_map(|n| n.parse::<u64>().ok());
    let (Some(generation), Some(i), Some(total)) = (nums.next(), nums.next(), nums.next()) else {
        return;
    };
    let (i, total) = (i as usize, total as usize);
    let mut parts = PARTS.lock().unwrap_or_else(|e| e.into_inner());
    if parts.as_ref().is_none_or(|(g, t, _)| *g != generation || *t != total) {
        *parts = Some((generation, total, BTreeMap::new()));
    }
    let Some((_, _, got)) = parts.as_mut() else { return };
    got.insert(i, data[nl + 1..].to_vec());
    if got.len() == total {
        let bytes: Vec<u8> = got.values().flat_map(|p| p.iter().copied()).collect();
        *parts = None;
        if let Some(index) = Index::from_json(&String::from_utf8_lossy(&bytes)) {
            *INDEX.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(index));
            VERSION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }
}

/// A trade card's villager: `villager:<profession>:<level>` becomes its `VillagerData`.
pub(crate) fn snbt(spec: &str) -> Option<Compound> {
    let mut parts = spec.split(':');
    if parts.next()? != "villager" {
        return None;
    }
    let profession = parts.next()?;
    let level: i32 = parts.next().and_then(|l| l.parse().ok()).unwrap_or(1);
    let mut data = Compound::new();
    data.insert(
        "profession".into(),
        Tag::String(format!("minecraft:{profession}").as_str().into()),
    );
    data.insert("level".into(), Tag::Int(level));
    data.insert("type".into(), Tag::String("minecraft:plains".into()));
    let mut root = Compound::new();
    root.insert("VillagerData".into(), Tag::Compound(data));
    Some(root)
}

// ---------------------------------------------------------------------------------------------------------
// The cards.

pub(super) const CATEGORIES: [(&str, &str, &str, &[&str]); 11] = [
    ("jei:world_gen", "jei.category.world_gen", "minecraft:grass_block", &[]),
    (
        "jei:block_drops",
        "jei.category.block_drops",
        "minecraft:diamond_pickaxe",
        &["minecraft:diamond_pickaxe"],
    ),
    ("jei:mob_drops", "jei.category.mob_drops", "minecraft:zombie_head", &[]),
    (
        "jei:chest_loot",
        "jei.category.chest_loot",
        "minecraft:chest",
        &["minecraft:chest"],
    ),
    (
        "jei:archaeology",
        "jei.category.archaeology",
        "minecraft:brush",
        &["minecraft:brush"],
    ),
    (
        "jei:fishing",
        "jei.category.fishing",
        "minecraft:fishing_rod",
        &["minecraft:fishing_rod"],
    ),
    (
        "jei:bartering",
        "jei.category.bartering",
        "minecraft:gold_ingot",
        &["minecraft:gold_ingot"],
    ),
    (
        "jei:shearing",
        "jei.category.shearing",
        "minecraft:shears",
        &["minecraft:shears"],
    ),
    (
        "jei:villager_trades",
        "jei.category.villager_trades",
        "minecraft:emerald",
        &[],
    ),
    (
        "jei:other_sources",
        "jei.category.other_sources",
        "minecraft:knowledge_book",
        &[],
    ),
    ("jei:how_to_get", "jei.category.how_to_get", "minecraft:book", &[]),
];

/// The source pages as JEI categories and cards, once the server's index arrived.
pub(crate) fn add(cx: &Ctx<'_>, categories: &mut Vec<Category>, cards: &mut Vec<Card>) {
    let Some(index) = INDEX.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        return;
    };
    let base = categories.len();
    for (id, title, icon, catalysts) in CATEGORIES {
        categories.push(Category {
            id: id.to_owned(),
            title: title.to_owned(),
            icon: cx.key(icon),
            catalysts: catalysts.iter().filter_map(|c| cx.key(c)).collect(),
        });
    }
    let mut tags: HashMap<String, Vec<ItemKey>> = HashMap::new();

    // Who drops what: the drops by their source.
    let mut by_block: BTreeMap<String, Vec<(String, Drop)>> = BTreeMap::new();
    let mut by_mob: BTreeMap<String, Vec<(String, Drop)>> = BTreeMap::new();
    let mut by_table: BTreeMap<(Group, String), Vec<(String, Drop)>> = BTreeMap::new();
    for (item, list) in &index.drops {
        for d in list {
            let e = (item.clone(), d.clone());
            match &d.source {
                Source::Block(b) => by_block.entry(b.clone()).or_default().push(e),
                Source::Mob(m) => by_mob.entry(m.clone()).or_default().push(e),
                Source::Table(g, id) => by_table.entry((*g, id.clone())).or_default().push(e),
            }
        }
    }
    world_gen(cx, &index, &by_block, base, &mut tags, cards);
    block_drops(cx, by_block, base, &mut tags, cards);
    mob_drops(cx, &index, by_mob, base, &mut tags, cards);
    tables(cx, by_table, base, &mut tags, cards);
    villager_trades(cx, &index, base, cards);
    how_to_get(cx, base, cards);
}
