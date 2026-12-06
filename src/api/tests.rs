//! The API's pure parts: transfers, extra stacks, components.

use super::*;

fn e(k: u32, c: &str) -> (u32, String) {
    (k, c.to_owned())
}

/// Extra stacks go right after their anchor's last entry, in order; no anchor (or none listed) puts them last;
/// a stack already listed isn't listed again.
#[test]
fn extras_follow_their_anchor() {
    let items = vec![e(1, ""), e(2, ""), e(3, "{a}"), e(3, "{b}"), e(4, "")];
    let placed = place_extras(items.clone(), vec![(Some(2), vec![e(9, "{x}"), e(9, "{y}")])]);
    assert_eq!(
        placed,
        vec![
            e(1, ""),
            e(2, ""),
            e(9, "{x}"),
            e(9, "{y}"),
            e(3, "{a}"),
            e(3, "{b}"),
            e(4, "")
        ]
    );
    // After the last of an item's entries (potions, books).
    let placed = place_extras(items.clone(), vec![(Some(3), vec![e(9, "{x}")])]);
    assert_eq!(placed[4], e(9, "{x}"));
    assert_eq!(placed[5], e(4, ""));
    // An anchor not in the list, or none: at the end.
    assert_eq!(
        place_extras(items.clone(), vec![(Some(7), vec![e(9, "{x}")])]).last(),
        Some(&e(9, "{x}"))
    );
    assert_eq!(
        place_extras(items.clone(), vec![(None, vec![e(9, "{x}")])]).last(),
        Some(&e(9, "{x}"))
    );
    // Duplicates of the list and of each other are dropped; two groups keep registration order.
    let placed = place_extras(
        items,
        vec![
            (Some(1), vec![e(3, "{a}"), e(8, ""), e(8, "")]),
            (Some(1), vec![e(7, "")]),
        ],
    );
    assert_eq!(
        placed,
        vec![
            e(1, ""),
            e(7, ""),
            e(8, ""),
            e(2, ""),
            e(3, "{a}"),
            e(3, "{b}"),
            e(4, "")
        ]
    );
}

#[test]
fn screen_transfer_by_category() {
    let active = vec![("minecraft:crafting".to_owned(), 1u8), ("ae2:x".to_owned(), 2u8)];
    assert_eq!(screen_transfer_for(&active, "minecraft:crafting"), Some(1));
    assert_eq!(screen_transfer_for(&active, "minecraft:smelting"), None);
    assert_eq!(screen_transfer_for::<u8>(&[], "minecraft:crafting"), None);
}

#[test]
fn extra_stack_builder() {
    let s = ExtraStack::new("ae2:facade", "{}").name("Cable Facade - Stone");
    assert_eq!(
        (s.item.as_str(), s.components.as_str(), s.name.as_str()),
        ("ae2:facade", "{}", "Cable Facade - Stone")
    );
}

/// A facade in an inventory slot (vanilla's item syntax) and on a recipe card (JSON) give the same value.
#[test]
fn slot_syntax_compounds_compare_with_json() {
    let card = r#"{"minecraft:custom_data":{"item":"minecraft:stone"},"minecraft:item_model":"ae2:hz_facade_stone"}"#;
    let slot = r#"[minecraft:custom_data={item:"minecraft:stone"},minecraft:item_model="ae2:hz_facade_stone"]"#;
    let a = component_value(card, "minecraft:custom_data");
    assert_eq!(a.as_deref(), Some(r#"{"item":"minecraft:stone"}"#));
    assert_eq!(component_value(slot, "minecraft:custom_data"), a);
    assert_eq!(
        snbt_json(r"{n:1b,s:'a\'b',l:[1,2L]}").as_deref(),
        Some(r#"{"l":[1,2],"n":1,"s":"a'b"}"#)
    );
    assert_eq!(snbt_json("plain"), None);
    // The panel's syntax, and back: the same value JEI compares.
    let panel = panel_components(card);
    assert_eq!(
        panel,
        r#"[minecraft:custom_data={item:"minecraft:stone"},minecraft:item_model="ae2:hz_facade_stone"]"#
    );
    assert_eq!(component_value(&panel, "minecraft:custom_data"), a);
    assert_eq!(
        panel_components(r#"{"minecraft:stored_enchantments":{"minecraft:sharpness":5}}"#),
        r#"[minecraft:stored_enchantments={"minecraft:sharpness":5}]"#
    );
    assert_eq!(panel_components(""), "");
    assert_eq!(panel_components("[a=1]"), "[a=1]");
    assert_eq!(panel_components(r#"{"s":"a\"b"}"#), r#"[s="a\"b"]"#);
}
