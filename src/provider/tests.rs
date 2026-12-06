//! The pure parts of the category files: paths, maps, fluids, sprites.

use super::*;
use mod_api::serde_json::json;

/// A cutting board's tool: a tag stays as it is; a tool action becomes the ingredient the file maps it to.
#[test]
fn a_slot_map_turns_a_word_into_an_ingredient() {
    let slot = json!({"path": "tool", "map_key": "action", "map": {"axe_dig": "#minecraft:axes"}});
    let action = json!({"fabric:type": "gourmets_kitchen:tool_action", "action": "axe_dig"});
    assert_eq!(mapped(&slot, &action), Some(json!("#minecraft:axes")));
    assert_eq!(mapped(&slot, &json!("#c:tools/knives")), None);
    assert_eq!(mapped(&slot, &json!({"action": "hoe_till"})), None);
    // No `map_key`: the value itself is the word.
    let plain = json!({"map": {"axe": "#minecraft:axes"}});
    assert_eq!(mapped(&plain, &json!("axe")), Some(json!("#minecraft:axes")));
    assert_eq!(mapped(&json!({}), &json!("axe")), None);
}

/// A fluid's amount is `amount`, else `count` (a kettle's brewing recipe), else a bucket.
#[test]
fn a_fluid_reads_amount_or_count() {
    assert_eq!(
        fluid(&json!({"fluid": "gourmets_respite:green_tea", "count": 250})),
        Some(("gourmets_respite:green_tea".to_owned(), 250))
    );
    assert_eq!(
        fluid(&json!({"id": "water", "amount": 500})),
        Some(("minecraft:water".to_owned(), 500))
    );
    assert_eq!(
        fluid(&json!("minecraft:lava")),
        Some(("minecraft:lava".to_owned(), 1000))
    );
}

#[test]
fn sprites_need_a_name_and_four_numbers() {
    let list = json!([
        {"sprite": "gourmets_kitchen:gui/cooking_pot", "uv": [176, 0, 17, 15], "x": 18, "y": 39},
        {"sprite": "bad", "uv": [1, 2, 3]},
        {"uv": [0, 0, 1, 1]}
    ]);
    assert_eq!(
        sprites(&list),
        vec![(
            "gourmets_kitchen:gui/cooking_pot".to_owned(),
            [176.0, 0.0, 17.0, 15.0],
            [18.0, 39.0]
        )]
    );
    assert!(sprites(&Value::Null).is_empty());
}

#[test]
fn paths_pick_fields_elements_and_spreads() {
    let r = json!({"result": [{"id": "a"}, {"id": "b", "chance": 0.5}], "tool": "#c:tools/knives"});
    assert_eq!(pick(&r, "result").len(), 1);
    assert_eq!(pick(&r, "result[*]").len(), 2);
    assert_eq!(pick(&r, "result[1].chance"), vec![&json!(0.5)]);
    assert!(pick(&r, "container").is_empty());
}
