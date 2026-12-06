//! R, U and A: the key mappings, what they act on, and the keys over JEI's screens.

use super::*;

/// The bound key of one of our mappings (`key.keyboard.r` by default for `show_recipe`).
pub(crate) fn bound(host: &dyn ClientHost, name: &str, default: &str) -> String {
    mod_key(host, ID, name).unwrap_or_else(|| default.to_owned())
}

/// The key `owner`'s mapping `id` is bound to now; None when no such mapping is registered.
pub(crate) fn mod_key(host: &dyn ClientHost, owner: &str, id: &str) -> Option<String> {
    host.mod_key(owner, id).map(|(key, _)| key)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum KeyAct {
    Recipes,
    Uses,
    Bookmark,
}

pub(crate) fn key_act(host: &dyn ClientHost, key: &str) -> Option<KeyAct> {
    if key == bound(host, "show_recipe", "key.keyboard.r") {
        Some(KeyAct::Recipes)
    } else if key == bound(host, "show_uses", "key.keyboard.u") {
        Some(KeyAct::Uses)
    } else if key == bound(host, "bookmark", "key.keyboard.a") {
        Some(KeyAct::Bookmark)
    } else {
        None
    }
}

/// The focus of the creative screen's slot under the pointer: its stack's subtype when the item has one registered,
/// else its item.
pub(crate) fn creative_focus(host: &dyn ClientHost, j: &state::Jei, at: [f32; 2]) -> Option<Focus> {
    if let Some(menu) = host.local_player().and_then(|p| p.container_menu(host))
        && let Some(boxes) = menu.slot_boxes(host)
        && let Some(index) = boxes.iter().position(|b| b.is_some_and(|r| state::inside(r, at)))
        && let Some(Some(stack)) = menu.slot(host, index)
    {
        let item = stack.item();
        if let Some(component) = j.subtypes.get(&item)
            && let Some(Tag::String(value)) = stack
                .components()
                .and_then(|c| c.as_nbt().get(&component.as_str().into()).cloned())
        {
            let value = mod_api::serde_json::Value::String(value.to_string_lossy()).to_string();
            return Some(Focus::Sub(item, component.clone(), value));
        }
        return Some(Focus::Item(item));
    }
    // The creative screen gives the hovered item without its components. Its inventory tab shows the player's own
    // stacks: when every stack of that item there has the same subtype, that is the one under the pointer.
    let item = host.screen_hovered_item()?;
    if let Some(component) = j.subtypes.get(&item) {
        let values: std::collections::BTreeSet<String> = host
            .local_player()
            .and_then(|p| {
                let stacks = p.inventory(host)?;
                Some(
                    stacks
                        .iter()
                        .take(36)
                        .filter(|s| s.item() == item)
                        .filter_map(|s| {
                            match s
                                .components()
                                .and_then(|c| c.as_nbt().get(&component.as_str().into()).cloned())
                            {
                                Some(Tag::String(v)) => {
                                    Some(mod_api::serde_json::Value::String(v.to_string_lossy()).to_string())
                                }
                                _ => None,
                            }
                        })
                        .collect(),
                )
            })
            .unwrap_or_default();
        if values.len() == 1 {
            return Some(Focus::Sub(item, component.clone(), values.into_iter().next()?));
        }
    }
    Some(Focus::Item(item))
}

pub(crate) fn act_on(jei: &mut state::Jei, act: KeyAct, focus: Focus) {
    match (act, focus) {
        (KeyAct::Recipes, f) => {
            jei.open(f, false);
        }
        (KeyAct::Uses, f) => {
            jei.open(f, true);
        }
        (KeyAct::Bookmark, Focus::Item(item) | Focus::Sub(item, _, _)) => jei.toggle_bookmark(item),
        _ => {}
    }
}

pub(crate) fn key_pressed(host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
    if overlay_screen(event.screen.id) {
        return Flow::Continue;
    }
    let act = key_act(host, event.key);
    let at = event.screen.mouse;
    // Ctrl+V into the search box: the clipboard, read before JEI's state is locked.
    let paste = if event.key == "key.keyboard.v" && host.modifiers().control() {
        host.clipboard_text()
    } else {
        None
    };
    with(|j| {
        let ctrl = host.modifiers().control();
        // Ctrl+O shows or hides JEI's item list, as Java JEI's "Toggle Item List Overlay" (saved with the options).
        if ctrl && !j.search_focus && event.key == "key.keyboard.o" {
            j.hide_list = !j.hide_list;
            j.actions.push(Action::SaveOptions);
            return Flow::Cancel;
        }
        if let Some(text) = paste.filter(|_| j.search_focus) {
            // Pasting over a Ctrl+A selection replaces it.
            let mut s = if std::mem::take(&mut j.search_all) {
                String::new()
            } else {
                j.search.clone()
            };
            s.extend(text.chars().filter(|c| !c.is_control()));
            j.set_search(s.chars().take(128).collect());
            return Flow::Cancel;
        }
        if ctrl && j.search_focus {
            match event.key {
                // Ctrl+A selects the whole text: the next key replaces it.
                "key.keyboard.a" => {
                    j.search_all = !j.search.is_empty();
                    return Flow::Cancel;
                }
                // Ctrl+C copies the search text, Ctrl+X cuts it (the box has one selection: all of it).
                "key.keyboard.c" | "key.keyboard.x" => {
                    if !j.search.is_empty() {
                        host.set_clipboard_text(&j.search);
                        if event.key == "key.keyboard.x" {
                            j.search_all = false;
                            j.set_search(String::new());
                        }
                    }
                    return Flow::Cancel;
                }
                _ => {}
            }
        }
        // Ctrl+C over an item (the list, a recipe slot, a bookmark): its name to the clipboard.
        if ctrl && !j.search_focus && event.key == "key.keyboard.c" {
            let stack = match j.target_at(at) {
                Some(state::Target::Stack(k)) => Some(ItemStack::of(k)),
                Some(state::Target::Sub(k, c)) => Some(api::stack_with(k, 1, &c).unwrap_or_else(|| ItemStack::of(k))),
                Some(state::Target::Bookmark(i)) => j.bookmarks.get(i).map(|k| ItemStack::of(*k)),
                _ => None,
            };
            if let Some(stack) = stack {
                // The name as the item's tooltip shows it ("Potion of Swiftness"), else its id.
                let lines = ItemResource::of(&stack).tooltip(host, false, false).unwrap_or_default();
                let name = lines.into_iter().find_map(|e| match e {
                    TooltipElement::Text(t, _) => host.text_string(&t).ok(),
                    _ => None,
                });
                let name = name
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| stack.item().id(host).to_string());
                host.set_clipboard_text(&name);
                return Flow::Cancel;
            }
        }
        // A Ctrl+A selection: Backspace clears it all; anything else drops the selection first.
        if j.search_focus && std::mem::take(&mut j.search_all) && event.key == "key.keyboard.backspace" {
            j.set_search(String::new());
            return Flow::Cancel;
        }
        // The list's search box has the keyboard while it has focus.
        if list::key(j, event.key) {
            return Flow::Cancel;
        }
        let over = window::hovered_focus(j, at)
            .or_else(|| window::hovered_fluid(j, at).map(Focus::Fluid))
            .or_else(|| match j.target_at(at) {
                Some(state::Target::Bookmark(i)) => j.bookmark_focus(i),
                _ => None,
            });
        if j.window.is_none() {
            // Keys over the bookmark bar and the item list.
            let listed = match j.target_at(at) {
                Some(state::Target::Stack(item)) => Some(Focus::Item(item)),
                Some(state::Target::Sub(item, components)) => Some(j.focus_of(item, &components)),
                _ => None,
            }
            .filter(|_| j.list.as_ref().is_some_and(|l| state::inside(l.rect, at)));
            let bar = over.filter(|_| j.bar_rect.is_some_and(|r| state::inside(r, at)));
            if let Some(f) = listed.or(bar)
                && let Some(act) = act
            {
                act_on(j, act, f);
                return Flow::Cancel;
            }
            // The screen's slot under the pointer (any screen with slots), its components (a subtype) included.
            if let Some(f) = creative_focus(host, j, at)
                && let Some(act) = act
            {
                act_on(j, act, f);
                return Flow::Cancel;
            }
            return Flow::Continue;
        }
        match event.key {
            "key.keyboard.escape" => j.close(),
            "key.keyboard.backspace" => {
                j.window = j.history.pop();
            }
            _ => {
                // The bookmark key over a recipe's arrow or "+": a recipe bookmark (Java JEI's recipe bookmarks).
                let card = match j.target_at(at) {
                    Some(state::Target::Card(i)) => j.recipe_bookmark_of(i),
                    Some(state::Target::Plus(_, recipe, _)) => j
                        .cards
                        .iter()
                        .position(|c| c.recipe == recipe)
                        .and_then(|i| j.recipe_bookmark_of(i)),
                    _ => None,
                };
                if let (Some(KeyAct::Bookmark), Some((item, recipe))) = (act, card) {
                    j.toggle_bookmark_of(item, &recipe);
                } else if let (Some(act), Some(f)) = (act, over.clone()) {
                    act_on(j, act, f);
                }
            }
        }
        Flow::Cancel
    })
}
