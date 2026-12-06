//! Loot tables: what each block, mob and table drops, with its chance and count.

use super::*;

#[derive(Clone, Debug)]
pub(crate) struct Got {
    item: String,
    chance: f64,
    low: u32,
    high: u32,
    flags: u8,
}

/// What `functions` make of one stack's count.
pub(crate) fn count_of(v: &Value, got: &mut Got) {
    let one = v.get("modifier").filter(|m| m.is_object());
    let lists = [v.get("functions"), v.get("modifier")];
    let list = lists.iter().flatten().filter_map(|l| l.as_array()).flatten().chain(one);
    for f in list {
        match f
            .get("type")
            .or_else(|| f.get("function"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim_start_matches("minecraft:")
        {
            "set_count" => {
                let (low, high, chance) = f.get("count").map_or((1, 1, 1.0), range);
                if f.get("add").and_then(Value::as_bool) == Some(true) {
                    got.high = got.high.saturating_add(high);
                } else if f.get("conditions").is_some() || f.get("condition").is_some() {
                    // Only in some states (more candles): the count ranges over both.
                    got.low = got.low.min(low);
                    got.high = got.high.max(high);
                } else {
                    got.low = low;
                    got.high = high;
                    got.chance *= chance;
                }
            }
            "enchanted_count_increase" | "looting_enchant" => got.flags |= LOOTING,
            "apply_bonus" => got.flags |= FORTUNE,
            _ => {}
        }
    }
}

/// The stacks an entry gives when it is picked; false when its conditions fail.
pub(crate) fn entry(v: &Value, tables: &HashMap<String, Value>, tool: Tool, depth: u32, out: &mut Vec<Got>) -> bool {
    let test = conditions(v, tool);
    if !test.pass {
        return false;
    }
    let start = out.len();
    let kind = v
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim_start_matches("minecraft:");
    let children = v
        .get("children")
        .and_then(Value::as_array)
        .map_or(&[][..], |c| c.as_slice());
    match kind {
        "item" => {
            if let Some(name) = v.get("name").and_then(Value::as_str) {
                let mut got = Got {
                    item: qualify(name),
                    chance: 1.0,
                    low: 1,
                    high: 1,
                    flags: 0,
                };
                count_of(v, &mut got);
                out.push(got);
            }
        }
        // A tag's items are expanded on the client, which knows the tags.
        "tag" => {
            if let Some(name) = v.get("name").or_else(|| v.get("items")).and_then(Value::as_str) {
                let mut got = Got {
                    item: format!("#{}", qualify(name.trim_start_matches('#'))),
                    chance: 1.0,
                    low: 1,
                    high: 1,
                    flags: 0,
                };
                count_of(v, &mut got);
                out.push(got);
            }
        }
        "loot_table" if depth < 6 => {
            let nested = v.get("value").or_else(|| v.get("name"));
            let table = match nested {
                Some(Value::String(id)) => tables.get(&qualify(id)),
                other => other,
            };
            if let Some(table) = table {
                out.extend(table_items(table, tables, tool, depth + 1));
            }
        }
        "group" => {
            for c in children {
                entry(c, tables, tool, depth + 1, out);
            }
        }
        "sequence" => {
            for c in children {
                if !entry(c, tables, tool, depth + 1, out) {
                    break;
                }
            }
        }
        "alternatives" => {
            for c in children {
                let open = conditions(c, tool).flags & (MAYBE | STATE) != 0;
                if entry(c, tables, tool, depth + 1, out) && !open {
                    break;
                }
            }
        }
        _ => {}
    }
    for got in &mut out[start..] {
        got.chance *= test.chance;
        got.flags |= test.flags & !STATE;
    }
    true
}

/// Everything a table can give and its chance per roll of the whole table.
pub(crate) fn table_items(table: &Value, tables: &HashMap<String, Value>, tool: Tool, depth: u32) -> Vec<Got> {
    let mut merged: BTreeMap<String, Got> = BTreeMap::new();
    for pool in table.get("pools").and_then(Value::as_array).into_iter().flatten() {
        let test = conditions(pool, tool);
        if !test.pass {
            continue;
        }
        let rolls = pool.get("rolls").map_or(1.0, average);
        let mut picks: Vec<(f64, Vec<Got>)> = Vec::new();
        let mut total = 0.0;
        for e in pool.get("entries").and_then(Value::as_array).into_iter().flatten() {
            let mut got = Vec::new();
            if entry(e, tables, tool, depth, &mut got) {
                let weight = e.get("weight").and_then(Value::as_f64).unwrap_or(1.0);
                total += weight;
                picks.push((weight, got));
            }
        }
        if total <= 0.0 {
            continue;
        }
        let mut per_roll: BTreeMap<String, Got> = BTreeMap::new();
        for (weight, got) in picks {
            for g in got {
                let p = g.chance * weight / total;
                let e = per_roll.entry(g.item.clone()).or_insert(Got {
                    chance: 0.0,
                    ..g.clone()
                });
                e.chance += p;
                e.low = e.low.min(g.low);
                e.high = e.high.max(g.high);
                e.flags |= g.flags;
            }
        }
        for (id, mut g) in per_roll {
            // The chance counts the pool's rolls; the count stays one stack's, as a chest shows it (a ruined
            // portal's 4-8 rolls are not 8 golden swords in one slot).
            let chance = (1.0 - (1.0 - g.chance.min(1.0)).powf(rolls)) * test.chance;
            g.flags |= test.flags & !STATE;
            count_of(pool, &mut g);
            let m = merged.entry(id).or_insert(Got {
                chance: 0.0,
                low: 0,
                high: 0,
                ..g.clone()
            });
            m.chance = 1.0 - (1.0 - m.chance) * (1.0 - chance);
            m.low = if m.high == 0 { g.low } else { m.low.min(g.low) };
            m.high = m.high.saturating_add(g.high);
            m.flags |= g.flags;
        }
    }
    merged.into_values().collect()
}

pub(crate) fn qualify(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// Indexes every loot table: what each block, mob, chest and other source drops.
pub(crate) fn loot(tables: &HashMap<String, Value>, index: &mut Index) {
    let mut ids: Vec<&String> = tables.keys().collect();
    ids.sort();
    let mut add = |item: String, drop: Drop| index.drops.entry(item).or_default().push(drop);
    for id in ids {
        let Some(table) = tables.get(id) else { continue };
        let Some((ns, path)) = id.split_once(':') else { continue };
        let (top, rest) = path.split_once('/').unwrap_or((path, ""));
        match top {
            "blocks" => {
                if rest.contains('/') {
                    continue;
                }
                let hand = table_items(table, tables, Tool::Hand, 0);
                let block = format!("{ns}:{rest}");
                for g in &hand {
                    add(
                        g.item.clone(),
                        Drop {
                            source: Source::Block(block.clone()),
                            chance: g.chance,
                            low: g.low,
                            high: g.high,
                            flags: g.flags,
                        },
                    );
                }
                for (tool, flag) in [(Tool::Silk, SILK), (Tool::Shears, SHEARS)] {
                    for g in table_items(table, tables, tool, 0) {
                        if !hand.iter().any(|h| h.item == g.item) {
                            add(
                                g.item.clone(),
                                Drop {
                                    source: Source::Block(block.clone()),
                                    chance: g.chance,
                                    low: g.low,
                                    high: g.high,
                                    flags: g.flags | flag,
                                },
                            );
                        }
                    }
                }
            }
            "entities" => {
                let mob = rest.split('/').next().unwrap_or(rest);
                let source = Source::Mob(format!("{ns}:{mob}"));
                for g in table_items(table, tables, Tool::Hand, 0) {
                    add(
                        g.item.clone(),
                        Drop {
                            source: source.clone(),
                            chance: g.chance,
                            low: g.low,
                            high: g.high,
                            flags: g.flags,
                        },
                    );
                }
            }
            "equipment" | "shearing_block" => {}
            _ => {
                let group = match top {
                    "chests" | "pots" | "dispensers" | "spawners" => Group::Chest,
                    "archaeology" => Group::Archaeology,
                    "shearing" => Group::Shearing,
                    _ if path.starts_with("gameplay/fishing") => Group::Fishing,
                    _ if path == "gameplay/piglin_bartering" => Group::Barter,
                    _ => Group::Other,
                };
                for g in table_items(table, tables, Tool::Hand, 0) {
                    add(
                        g.item.clone(),
                        Drop {
                            source: Source::Table(group, id.clone()),
                            chance: g.chance,
                            low: g.low,
                            high: g.high,
                            flags: g.flags,
                        },
                    );
                }
            }
        }
    }
    // Each source once per item: a mob's table and its variants' say the same.
    for list in index.drops.values_mut() {
        let mut kept: Vec<Drop> = Vec::new();
        for d in list.drain(..) {
            match kept.iter().position(|k| k.source == d.source) {
                Some(i) => {
                    if d.chance > kept[i].chance {
                        kept[i] = d;
                    }
                }
                None => kept.push(d),
            }
        }
        *list = kept;
    }
}
