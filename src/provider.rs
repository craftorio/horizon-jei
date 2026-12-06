//! The API other mods use to add recipe categories, catalysts and information pages: files under
//! `assets/<namespace>/jei/`, read by a client reload listener (the fork's `add_client_reload_listeners`), so a mod
//! needs no code and no dependency on this crate. README.md documents the format; in short:
//!
//! - `jei/categories/<name>.json`: a category. `recipe_type` names the recipes it shows (read with
//!   `Host::recipes_of_type`, a mod's own type included); `recipes` adds inline ones. `slots`, `fluids` and `texts`
//!   pick the parts of each recipe's JSON by path (`ingredients[0]`, `result`, `ingredients[*]`). A file naming a
//!   vanilla category (`minecraft:smelting`) with only `catalysts` adds stations to it.
//! - `jei/info/<name>.json`: JEI's Information page for items: `{"items": [..], "text": ["key", ..]}`.

use crate::vanilla::Ctx;
use crate::view::{Card, Category, Role, Well};
use mod_api::serde_json::{self, Value};
use mod_api::*;
use std::sync::{Arc, Mutex};

mod card;
#[cfg(test)]
mod tests;

pub(crate) use card::*;

/// The files as last read: (resource id, JSON). Replaced whole on each resource reload.
pub(crate) static FILES: Mutex<Vec<(String, Value)>> = Mutex::new(Vec::new());
/// Bumped on each reload, so the window's index is made again.
pub(crate) static VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) struct Listener;

impl ClientReloadListener for Listener {
    fn prepare(&self, context: &ClientReloadContext) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let mut files = Vec::new();
        for id in context.list() {
            let Some(bytes) = context.read(id) else { continue };
            match serde_json::from_slice::<Value>(bytes) {
                Ok(v) => files.push((id.to_string(), v)),
                Err(e) => eprintln!("[jei] {id}: not JSON ({e}); skipped"),
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(<dyn ReloadApply>::new(move || {
            *FILES.lock().unwrap_or_else(|e| e.into_inner()) = files;
            VERSION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }))
    }
}

pub(crate) fn listener() -> Arc<Listener> {
    Arc::new(Listener)
}

/// The id a file's category gets when it names none: `<ns>:<name>` from `<ns>:categories/<name>`.
fn file_name(id: &str) -> String {
    let (ns, path) = id.split_once(':').unwrap_or(("minecraft", id));
    format!("{ns}:{}", path.rsplit('/').next().unwrap_or(path))
}

/// Adds the providers' categories and cards to vanilla's. Information pages come last.
pub(crate) fn add(cx: &Ctx<'_>, categories: &mut Vec<Category>, cards: &mut Vec<Card>) {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for (id, v) in files.iter().filter(|(id, _)| id.contains(":categories/")) {
        let cat_id = v["id"].as_str().map(str::to_owned).unwrap_or_else(|| file_name(id));
        let catalysts: Vec<ItemKey> = strings(&v["catalysts"]).iter().filter_map(|c| cx.key(c)).collect();
        let index = match categories.iter().position(|c| c.id == cat_id) {
            Some(i) => {
                // A vanilla (or earlier) category: more stations, and its icon when it had none.
                let c = &mut categories[i];
                for k in catalysts {
                    if !c.catalysts.contains(&k) {
                        c.catalysts.push(k);
                    }
                }
                i
            }
            None => {
                let icon = v["icon"]
                    .as_str()
                    .and_then(|i| cx.key(i))
                    .or_else(|| catalysts.first().copied());
                let title = v["title"].as_str().unwrap_or(&cat_id).to_owned();
                categories.push(Category {
                    id: cat_id.clone(),
                    title,
                    icon,
                    catalysts,
                });
                categories.len() - 1
            }
        };
        if v["slots"].is_null() && v["fluids"].is_null() && v["texts"].is_null() {
            continue;
        }
        let mut recipes: Vec<(String, Value)> = Vec::new();
        for kind in strings(&v["recipe_type"]) {
            for r in cx.host.recipes_of_type(&kind).iter() {
                recipes.push((r.id.clone(), (*r.json).clone()));
            }
        }
        if let Some(list) = v["recipes"].as_array() {
            for (i, r) in list.iter().enumerate() {
                recipes.push((format!("{cat_id}#{i}"), r.clone()));
            }
        }
        for (rid, r) in recipes {
            if let Some(card) = card(cx, index, v, &rid, &r) {
                cards.push(card);
            }
        }
    }
    // Information (JEI's IngredientInfoRecipe): one card per item, its text wrapped when drawn.
    let mut info = None;
    for (_, v) in files.iter().filter(|(id, _)| id.contains(":info/")) {
        let index = *info.get_or_insert_with(|| {
            categories.push(Category {
                id: "jei:information".to_owned(),
                title: "jei.category.itemInformation".to_owned(),
                icon: cx.key("minecraft:book"),
                catalysts: Vec::new(),
            });
            categories.len() - 1
        });
        let text = strings(&v["text"]);
        for item in strings(&v["items"]).iter().filter_map(|i| cx.key(i)) {
            let mut c = Card::new(index, [160.0, 120.0], "");
            c.slot([72.0, 1.0], Role::Output, vec![(item, 1)]);
            for (i, line) in text.iter().enumerate() {
                // Wrapped and translated when drawn: a "§i" marker keeps the paragraph order.
                c.texts
                    .push(([0.0, 24.0 + i as f32], format!("\u{1}{line}"), 0xFF40_4040));
            }
            cards.push(c);
        }
    }
}

/// Adds what mods registered in code (`api.rs`): categories, catalysts, recipes and information.
pub(crate) fn add_api(cx: &Ctx<'_>, categories: &mut Vec<Category>, cards: &mut Vec<Card>) {
    use crate::api::{self, SlotRole};
    let (defs, catalysts, fns, info) = api::with(|r| {
        (
            r.categories.clone(),
            r.catalysts.clone(),
            r.recipes.clone(),
            r.info.clone(),
        )
    });
    let role = |r: SlotRole| match r {
        SlotRole::Input => Role::Input,
        SlotRole::Output => Role::Output,
        SlotRole::Other => Role::Other,
    };
    for d in defs {
        let keys: Vec<ItemKey> = d.catalysts.iter().filter_map(|c| cx.key(c)).collect();
        match categories.iter_mut().find(|c| c.id == d.id) {
            Some(c) => c.catalysts.extend(
                keys.into_iter()
                    .filter(|k| !c.catalysts.contains(k))
                    .collect::<Vec<_>>(),
            ),
            None => categories.push(Category {
                id: d.id.clone(),
                title: d.title.clone(),
                icon: cx.key(&d.icon),
                catalysts: keys,
            }),
        }
    }
    for (cat, item) in catalysts {
        if let (Some(c), Some(k)) = (categories.iter_mut().find(|c| c.id == cat), cx.key(&item))
            && !c.catalysts.contains(&k)
        {
            c.catalysts.push(k);
        }
    }
    for (_, f) in fns {
        for (cat, def) in f(cx.host) {
            let Some(index) = categories.iter().position(|c| c.id == cat) else {
                eprintln!("[jei] recipe {} names category {cat}, which nobody registered", def.id);
                continue;
            };
            let mut c = Card::new(index, def.size, &def.id);
            c.arrow = def.arrow;
            c.shapeless = def.shapeless;
            c.background = def.background.map(|(s, uv)| (s, uv, [256.0, 256.0]));
            for s in def.slots {
                let mut stacks = Vec::new();
                let mut comps = Vec::new();
                for (spec, n) in &s.items {
                    let (id, json) = api::split_spec(spec);
                    if let Some(k) = cx.key(id) {
                        stacks.push((k, *n));
                        comps.push(json.to_owned());
                    }
                }
                let slot = c.slot([s.x, s.y], role(s.role), stacks);
                slot.chance = s.chance;
                slot.components = comps;
            }
            for (i, w) in def.fluids.into_iter().enumerate() {
                let look = def.bare_fluids.iter().find(|(n, _)| *n == i);
                c.wells.push(Well {
                    rect: w.rect,
                    role: role(w.role),
                    fluid: w.fluid,
                    amount: w.amount,
                    capacity: w.capacity,
                    bare: look.is_some(),
                    overlay: look.and_then(|(_, o)| o.clone()),
                });
            }
            c.icons = def
                .icons
                .iter()
                .filter_map(|(id, at)| cx.key(id).map(|k| (k, *at)))
                .collect();
            c.animated = def.animated;
            c.animations = def.animations;
            c.cycle_texts = def.cycle_texts;
            c.frameless = def.frameless;
            c.sprites_under = def.sprites_under;
            c.centered = def
                .centered
                .into_iter()
                .map(|(at, t, colour)| (at, format!("\u{2}{t}\u{3}"), colour))
                .collect();
            for (at, text, colour) in def.texts {
                // A wrap mark (`RecipeDef::text_wrapped`) stays in front of the translation's.
                let (mark, rest) = match text.strip_prefix(['\u{4}', '\u{5}']) {
                    Some(rest) => (&text[..text.len() - rest.len()], rest),
                    None => ("", text.as_str()),
                };
                c.texts.push((at, format!("{mark}\u{2}{rest}\u{3}"), colour));
            }
            c.hovers = def.hovers;
            c.sprites = def.sprites;
            cards.push(c);
        }
    }
    if !info.is_empty() {
        let index = match categories.iter().position(|c| c.id == "jei:information") {
            Some(i) => i,
            None => {
                categories.push(Category {
                    id: "jei:information".to_owned(),
                    title: "jei.category.itemInformation".to_owned(),
                    icon: cx.key("minecraft:book"),
                    catalysts: Vec::new(),
                });
                categories.len() - 1
            }
        };
        for (items, lines) in info {
            for item in items.iter().filter_map(|i| cx.key(i)) {
                let mut c = Card::new(index, [160.0, 120.0], "");
                c.slot([72.0, 1.0], Role::Output, vec![(item, 1)]);
                for (i, line) in lines.iter().enumerate() {
                    c.texts
                        .push(([0.0, 24.0 + i as f32], format!("\u{1}{line}"), 0xFF40_4040));
                }
                cards.push(c);
            }
        }
    }
}
