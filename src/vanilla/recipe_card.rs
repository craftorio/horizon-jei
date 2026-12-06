//! One vanilla recipe as a card: crafting, cooking, stonecutting, smithing and the rest.

use super::*;

pub(crate) const STEP: f32 = 18.0;

/// The components a recipe file's `result` gives its stack, as compact JSON (`{"minecraft:custom_data":{..}}`).
pub(crate) fn result_components(json: &Value) -> Option<String> {
    json["result"]
        .get("components")
        .filter(|c| c.as_object().is_some_and(|o| !o.is_empty()))
        .map(Value::to_string)
}

/// The recipe's serializer, its file's `type` (`minecraft:crafting_shaped`); `kind` is its recipe type.
pub(crate) fn serializer(r: &Recipe) -> &str {
    r.json["type"].as_str().unwrap_or(&r.kind)
}

pub(crate) fn card(cx: &Ctx<'_>, index: usize, category: &str, r: &Recipe) -> Option<Card> {
    let json = &*r.json;
    match category {
        CRAFTING => {
            let mut c = Card::new(index, [116.0, 54.0], &r.id);
            c.arrow = Some([61.0, 19.0]);
            c.transfer = true;
            let result = if r.results.is_empty() {
                cx.result_json(&json["result"])
            } else {
                cx.stack(&r.results[0])
            };
            if serializer(r) == "minecraft:crafting_shaped" {
                let pattern: Vec<&str> = json["pattern"].as_array()?.iter().filter_map(Value::as_str).collect();
                let width = pattern.iter().map(|row| row.chars().count()).max().unwrap_or(0);
                let mut keys: HashMap<char, Vec<(ItemKey, u32)>> = HashMap::new();
                if let Some(map) = json["key"].as_object() {
                    for (k, v) in map {
                        if let Some(ch) = k.chars().next() {
                            keys.insert(ch, cx.ingredient_json(v));
                        }
                    }
                }
                let height = pattern.len();
                for (y, row) in pattern.iter().enumerate() {
                    for (x, ch) in row.chars().enumerate() {
                        let stacks = keys.get(&ch).cloned().unwrap_or_default();
                        let cell = y * width + x;
                        let at = grid_at(crafting_index(cell, width, height));
                        let slot = c.slot(at, Role::Input, stacks);
                        slot.cell = Some(cell as u32);
                    }
                }
            } else if serializer(r) == "minecraft:crafting_transmute" {
                c.shapeless = true;
                c.slot([1.0, 1.0], Role::Input, cx.ingredient_json(&json["input"])).cell = Some(0);
                c.slot([1.0 + STEP, 1.0], Role::Input, cx.ingredient_json(&json["material"]))
                    .cell = Some(1);
            } else if serializer(r) == "minecraft:crafting_shapeless" {
                c.shapeless = true;
                let list: Vec<Vec<(ItemKey, u32)>> = if r.ingredients.is_empty() {
                    json["ingredients"]
                        .as_array()?
                        .iter()
                        .map(|v| cx.ingredient_json(v))
                        .collect()
                } else {
                    r.ingredients.iter().map(|i| cx.ingredient(i)).collect()
                };
                let side = if list.len() <= 1 {
                    1
                } else if list.len() <= 4 {
                    2
                } else {
                    3
                };
                for (i, stacks) in list.into_iter().enumerate().take(9) {
                    c.slot(grid_at(crafting_index(i, side, side)), Role::Input, stacks).cell = Some(i as u32);
                }
            } else {
                // A special recipe (map cloning, banner copying, the decorated pot...): no fixed grid to show.
                return None;
            }
            // JEI draws the whole 3x3 grid: the cells no ingredient fills are empty slots.
            let filled: Vec<[u32; 2]> = c
                .slots
                .iter()
                .map(|s| [((s.at[0] - 1.0) / STEP) as u32, ((s.at[1] - 1.0) / STEP) as u32])
                .collect();
            for y in 0..3u32 {
                for x in 0..3u32 {
                    if !filled.contains(&[x, y]) {
                        c.slot([1.0 + x as f32 * STEP, 1.0 + y as f32 * STEP], Role::Input, Vec::new());
                    }
                }
            }
            let out = c.slot([95.0, 19.0], Role::Output, result);
            out.big = true;
            // A result with components (AE2's facade of one block) is drawn as itself, and R on that stack finds
            // this recipe only (its subtype, `api::register_subtype`).
            out.components = result_components(json).into_iter().collect();
            Some(c)
        }
        "minecraft:smelting" | "minecraft:blasting" | "minecraft:smoking" | "minecraft:campfire_cooking" => {
            let campfire = category == "minecraft:campfire_cooking";
            let mut c = Card::new(index, [82.0, if campfire { 44.0 } else { 54.0 }], &r.id);
            let input = r
                .ingredients
                .first()
                .map(|i| cx.ingredient(i))
                .unwrap_or_else(|| cx.ingredient_json(&json["ingredient"]));
            let result = r
                .results
                .first()
                .map(|s| cx.stack(s))
                .unwrap_or_else(|| cx.result_json(&json["result"]));
            c.slot([1.0, 1.0], Role::Input, input);
            if !campfire {
                c.slot([1.0, 37.0], Role::Other, cx.fuels.iter().map(|k| (*k, 1)).collect());
            }
            c.slot([61.0, 19.0], Role::Output, result);
            c.arrow = Some([24.0, 18.0]);
            let ticks = r.cooking_time.unwrap_or(200);
            // JEI's furnace card: the arrow fills from the left over the cooking time, the flame burns down from
            // the top over 300 ticks (the vanilla furnace's own sprites).
            use crate::api::{AnimStart, Animation};
            c.animations.push(Animation {
                sprite: "container/furnace/burn_progress".into(),
                uv: [0.0, 0.0, 24.0, 16.0],
                at: [24.0, 18.0],
                ticks_per_cycle: ticks.max(1),
                start: AnimStart::Left,
                inverted: false,
            });
            if !campfire {
                c.animations.push(Animation {
                    sprite: "container/furnace/lit_progress".into(),
                    uv: [0.0, 0.0, 14.0, 14.0],
                    at: [2.0, 20.0],
                    ticks_per_cycle: 300,
                    start: AnimStart::Top,
                    inverted: true,
                });
            }
            let xp = r.experience.unwrap_or(0.0);
            // JEI writes the experience over the arrow and the time under it.
            if xp > 0.0 {
                c.texts.push((
                    [24.0, if campfire { 0.0 } else { 6.0 }],
                    format!("{xp} XP"),
                    0xFF80_8080,
                ));
            }
            let secs = format!("{}s", ticks as f32 / 20.0);
            c.texts
                .push(([24.0, if campfire { 36.0 } else { 38.0 }], secs, 0xFF80_8080));
            Some(c)
        }
        "minecraft:stonecutting" => {
            let mut c = Card::new(index, [82.0, 34.0], &r.id);
            let (input, result) = match &r.rule {
                Some(RecipeRule::Stonecutting { input, result }) => (cx.ingredient(input), cx.stack(result)),
                _ => (cx.ingredient_json(&json["ingredient"]), cx.result_json(&json["result"])),
            };
            c.slot([1.0, 9.0], Role::Input, input);
            c.slot([61.0, 9.0], Role::Output, result);
            c.arrow = Some([25.0, 8.0]);
            Some(c)
        }
        "minecraft:smithing" => {
            let mut c = Card::new(index, [108.0, 18.0], &r.id);
            let base = cx.ingredient_json(&json["base"]);
            let addition = cx.ingredient_json(&json["addition"]);
            c.slot([1.0, 1.0], Role::Input, cx.ingredient_json(&json["template"]));
            if serializer(r) == "minecraft:smithing_trim" {
                // The result is the armour piece wearing the trim: the template's pattern in the material's colour.
                // Base, material and result cycle together, one pair a second, as JEI's trim category shows them.
                // 26.3 names the pattern; older data only has the template (`<pattern>_armor_trim_smithing_template`).
                let pattern = json["pattern"]
                    .as_str()
                    .map(qualify)
                    .or_else(|| {
                        json["template"]
                            .as_str()
                            .map(|t| qualify(t.trim_end_matches("_armor_trim_smithing_template")))
                    })
                    .unwrap_or_default();
                let n = base.len().max(addition.len());
                if n == 0 || pattern.is_empty() {
                    return None;
                }
                let pairs: Vec<((ItemKey, u32), (ItemKey, u32))> = (0..n)
                    .map(|i| (base[i % base.len().max(1)], addition[i % addition.len().max(1)]))
                    .collect();
                c.slot([19.0, 1.0], Role::Input, pairs.iter().map(|p| p.0).collect());
                c.slot([37.0, 1.0], Role::Input, pairs.iter().map(|p| p.1).collect());
                let out = c.slot([91.0, 1.0], Role::Output, pairs.iter().map(|p| (p.0.0, 1)).collect());
                out.components = pairs
                    .iter()
                    .map(|(_, (material, _))| trim_json(&pattern, &trim_material(&material.id(cx.host))))
                    .collect();
            } else {
                c.slot([19.0, 1.0], Role::Input, base);
                c.slot([37.0, 1.0], Role::Input, addition);
                c.slot([91.0, 1.0], Role::Output, cx.result_json(&json["result"]));
            }
            c.arrow = Some([61.0, 0.0]);
            Some(c)
        }
        _ => None,
    }
}

/// An id with its namespace (`bolt` is `minecraft:bolt`).
pub(crate) fn qualify(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// The trim material an addition item gives (`provides_trim_material`): vanilla's materials are named after their
/// item (`minecraft:iron_ingot` is `minecraft:iron`, `minecraft:lapis_lazuli` `minecraft:lapis`).
pub(crate) fn trim_material(item: &str) -> String {
    let (ns, path) = item.split_once(':').unwrap_or(("minecraft", item));
    let name = match path {
        "lapis_lazuli" => "lapis",
        p => p
            .trim_end_matches("_ingot")
            .trim_end_matches("_shard")
            .trim_end_matches("_brick"),
    };
    format!("{ns}:{name}")
}

/// The `minecraft:trim` component of a trimmed armour piece, as the result slot's components.
pub(crate) fn trim_json(pattern: &str, material: &str) -> String {
    mod_api::serde_json::json!({ "minecraft:trim": { "pattern": pattern, "material": material } }).to_string()
}

#[cfg(test)]
mod trim_tests {
    use super::*;

    #[test]
    fn trim_materials_are_named_after_their_items() {
        assert_eq!(trim_material("minecraft:iron_ingot"), "minecraft:iron");
        assert_eq!(trim_material("minecraft:lapis_lazuli"), "minecraft:lapis");
        assert_eq!(trim_material("minecraft:amethyst_shard"), "minecraft:amethyst");
        assert_eq!(trim_material("minecraft:resin_brick"), "minecraft:resin");
        assert_eq!(trim_material("minecraft:diamond"), "minecraft:diamond");
        assert_eq!(
            trim_json("minecraft:bolt", "minecraft:iron"),
            r#"{"minecraft:trim":{"material":"minecraft:iron","pattern":"minecraft:bolt"}}"#
        );
    }

    /// A crafting result's components (AE2's facade recipes) as its output slot's.
    #[test]
    fn crafting_result_components() {
        let json: Value = mod_api::serde_json::from_str(
            r#"{"result":{"id":"ae2:facade","count":4,"components":{"minecraft:custom_data":{"item":"minecraft:acacia_log"}}}}"#,
        )
        .unwrap();
        let c = result_components(&json).unwrap();
        assert_eq!(c, r#"{"minecraft:custom_data":{"item":"minecraft:acacia_log"}}"#);
        assert_eq!(
            crate::api::component_value(&c, "minecraft:custom_data").as_deref(),
            Some(r#"{"item":"minecraft:acacia_log"}"#)
        );
        assert_eq!(
            result_components(&mod_api::serde_json::from_str(r#"{"result":{"id":"a:b"}}"#).unwrap()),
            None
        );
        assert_eq!(
            result_components(&mod_api::serde_json::from_str(r#"{"result":{"id":"a:b","components":{}}}"#).unwrap()),
            None
        );
    }
}

/// `CraftingGridHelper.getCraftingIndex`: where input `i` of a `width` x `height` recipe sits in the 3x3 grid. A
/// one-wide recipe takes the middle column, a one-tall one the middle row, a single input the centre; a 2x2 sits
/// top-left.
pub(crate) fn crafting_index(i: usize, width: usize, height: usize) -> usize {
    if width == 1 {
        if height == 3 || height == 2 { i * 3 + 1 } else { 4 }
    } else if height == 1 {
        i + 3
    } else if width == 2 {
        let mut index = i;
        if i > 1 {
            index += 1;
            if i > 3 {
                index += 1;
            }
        }
        index
    } else if height == 2 {
        i + 3
    } else {
        i
    }
}

/// A grid cell's slot position in the crafting card.
pub(crate) fn grid_at(index: usize) -> [f32; 2] {
    [1.0 + (index % 3) as f32 * STEP, 1.0 + (index / 3) as f32 * STEP]
}

#[cfg(test)]
mod crafting_grid_tests {
    use super::crafting_index;

    /// JEI's placements: a single input in the centre, a one-wide pattern in the middle column, a one-tall one in the
    /// middle row, a 2x2 top-left, a full grid as it is.
    #[test]
    fn inputs_sit_where_jei_puts_them() {
        assert_eq!(crafting_index(0, 1, 1), 4);
        assert_eq!([crafting_index(0, 1, 2), crafting_index(1, 1, 2)], [1, 4]);
        assert_eq!([0, 1, 2].map(|i| crafting_index(i, 3, 1)), [3, 4, 5]);
        assert_eq!([0, 1, 2, 3].map(|i| crafting_index(i, 2, 2)), [0, 1, 3, 4]);
        assert_eq!([0, 1, 2, 3, 4, 5].map(|i| crafting_index(i, 3, 2)), [3, 4, 5, 6, 7, 8]);
        assert_eq!(crafting_index(8, 3, 3), 8);
    }
}
