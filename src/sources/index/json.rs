//! The index as JSON, as the server sends it in parts.

use super::*;

impl Index {
    pub(crate) fn to_json(&self) -> String {
        let source = |s: &Source| match s {
            Source::Block(b) => json!(["b", b]),
            Source::Mob(m) => json!(["m", m]),
            Source::Table(g, id) => json!(["t", g.code(), id]),
        };
        let round = |c: f64| (c * 1e5).round() / 1e5;
        let drops: serde_json::Map<String, Value> = self
            .drops
            .iter()
            .map(|(item, list)| {
                let list: Vec<Value> = list
                    .iter()
                    .map(|d| json!([source(&d.source), round(d.chance), d.low, d.high, d.flags]))
                    .collect();
                (item.clone(), Value::Array(list))
            })
            .collect();
        let natural: serde_json::Map<String, Value> = self
            .natural
            .iter()
            .map(|(block, n)| {
                let biomes: serde_json::Map<String, Value> =
                    n.biomes.iter().map(|(d, b)| (d.to_string(), json!(b))).collect();
                (block.clone(), json!([n.terrain, biomes, n.structures]))
            })
            .collect();
        let ores: serde_json::Map<String, Value> = self
            .ores
            .iter()
            .map(|(block, list)| {
                let list: Vec<Value> = list
                    .iter()
                    .map(|o| {
                        let layers: Vec<f32> = o.layers.iter().map(|l| (l * 1000.0).round() / 1000.0).collect();
                        json!([
                            o.dimension,
                            o.biomes,
                            round(o.per_chunk),
                            round(o.share),
                            layers,
                            o.low,
                            o.high,
                            o.peak
                        ])
                    })
                    .collect();
                (block.clone(), Value::Array(list))
            })
            .collect();
        let spawns: serde_json::Map<String, Value> = self
            .spawns
            .iter()
            .map(|(mob, (category, by_dim))| (mob.clone(), json!([category, by_dim])))
            .collect();
        let trades: Vec<Value> = self
            .trades
            .iter()
            .map(|t| json!([t.who, t.level, t.wants, t.gives]))
            .collect();
        let structure_spawns: serde_json::Map<String, Value> = self
            .structure_spawns
            .iter()
            .map(|(m, s)| (m.clone(), json!(s)))
            .collect();
        json!({ "drops": drops, "natural": natural, "ores": ores, "biomes": self.biome_counts, "spawns": spawns, "trades": trades, "structure_spawns": structure_spawns }).to_string()
    }

    pub(crate) fn from_json(text: &str) -> Option<Index> {
        let v: Value = serde_json::from_str(text).ok()?;
        let s = |v: &Value| v.as_str().map(str::to_owned);
        let n = |v: &Value| v.as_u64().unwrap_or(0) as u32;
        let set = |v: &Value| -> BTreeSet<String> { v.as_array().into_iter().flatten().filter_map(s).collect() };
        let mut index = Index::default();
        for (item, list) in v["drops"].as_object()? {
            let mut out = Vec::new();
            for d in list.as_array().into_iter().flatten() {
                let src = &d[0];
                let source = match src[0].as_str() {
                    Some("b") => Source::Block(s(&src[1])?),
                    Some("m") => Source::Mob(s(&src[1])?),
                    Some("t") => Source::Table(Group::of(src[1].as_u64()?)?, s(&src[2])?),
                    _ => continue,
                };
                out.push(Drop {
                    source,
                    chance: d[1].as_f64().unwrap_or(0.0),
                    low: n(&d[2]),
                    high: n(&d[3]),
                    flags: n(&d[4]) as u8,
                });
            }
            index.drops.insert(item.clone(), out);
        }
        for (block, x) in v["natural"].as_object()? {
            let terrain = x[0]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| d.as_u64().map(|d| d as usize))
                .collect();
            let biomes = x[1]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(d, b)| Some((d.parse().ok()?, set(b))))
                .collect();
            index.natural.insert(
                block.clone(),
                Natural {
                    terrain,
                    biomes,
                    structures: set(&x[2]),
                },
            );
        }
        for (block, list) in v["ores"].as_object()? {
            let mut out = Vec::new();
            for o in list.as_array().into_iter().flatten() {
                out.push(Ore {
                    dimension: (o[0].as_u64().unwrap_or(0) as usize).min(2),
                    biomes: o[1].as_array().map(|a| a.iter().filter_map(s).collect()),
                    per_chunk: o[2].as_f64().unwrap_or(0.0),
                    share: o[3].as_f64().unwrap_or(0.0),
                    layers: o[4]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|l| l.as_f64().unwrap_or(0.0) as f32)
                        .collect(),
                    low: o[5].as_i64().unwrap_or(0) as i32,
                    high: o[6].as_i64().unwrap_or(0) as i32,
                    peak: o[7].as_i64().unwrap_or(0) as i32,
                });
            }
            index.ores.insert(block.clone(), out);
        }
        for (i, c) in v["biomes"].as_array().into_iter().flatten().enumerate().take(3) {
            index.biome_counts[i] = c.as_u64().unwrap_or(0) as usize;
        }
        for (mob, x) in v["spawns"].as_object()? {
            let mut by_dim: [BTreeSet<String>; 3] = Default::default();
            for (d, b) in x[1].as_array().into_iter().flatten().enumerate().take(3) {
                by_dim[d] = set(b);
            }
            index.spawns.insert(mob.clone(), (s(&x[0]).unwrap_or_default(), by_dim));
        }
        let pair = |v: &Value| Some((s(&v[0])?, n(&v[1]).max(1)));
        for t in v["trades"].as_array().into_iter().flatten() {
            let Some(gives) = pair(&t[3]) else { continue };
            index.trades.push(Trade {
                who: s(&t[0]).unwrap_or_default(),
                level: t[1].as_u64().map(|l| l as u32),
                wants: t[2].as_array().into_iter().flatten().filter_map(pair).collect(),
                gives,
            });
        }
        for (mob, list) in v["structure_spawns"].as_object().into_iter().flatten() {
            index.structure_spawns.insert(mob.clone(), set(list));
        }
        Some(index)
    }
}
