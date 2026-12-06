//! Where every item comes from, worked out on the server from its own data packs (vanilla's included, and any a
//! world adds): loot tables give the blocks, mobs, chests and other sources of an item with chances worked out from
//! the tables; the world generator's data gives where blocks generate and how much of each ore there is; the
//! `villager_trade` files give the trades. Ported from the Horizon JEI kit's `collection.rs`, which read the same
//! JSON from the game's files; here a server reload listener hands it over ([`super::server`]).
//!
//! Nothing here panics on bad data: a table or feature that doesn't read is skipped (a panic in a reload listener
//! would stop the server).

use super::math::{average, height_shape, range, solid, tries, vein_blocks};
use mod_api::serde_json::{self, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

mod conditions;
mod json;
mod loot;
mod structures;
mod trades;
mod worldgen;

use conditions::*;
use loot::*;
use structures::*;
use trades::*;
use worldgen::*;

pub(crate) const SILK: u8 = 1;
pub(crate) const SHEARS: u8 = 2;
pub(crate) const PLAYER: u8 = 4;
pub(crate) const FORTUNE: u8 = 8;
pub(crate) const LOOTING: u8 = 16;
/// Depends on something a page can't show (the mob's variant, the weather, ...).
pub(crate) const MAYBE: u8 = 32;
/// Depends on the block's state (a grown crop): an `alternatives` entry goes on to the next child.
const STATE: u8 = 64;

pub(crate) const DIMENSIONS: [&str; 3] = ["Overworld", "The Nether", "The End"];
/// Each dimension's lowest block and height.
pub(crate) const WORLD: [(i32, i32); 3] = [(-64, 384), (0, 256), (0, 256)];

/// The raw folders a server reload listener read: id (`minecraft:blocks/stone`) to its JSON. Structures are their
/// templates' palettes already (`minecraft:village/plains/houses/plains_small_house_1` to block ids).
#[derive(Default, Clone)]
pub(crate) struct Data {
    pub loot: HashMap<String, Value>,
    pub features: HashMap<String, Value>,
    pub placed: HashMap<String, Value>,
    pub biomes: HashMap<String, Value>,
    pub providers: HashMap<String, Value>,
    pub rules: HashMap<String, Value>,
    pub settings: HashMap<String, Value>,
    pub biome_tags: HashMap<String, Value>,
    pub trades: HashMap<String, Value>,
    /// `tags/villager_trade`: which professions, at which level, offer which trades (`minecraft:armorer/level_2`).
    pub trade_tags: HashMap<String, Value>,
    pub structures: HashMap<String, Vec<String>>,
    /// `worldgen/structure`: each structure's definition (its `spawn_overrides`).
    pub structure_defs: HashMap<String, Value>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Hand,
    Silk,
    Shears,
}

/// A loot table's kind of source, for its tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    Chest,
    Archaeology,
    Fishing,
    Barter,
    Shearing,
    Other,
}

impl Group {
    const ALL: [Group; 6] = [
        Group::Chest,
        Group::Archaeology,
        Group::Fishing,
        Group::Barter,
        Group::Shearing,
        Group::Other,
    ];
    fn code(self) -> u8 {
        self as u8
    }
    fn of(code: u64) -> Option<Group> {
        Self::ALL.get(code as usize).copied()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    Block(String),
    Mob(String),
    Table(Group, String),
}

#[derive(Clone, Debug)]
pub(crate) struct Drop {
    pub source: Source,
    pub chance: f64,
    pub low: u32,
    pub high: u32,
    pub flags: u8,
}

/// How much of one ore a dimension's biomes generate.
#[derive(Clone, Debug)]
pub(crate) struct Ore {
    pub dimension: usize,
    /// None: every biome of the dimension.
    pub biomes: Option<Vec<String>>,
    pub per_chunk: f64,
    /// Its part of all blocks from `low` to `high`.
    pub share: f64,
    /// Its percent of each layer's blocks, from the world's bottom up.
    pub layers: Vec<f32>,
    pub low: i32,
    pub high: i32,
    pub peak: i32,
}

#[derive(Default, Clone, Debug)]
pub(crate) struct Natural {
    /// Dimensions whose terrain has it.
    pub terrain: BTreeSet<usize>,
    /// Dimension to the biomes a feature places it in.
    pub biomes: BTreeMap<usize, BTreeSet<String>>,
    pub structures: BTreeSet<String>,
}

/// One villager trade.
#[derive(Clone, Debug)]
pub(crate) struct Trade {
    pub who: String,
    pub level: Option<u32>,
    pub wants: Vec<(String, u32)>,
    pub gives: (String, u32),
}

#[derive(Default, Clone, Debug)]
pub(crate) struct Index {
    pub drops: HashMap<String, Vec<Drop>>,
    pub natural: HashMap<String, Natural>,
    pub ores: HashMap<String, Vec<Ore>>,
    /// Each dimension's number of biomes.
    pub biome_counts: [usize; 3],
    /// A mob's category and the biomes it spawns in, by dimension.
    pub spawns: HashMap<String, (String, [BTreeSet<String>; 3])>,
    pub trades: Vec<Trade>,
    /// A mob to the structures that spawn it (`spawn_overrides`: witch huts, monuments, fortresses...).
    pub structure_spawns: HashMap<String, BTreeSet<String>>,
}

// ---------------------------------------------------------------------------------------------------------
// Loot tables.

// ---------------------------------------------------------------------------------------------------------
// The world generator's data.

/// The whole index.
pub(crate) fn build(data: &Data) -> Index {
    let mut index = Index::default();
    loot(&data.loot, &mut index);
    worldgen(data, &mut index);
    trades(data, &mut index);
    index
}

// ---------------------------------------------------------------------------------------------------------
// The wire: the index as compact JSON, sent to each client.
