//! World generation: where each ore and natural block generates, by dimension, biome and height.

use super::*;

/// A block id a generator's JSON names, without what only tests for blocks.
pub(crate) fn walk_blocks(
    v: &Value,
    maps: &[&HashMap<String, Value>],
    seen: &mut HashSet<String>,
    out: &mut BTreeSet<String>,
    depth: u32,
) {
    const TESTS: [&str; 15] = [
        "predicate",
        "target",
        "replaceable",
        "can_place_on",
        "can_grow_through",
        "can_replace",
        "placement",
        "biome",
        "tag",
        "if_true",
        "cannot_replace",
        "invalid_blocks",
        "valid_base_block",
        "replaceable_blocks",
        "density",
    ];
    if depth > 64 {
        return;
    }
    match v {
        Value::String(s) => {
            if !s.contains(':') || s.starts_with('#') {
                return;
            }
            let mut followed = false;
            for (i, map) in maps.iter().enumerate() {
                if let Some(next) = map.get(s) {
                    followed = true;
                    if seen.insert(format!("{i} {s}")) {
                        walk_blocks(next, maps, seen, out, depth + 1);
                    }
                }
            }
            if !followed {
                out.insert(s.clone());
            }
        }
        Value::Array(a) => a.iter().for_each(|x| walk_blocks(x, maps, seen, out, depth + 1)),
        Value::Object(o) => {
            if o.contains_key("predicate_type") {
                return;
            }
            // A block state names its block in `Name`.
            if let Some(Value::String(name)) = o.get("Name") {
                out.insert(name.clone());
                return;
            }
            for (k, x) in o {
                if k != "type" && !TESTS.contains(&k.as_str()) {
                    walk_blocks(x, maps, seen, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// A biome tag's biomes, nested tags expanded.
pub(crate) fn tag_biomes(tags: &HashMap<String, Value>, id: &str, depth: u32, out: &mut BTreeSet<String>) {
    if depth > 8 {
        return;
    }
    let Some(tag) = tags.get(id) else { return };
    for v in tag.get("values").and_then(Value::as_array).into_iter().flatten() {
        let name = v.as_str().or_else(|| v.get("id").and_then(Value::as_str)).unwrap_or("");
        if let Some(inner) = name.strip_prefix('#') {
            tag_biomes(tags, &qualify(inner), depth + 1, out);
        } else if !name.is_empty() {
            out.insert(qualify(name));
        }
    }
}

/// A block state's name, as a feature's target writes it (`{"Name": ...}` or a bare id).
pub(crate) fn state_name(v: &Value) -> Option<String> {
    v.get("Name")
        .and_then(Value::as_str)
        .or_else(|| v.as_str())
        .map(qualify)
}

/// Indexes world generation: where each ore and other feature is placed, what the terrain is made of, what
/// structures hold and where mobs spawn.
pub(crate) fn worldgen(data: &Data, index: &mut Index) {
    let mut dims: [BTreeSet<String>; 3] = Default::default();
    for (d, tag) in ["minecraft:is_overworld", "minecraft:is_nether", "minecraft:is_end"]
        .iter()
        .enumerate()
    {
        tag_biomes(&data.biome_tags, tag, 0, &mut dims[d]);
        dims[d].retain(|b| data.biomes.contains_key(b));
    }
    for (i, d) in dims.iter().enumerate() {
        index.biome_counts[i] = d.len();
    }
    for (d, list) in dims.iter().enumerate() {
        for biome in list {
            let Some(b) = data.biomes.get(biome) else { continue };
            let spawns = b
                .get("attributes")
                .and_then(|a| a.get("minecraft:gameplay/natural_mob_spawns"))
                .and_then(|s| s.get("argument").or(Some(s)))
                .and_then(|a| a.get("spawns_by_category"))
                .or_else(|| b.get("spawners"))
                .and_then(Value::as_object);
            let Some(by_category) = spawns else { continue };
            for (category, list) in by_category {
                for mob in list
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|s| s.get("type")?.as_str())
                {
                    let e = index
                        .spawns
                        .entry(qualify(mob))
                        .or_insert_with(|| (category.clone(), Default::default()));
                    e.1[d].insert(biome.clone());
                }
            }
        }
    }
    // Structures' own spawns.
    for (id, def) in &data.structure_defs {
        let Some(overrides) = def.get("spawn_overrides").and_then(Value::as_object) else {
            continue;
        };
        let name = super::super::math::title_case(
            id.split_once(':')
                .map_or(id.as_str(), |p| p.1)
                .replace('/', " ")
                .as_str(),
        );
        for o in overrides.values() {
            for mob in o
                .get("spawns")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|s| s.get("type")?.as_str())
            {
                index
                    .structure_spawns
                    .entry(qualify(mob))
                    .or_default()
                    .insert(name.clone());
            }
        }
    }
    // Ore: (block, dimension, the biomes when not all) to the blocks per chunk at each Y.
    type OreKey = (String, usize, Option<Vec<String>>);
    let mut ore_density: BTreeMap<OreKey, Vec<f64>> = BTreeMap::new();
    // Each placed feature's biomes in each dimension.
    let mut feature_biomes: BTreeMap<String, [BTreeSet<String>; 3]> = BTreeMap::new();
    for (d, list) in dims.iter().enumerate() {
        for biome in list {
            let Some(b) = data.biomes.get(biome) else { continue };
            for step in b.get("features").and_then(Value::as_array).into_iter().flatten() {
                for f in step.as_array().into_iter().flatten().filter_map(Value::as_str) {
                    feature_biomes.entry(qualify(f)).or_default()[d].insert(biome.clone());
                }
            }
        }
    }
    let maps: [&HashMap<String, Value>; 3] = [&data.placed, &data.features, &data.providers];
    for (id, per_dim) in &feature_biomes {
        let Some(p) = data.placed.get(id) else { continue };
        let mut blocks = BTreeSet::new();
        let mut seen = HashSet::new();
        walk_blocks(p, &maps, &mut seen, &mut blocks, 0);
        for block in blocks {
            let n = index.natural.entry(block).or_default();
            for (d, list) in per_dim.iter().enumerate() {
                if !list.is_empty() {
                    n.biomes.entry(d).or_default().extend(list.iter().cloned());
                }
            }
        }
        let config = match p.get("feature") {
            Some(Value::String(f)) => data.features.get(&qualify(f)),
            other => other,
        };
        let Some(config) = config else { continue };
        let kind = config.get("type").and_then(Value::as_str).unwrap_or("");
        if kind != "minecraft:ore" && kind != "minecraft:scattered_ore" {
            continue;
        }
        let settings = config.get("config").unwrap_or(config);
        let placement = p
            .get("placement")
            .and_then(Value::as_array)
            .map_or(&[][..], |a| a.as_slice());
        let size = settings.get("size").and_then(Value::as_f64).unwrap_or(1.0);
        let targets = settings
            .get("targets")
            .and_then(Value::as_array)
            .map_or(&[][..], |a| a.as_slice());
        let states: Vec<String> = targets
            .iter()
            .filter_map(|t| t.get("state").and_then(state_name))
            .collect();
        let layered = states.iter().any(|s| s.contains("deepslate_")) && states.len() > 1;
        for (d, list) in per_dim.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let world = WORLD[d];
            let shape = height_shape(placement, world);
            let blocks_per_chunk = tries(placement) * vein_blocks(size);
            let scope = (list.len() != dims[d].len()).then(|| list.iter().cloned().collect::<Vec<_>>());
            for state in &states {
                let deep = state.contains("deepslate_");
                let e = ore_density
                    .entry((state.clone(), d, scope.clone()))
                    .or_insert_with(|| vec![0.0; world.1 as usize]);
                for (i, chance) in shape.iter().enumerate().take(e.len()) {
                    let y = world.0 + i as i32;
                    // Stone gives way to deepslate from Y 8 down to Y 0.
                    let stone = (f64::from(y) / 8.0).clamp(0.0, 1.0);
                    let share = if !layered {
                        1.0
                    } else if deep {
                        1.0 - stone
                    } else {
                        stone
                    };
                    e[i] += chance * blocks_per_chunk * share * solid(d, y);
                }
            }
        }
    }
    for ((state, d, scope), density) in ore_density {
        let total: f64 = density.iter().sum();
        if total <= 0.0 {
            continue;
        }
        let world = WORLD[d];
        // The heights holding most of it.
        let Some(peak) = density
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|p| p.0)
        else {
            continue;
        };
        let most = density[peak] * 0.1;
        let Some(first) = density.iter().position(|v| *v > most) else {
            continue;
        };
        let last = density.iter().rposition(|v| *v > most).unwrap_or(first);
        index.ores.entry(state).or_default().push(Ore {
            dimension: d,
            biomes: scope,
            per_chunk: total,
            share: density[first..=last].iter().sum::<f64>() / (256.0 * (last - first + 1) as f64),
            layers: density.iter().map(|v| (*v / 256.0 * 100.0) as f32).collect(),
            low: world.0 + first as i32,
            high: world.0 + last as i32,
            peak: world.0 + peak as i32,
        });
    }
    // Terrain: what each dimension's noise settings and surface rules place.
    let rule_maps: [&HashMap<String, Value>; 1] = [&data.rules];
    for (d, name) in ["minecraft:overworld", "minecraft:nether", "minecraft:end"]
        .into_iter()
        .enumerate()
    {
        let mut blocks = BTreeSet::new();
        if let Some(s) = data.settings.get(name) {
            for key in ["default_block", "default_fluid"] {
                if let Some(b) = s.get(key).and_then(state_name) {
                    blocks.insert(b);
                }
            }
            if let Some(r) = s.get("surface_rule") {
                let mut seen = HashSet::new();
                walk_blocks(r, &rule_maps, &mut seen, &mut blocks, 0);
            }
        }
        if let Some(r) = data.rules.get(name) {
            let mut seen = HashSet::new();
            walk_blocks(r, &rule_maps, &mut seen, &mut blocks, 0);
        }
        for block in blocks {
            index.natural.entry(block).or_default().terrain.insert(d);
        }
    }
    // Structures: each template's palette, named by its folder.
    for (id, palette) in &data.structures {
        let path = id.split_once(':').map_or(id.as_str(), |p| p.1);
        let folder = path.split('/').next().unwrap_or(path);
        let label = super::super::math::title_case(folder);
        for block in palette {
            index
                .natural
                .entry(block.clone())
                .or_default()
                .structures
                .insert(label.clone());
        }
    }
    // Structures the game builds in code, not from templates.
    for (name, blocks) in CODE_STRUCTURES {
        for block in *blocks {
            index
                .natural
                .entry(format!("minecraft:{block}"))
                .or_default()
                .structures
                .insert((*name).to_owned());
        }
    }
    for (block, n) in &mut index.natural {
        if matches!(
            block.as_str(),
            "minecraft:air"
                | "minecraft:cave_air"
                | "minecraft:void_air"
                | "minecraft:jigsaw"
                | "minecraft:structure_void"
                | "minecraft:structure_block"
        ) {
            n.structures.clear();
            n.biomes.clear();
            n.terrain.clear();
        }
    }
    index
        .natural
        .retain(|_, n| !n.structures.is_empty() || !n.biomes.is_empty() || !n.terrain.is_empty());
}
