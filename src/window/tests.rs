//! The window's card cycling and stepping.

use super::*;

fn k(n: u32) -> ItemKey {
    mod_api::__private::parts_installation::item_key(n)
}

fn list(ns: &[u32]) -> Vec<(ItemKey, u32)> {
    ns.iter().map(|n| (k(*n), 1)).collect()
}

/// Unheld, a slot cycles once a second; a pick it holds wins over the cycle.
#[test]
fn a_pick_wins_over_the_cycle() {
    let rubbers = list(&[1, 2, 3]);
    assert_eq!(shown_index(&rubbers, &[], 0, &[]), Some(0));
    assert_eq!(shown_index(&rubbers, &[], 2_500, &[]), Some(2));
    assert_eq!(shown_index(&[], &[], 0, &[]), None);
    assert_eq!(shown_index(&rubbers, &[], 0, &[(k(3), String::new())]), Some(2));
    // A pick the slot can't hold leaves it cycling.
    assert_eq!(shown_index(&rubbers, &[], 1_000, &[(k(9), String::new())]), Some(1));
}

/// The wheel steps both ways round the list, and slots holding the same tag show the same choice.
#[test]
fn stepping_links_the_recipes_slots() {
    let rubbers = list(&[1, 2, 3]);
    let sticks = list(&[7]);
    let mut picks = Vec::new();
    step(&mut picks, &rubbers, &[], 0, 1);
    assert_eq!(picks, vec![(k(2), String::new())]);
    // Every rubber slot of the recipe shows mod B's rubber now; the stick slot is left alone.
    assert_eq!(shown_index(&rubbers, &[], 0, &picks), Some(1));
    assert_eq!(shown_index(&rubbers, &[], 5_000, &picks), Some(1));
    assert_eq!(shown_index(&sticks, &[], 0, &picks), Some(0));
    // Back past the first goes round to the last; the old rubber pick gives way.
    step(&mut picks, &rubbers, &[], 0, -1);
    assert_eq!(picks, vec![(k(3), String::new())]);
    // A slot with one stack has nothing to step.
    step(&mut picks, &sticks, &[], 0, 1);
    assert_eq!(picks, vec![(k(3), String::new())]);
    // Another list's pick stays beside it.
    let ingots = list(&[4, 5]);
    step(&mut picks, &ingots, &[], 0, 1);
    assert_eq!(picks, vec![(k(3), String::new()), (k(5), String::new())]);
    assert_eq!(shown_index(&rubbers, &[], 0, &picks), Some(2));
    assert_eq!(shown_index(&ingots, &[], 0, &picks), Some(1));
}

/// Stacks of one item told apart by components (potions) step one by one.
#[test]
fn subtypes_step_by_their_components() {
    let potions = list(&[6, 6, 6]);
    let comps: Vec<String> = ["{\"p\":\"a\"}", "{\"p\":\"b\"}", "{\"p\":\"c\"}"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let mut picks = Vec::new();
    step(&mut picks, &potions, &comps, 0, 1);
    assert_eq!(shown_index(&potions, &comps, 0, &picks), Some(1));
    step(&mut picks, &potions, &comps, 1, 1);
    assert_eq!(shown_index(&potions, &comps, 0, &picks), Some(2));
    assert_eq!(picks.len(), 1);
}
