//! The index: the list's entries, the categories and the cards, made again on each change signal.

use super::*;

/// What the panel leaves out: the Operator Utilities tab's items and the items no creative tab shows.
pub(crate) const TECHNICAL: [&str; 14] = [
    "minecraft:command_block",
    "minecraft:chain_command_block",
    "minecraft:repeating_command_block",
    "minecraft:command_block_minecart",
    "minecraft:jigsaw",
    "minecraft:structure_block",
    "minecraft:structure_void",
    "minecraft:barrier",
    "minecraft:light",
    "minecraft:debug_stick",
    "minecraft:test_block",
    "minecraft:test_instance_block",
    "minecraft:knowledge_book",
    "minecraft:petrified_oak_slab",
];

/// Whether a card has something to show, as JEI lists no recipe it can't draw: some slot or fluid filled, its inputs
/// (when it has any) not all empty, nor its outputs, and a mob's card with at least one drop. A recipe whose items
/// no client knows (a special recipe with no ingredients, a result from a missing mod) is left out.
pub(crate) fn shows_something(card: &view::Card) -> bool {
    use view::Role;
    let has = |role: Role| card.slots.iter().any(|s| s.role == role);
    let filled = |role: Role| card.slots.iter().any(|s| s.role == role && !s.stacks.is_empty());
    if card.wells.iter().any(|w| !w.fluid.is_empty() && w.amount > 0) {
        return true;
    }
    if !card.slots.iter().any(|s| !s.stacks.is_empty()) {
        return false;
    }
    let input_ok = !has(Role::Input) || filled(Role::Input);
    let output_ok = !has(Role::Output) || filled(Role::Output);
    input_ok && output_ok && (card.entity.is_none() || filled(Role::Output))
}

/// Makes the index again when the providers' files or the server's recipes changed.
pub(crate) fn ensure_index(host: &mut dyn ClientHost, millis: u64) {
    let version = provider::VERSION.load(std::sync::atomic::Ordering::SeqCst)
        + (api::with(|r| r.version) << 32)
        + (sources::client::VERSION.load(std::sync::atomic::Ordering::SeqCst) << 48);
    // As Java JEI (`JeiStarter` once the server's recipes and tags are in): the index is made once the server's
    // recipes arrived (`recipes_received`), or when a container screen first needs the list without them, and made
    // again only on a change signal: a provider/API/sources version, `recipes_received` (join, `/reload`), `CHANGES`
    // (a creative catalog built, tags reloaded). No timers, and nothing on the frame path reads the recipes: an
    // idle frame is a few atomic loads and locks. (Counting every type's recipes on each check cost 40-110 ms on
    // Dev ba1f24e with ten mods; run every frame before 0.5.7, it took the game to 16 FPS.)
    // The first index waits for the server's sources index too (it comes a moment after the recipes): built on the
    // recipes alone and again for the sources, a join cost two ~100 ms hitches. A container screen that needs the
    // list before both arrived gets it at once.
    let quick = (
        version,
        with(|j| j.received),
        CHANGES.load(std::sync::atomic::Ordering::Relaxed),
    );
    let sources_in = sources::client::has_index();
    let mut reason = String::new();
    let skip = with(|j| {
        let ready = (j.received > 0 && sources_in) || j.wants_index;
        let skip = !ready || (j.built.is_some() && j.index_quick == Some(quick));
        if !skip {
            reason = match j.index_quick {
                None => "first".to_owned(),
                Some(old) if j.built.is_none() => format!("new world {old:?}"),
                Some(old) => {
                    let what = [
                        (old.0 != quick.0, "versions"),
                        (old.1 != quick.1, "recipes received"),
                        (old.2 != quick.2, "catalog or tags"),
                    ];
                    what.iter()
                        .filter(|(c, _)| *c)
                        .map(|(_, w)| *w)
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            };
            j.index_quick = Some(quick);
            j.index_checked = millis;
        }
        skip
    });
    if skip {
        return;
    }
    let started = std::time::Instant::now();
    let received = with(|j| j.received);
    let built = with(|j| j.built);
    if built == Some((version, received)) {
        return;
    }
    let keys = host.item_keys();
    let ids: std::collections::HashMap<String, ItemKey> = keys
        .iter()
        .map(|k| (k.id(host), *k))
        .filter(|(id, _)| !id.is_empty())
        .collect();
    // Horizon has no creative tabs: the panel lists every item but the Operator Utilities tab's items and the items
    // no tab shows (`TECHNICAL`), by mod and kind (`order`).
    // Items of the tag `c:hidden_from_recipe_viewers` are not listed (a mod's operator items): not in edit mode either.
    let hidden = crate::item_tags::hidden(host);
    let items: Vec<ItemKey> = keys
        .into_iter()
        .filter(|k| {
            let id = k.id(host);
            id != "minecraft:air" && !TECHNICAL.contains(&id.as_str()) && !hidden.contains(k)
        })
        .collect();
    let items = order::list_order(host, items);
    let fuels: Vec<ItemKey> = items
        .iter()
        .copied()
        .filter(|k| host.item_burn_time(*k).unwrap_or(0) > 0)
        .collect();
    // The panel's entries: potions and enchanted books as one stack per potion and per enchantment level.
    let entries = subtypes::entries(host, &items);
    // Other mods' extra stacks (`api::register_extra_stacks`: AE2's facades), after their anchor items.
    let mut extra_names: std::collections::HashMap<(ItemKey, String), String> = std::collections::HashMap::new();
    let groups: Vec<api::ExtraGroup<ItemKey>> = api::extras(host)
        .into_iter()
        .map(|(after, list)| {
            let stacks = list
                .into_iter()
                .filter_map(|e| {
                    let k = *ids.get(&e.item)?;
                    if !e.name.is_empty() {
                        extra_names.insert((k, e.components.clone()), e.name.to_lowercase());
                    }
                    Some((k, e.components))
                })
                .collect();
            (ids.get(&after).copied(), stacks)
        })
        .collect();
    let extra_counts = (groups.len(), groups.iter().map(|(_, s)| s.len()).sum::<usize>());
    let entries = api::place_extras(entries, groups);
    let potions = subtypes::potions(host);
    let cx = vanilla::Ctx {
        host,
        ids: &ids,
        fuels: &fuels,
        potions: &potions,
    };
    let mut categories = vanilla::categories(&cx);
    let mut cards = vanilla::cards(&cx);
    provider::add(&cx, &mut categories, &mut cards);
    provider::add_api(&cx, &mut categories, &mut cards);
    sources::client::add(&cx, &mut categories, &mut cards);
    cards.retain(shows_something);
    // A category nothing fills is left out of the tabs (it has no cards to show).
    let subtypes: std::collections::HashMap<ItemKey, String> = api::with(|r| r.subtypes.clone())
        .into_iter()
        .filter_map(|(i, c)| ids.get(&i).map(|k| (*k, c)))
        .collect();
    with(|j| {
        j.subtypes = subtypes;
        j.ids = ids;
        if j.items != entries || j.extra_names != extra_names {
            j.names.clear();
        }
        j.items = entries;
        j.extra_names = extra_names;
        j.extra_counts = extra_counts;
        let old = std::mem::replace(&mut j.categories, categories);
        j.cards = cards;
        j.built = Some((version, received));
        // jeiA: the open window stays, found again in the new index (it used to close).
        j.reopen_after_rebuild(&old);
        j.actions.push(Action::Panel);
    });
    eprintln!("[jei] index rebuilt in {} ms ({reason})", started.elapsed().as_millis());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{Card, Role, Well};

    /// A recipe whose items no client knows is left out; a fluid alone is something to show.
    #[test]
    fn cards_with_nothing_to_show_are_left_out() {
        assert!(!shows_something(&Card::new(0, [100.0, 40.0], "empty")));
        let mut unresolved = Card::new(0, [100.0, 40.0], "minecraft:special");
        unresolved.slot([0.0, 0.0], Role::Input, Vec::new());
        unresolved.slot([40.0, 0.0], Role::Output, Vec::new());
        assert!(!shows_something(&unresolved));
        let mut fluid = Card::new(0, [100.0, 40.0], "melting");
        fluid.slot([0.0, 0.0], Role::Input, Vec::new());
        fluid.wells.push(Well {
            rect: [40.0, 0.0, 16.0, 40.0],
            role: Role::Output,
            fluid: "minecraft:lava".into(),
            amount: 1000,
            capacity: 1000,
            bare: false,
            overlay: None,
        });
        assert!(shows_something(&fluid));
    }
}
