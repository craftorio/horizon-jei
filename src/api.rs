//! JEI's API for other fork mods, in Rust: a mod names `jei` under `[dependencies]` in its `horizon-mod.toml`
//! (`jei = { version = "^0.3", optional = true }`) and calls these from its hooks inside
//! `mod_api::if_installed!(host, jei, { ... })`. The launcher links the two crates, so the calls reach this crate's
//! statics. The same can be said in files (`assets/<ns>/jei/`, see `provider.rs`); use whichever fits: files for
//! recipes the data packs hold, code for recipes worked out at run time (a mod's own registries, configs).
//!
//! ```rust,ignore
//! mod_api::if_installed!(host, jei, {
//!     jei::api::register_category(jei::api::CategoryDef::new("powah:energizing", "jei.powah.energizing", "powah:energizing_orb")
//!         .catalyst("powah:energizing_rod"));
//!     jei::api::register_recipes("powah", |host| vec![("powah:energizing".into(),
//!         jei::api::RecipeDef::new("powah:energizing/x", [120.0, 40.0])
//!             .input(1.0, 1.0, &[("minecraft:redstone", 1)])
//!             .output(90.0, 12.0, &[("powah:energized_steel", 1)])
//!             .text(1.0, 30.0, "10000 FE"))]);
//! });
//! ```

use mod_api::{ClientHost, Host};
use std::sync::Mutex;

mod builder;
mod components;
mod defs;

pub use builder::CategoryDef;
pub(crate) use components::{component_value, split_spec, stack_with};
#[cfg(test)]
pub(crate) use components::{panel_components, snbt_json};
pub use defs::*;

// Extra areas: where a screen draws beyond its window, which JEI's item list keeps clear of (see `extra_areas`).
pub use crate::extra_areas::{ExtraAreasFn, register_global_extra_areas, register_gui_extra_areas};

/// A function giving a mod's recipes, asked each time JEI makes its index (joining a world, a resource or data
/// reload): (category id, card) pairs.
pub type RecipesFn = fn(&dyn Host) -> Vec<(String, RecipeDef)>;

#[derive(Default)]
pub(crate) struct Registry {
    pub categories: Vec<CategoryDef>,
    pub catalysts: Vec<(String, String)>,
    pub recipes: Vec<(String, RecipesFn)>,
    pub info: Vec<(Vec<String>, Vec<String>)>,
    /// `show`/`show_stack`: (item, components' JSON, uses).
    pub show: Option<(String, String, bool)>,
    /// (item, component): stacks of the item told apart by that component's value (`register_subtype`).
    pub subtypes: Vec<(String, String)>,
    /// (menu type, category): "+" on the category's cards moves into that menu (`register_transfer`).
    pub transfers: Vec<(String, String)>,
    /// (owner, the item they follow, the function): extra stacks in the item list (`register_extra_stacks`).
    pub extras: Vec<(String, String, ExtrasFn)>,
    /// (mod screen, category, whether it applies, the mod's "+"): `register_screen_transfer`.
    pub screen_transfers: Vec<(String, String, ScreenOpenFn, ScreenTransferFn)>,
    /// (mod menu, its "+" dry run): `register_transfer_state`.
    pub transfer_states: Vec<(String, TransferStateFn)>,
    pub version: u64,
}

pub(crate) static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

pub(crate) fn with<T>(f: impl FnOnce(&mut Registry) -> T) -> T {
    let mut g = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Registry::default))
}

/// Adds a category (or, for an id already there such as `minecraft:smelting`, its catalysts).
pub fn register_category(def: CategoryDef) {
    with(|r| {
        r.categories.retain(|c| c.id != def.id);
        r.categories.push(def);
        r.version += 1;
    });
}

/// Another block or item that does a category's recipes (vanilla's included: `minecraft:smelting`).
pub fn add_catalyst(category: &str, item: &str) {
    with(|r| {
        r.catalysts.push((category.to_owned(), item.to_owned()));
        r.version += 1;
    });
}

/// A mod's recipes, by function; one per `owner` (a second call replaces the first).
pub fn register_recipes(owner: &str, recipes: RecipesFn) {
    with(|r| {
        r.recipes.retain(|(o, _)| o != owner);
        r.recipes.push((owner.to_owned(), recipes));
        r.version += 1;
    });
}

/// JEI's `ISubtypeInterpreter`: stacks of `item` are told apart by the value of their data component `component`
/// (`hostilenetworks:prediction` by `hostilenetworks:data_model`). R and U on such a stack (a screen's slot, the
/// creative screen's, a card's) then find only the recipes whose slot holds a stack with the same value; a slot that
/// names the item without components still matches every subtype.
///
/// A recipe's slot names a stack with components by appending them to the id in the game's JSON form:
/// `hostilenetworks:prediction{"hostilenetworks:data_model":"hostilenetworks:zombie"}`. The slot draws that stack
/// (a tinted prediction) and its tooltip is that stack's.
pub fn register_subtype(item: &str, component: &str) {
    with(|r| {
        if !r.subtypes.iter().any(|(i, c)| i == item && c == component) {
            r.subtypes.push((item.to_owned(), component.to_owned()));
            r.version += 1;
        }
    });
}

/// JEI's `addRecipeTransferHandler`: while a screen of mod menu type `menu` (`tconstruct:part_builder`) is open, the
/// cards of `category` get "+". A click sends the card's recipe id through the game's viewer transfer
/// (`RecipesClientHost::transfer_recipe_id`, Shift for as many sets as the items allow); the server asks the menu
/// type's `MenuPart::menu_transfer`, which moves the ingredients and answers. The mod's part does all the checking:
/// there is no dry run for a mod menu, so "+" is always offered there and a refusal shows when it is clicked.
pub fn register_transfer(menu: &str, category: &str) {
    with(|r| {
        if !r.transfers.iter().any(|(m, c)| m == menu && c == category) {
            r.transfers.push((menu.to_owned(), category.to_owned()));
        }
    });
}

/// How "+" stands for one recipe on a mod's menu, worked out on the client (JEI's `IRecipeTransferError` from a
/// handler's dry run): the cells to mark while the pointer is on "+", the tooltip, and whether "+" works.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransferState {
    /// "+" can't be used (a user-facing error, JEI's `createUserErrorWithTooltip`): drawn inactive, the click ignored.
    pub blocked: bool,
    /// Cells to mark (`TransferCell::cell`) and their ARGB colour, drawn over the slot while the pointer is on "+"
    /// (`IRecipeSlotView.drawHighlight`).
    pub marks: Vec<(u32, u32)>,
    /// The tooltip's lines, in place of "Move Items"; `§` colour codes as the game's text takes them. Empty: JEI's.
    pub lines: Vec<String>,
    /// An ARGB colour laid over "+" (JEI's tint for a cosmetic error); None for none.
    pub tint: Option<u32>,
}

/// One input cell of a recipe card: its number (the recipe's own: width by height for a shaped recipe, else its
/// ingredients in order) and the items it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferCell {
    pub cell: u32,
    pub items: Vec<mod_api::ItemKey>,
}

/// A mod's dry run of "+" for a recipe of `category` into its open menu `menu`: the client's own reading of what the
/// click would do (AE2: what the terminal's network and the inventory hold or can craft). None: plain "+".
pub type TransferStateFn =
    fn(&dyn ClientHost, menu: &str, category: &str, cells: &[TransferCell]) -> Option<TransferState>;

/// JEI's dry run for a mod menu's "+" (0.5.5): while a screen of mod menu type `menu` is open, `state` is asked each
/// frame for every card "+" shows on (`register_transfer`), and its answer marks the cells, sets the tooltip and
/// blocks or tints "+" as a JEI transfer handler's `IRecipeTransferError` does. The click still goes to the server's
/// `MenuPart::menu_transfer`, which decides. One function per menu type (a second call replaces the first).
pub fn register_transfer_state(menu: &str, state: TransferStateFn) {
    with(|r| {
        r.transfer_states.retain(|(m, _)| m != menu);
        r.transfer_states.push((menu.to_owned(), state));
    });
}

pub(crate) fn transfer_state_for(menu: &str) -> Option<TransferStateFn> {
    with(|r| r.transfer_states.iter().find(|(m, _)| m == menu).map(|(_, f)| *f))
}

/// One more stack for JEI's item list (`register_extra_stacks`): an item with data components, listed beside the
/// plain item as JEI's `IModIngredientRegistration` lists a mod's own ingredients (AE2's one facade per block).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtraStack {
    /// The item id (`ae2:facade`).
    pub item: String,
    /// Its components in the game's JSON form (`{"minecraft:custom_data":{"item":"minecraft:stone"}}`); empty for
    /// none. The panel draws the stack with them, and R and U on it find its own recipes when the item has a
    /// subtype registered for one of them (`register_subtype`).
    pub components: String,
    /// More text the search matches as the stack's name (its own tooltip is searched too): "Cable Facade - Stone"
    /// when the game's tooltip says only "Cable Facade". Empty for none.
    pub name: String,
}

impl ExtraStack {
    pub fn new(item: &str, components: &str) -> Self {
        Self {
            item: item.to_owned(),
            components: components.to_owned(),
            name: String::new(),
        }
    }
    /// Text the search box matches as this stack's name.
    pub fn name(mut self, name: &str) -> Self {
        self.name = name.to_owned();
        self
    }
}

/// A function giving a mod's extra stacks, asked each time JEI makes its index (client side; it may translate).
pub type ExtrasFn = fn(&dyn ClientHost) -> Vec<ExtraStack>;

/// Extra stacks for JEI's item list (0.5.1): `stacks` gives them, in order, each time the list is made; they are
/// listed right after the entries of item `after` (after its last, when it has several), or at the end when the list
/// has no such item. A stack already listed (same item and components) is not listed twice. They are searched by
/// their tooltip and `ExtraStack::name`, and R/U, clicks and bookmarks treat them as any entry. One function per
/// `owner` (a second call replaces the first).
pub fn register_extra_stacks(owner: &str, after: &str, stacks: ExtrasFn) {
    with(|r| {
        r.extras.retain(|(o, _, _)| o != owner);
        r.extras.push((owner.to_owned(), after.to_owned(), stacks));
        r.version += 1;
    });
}

/// Whether a mod's screen that `register_screen_transfer` names is the one open now (one mod screen can stand for
/// several, as AE2's item screen does for its terminals). Client side, asked each frame while it is open.
pub type ScreenOpenFn = fn(&dyn ClientHost) -> bool;
/// A mod's "+" on its own screen: the recipe's id, and Shift (as many sets as the items allow). Client side, called
/// on the next frame with the mutable host; the mod sends its own payload, and its server checks everything.
pub type ScreenTransferFn = fn(&mut dyn ClientHost, &str, bool);

/// "+" on a mod's own screen (0.5.1), for a screen with no menu (`ClientHost::mod_screen_open`), which
/// `register_transfer` can't name: while mod screen `screen` is open (`ClientHost::mod_screen() == Some(screen)`)
/// and `open` says so, the cards of `category` get "+", and a click calls `transfer` with the card's recipe id and
/// Shift. As for a mod menu there is no dry run: "+" is always offered there, and the mod's server answers the click.
/// A second call for the same screen and category replaces the first.
pub fn register_screen_transfer(screen: &str, category: &str, open: ScreenOpenFn, transfer: ScreenTransferFn) {
    with(|r| {
        r.screen_transfers
            .retain(|(s, c, _, _)| !(s == screen && c == category));
        r.screen_transfers
            .push((screen.to_owned(), category.to_owned(), open, transfer));
    });
}

/// The screen transfers that apply on mod screen `screen` now: (category, the mod's "+").
pub(crate) fn screen_transfers(host: &dyn ClientHost, screen: &str) -> Vec<(String, ScreenTransferFn)> {
    let list: Vec<(String, ScreenOpenFn, ScreenTransferFn)> = with(|r| {
        r.screen_transfers
            .iter()
            .filter(|(s, _, _, _)| s == screen)
            .map(|(_, c, o, t)| (c.clone(), *o, *t))
            .collect()
    });
    // Asked outside the registry's lock: the mod's function may call back into this API.
    list.into_iter()
        .filter(|(_, open, _)| open(host))
        .map(|(c, _, t)| (c, t))
        .collect()
}

/// A sprite and its part: (sprite, [u, v, w, h]).
pub type SpritePart = (String, [f32; 4]);

/// Extra stacks after an anchor item (None: at the end): (anchor, [(item, components)]).
pub(crate) type ExtraGroup<K> = (Option<K>, Vec<(K, String)>);

/// The "+" for `category` among the screen transfers in force (`screen_transfers`), if any.
pub(crate) fn screen_transfer_for<F: Copy>(active: &[(String, F)], category: &str) -> Option<F> {
    active.iter().find(|(c, _)| c == category).map(|(_, f)| *f)
}

/// The extra stacks placed into the list (pure): each group goes right after the last entry of its anchor item, in
/// registration order, or at the end when the anchor isn't listed; a stack already in the list is left out.
pub(crate) fn place_extras<K: Copy + PartialEq>(
    mut items: Vec<(K, String)>,
    groups: Vec<ExtraGroup<K>>,
) -> Vec<(K, String)> {
    for (anchor, stacks) in groups {
        let mut fresh: Vec<(K, String)> = Vec::new();
        for s in stacks {
            if !items.contains(&s) && !fresh.contains(&s) {
                fresh.push(s);
            }
        }
        let at = anchor
            .and_then(|a| items.iter().rposition(|(k, _)| *k == a))
            .map_or(items.len(), |i| i + 1);
        items.splice(at..at, fresh);
    }
    items
}

/// The extra stacks of every mod, made now: (anchor item id, stacks), in registration order.
pub(crate) fn extras(host: &dyn ClientHost) -> Vec<(String, Vec<ExtraStack>)> {
    let fns: Vec<(String, ExtrasFn)> = with(|r| r.extras.iter().map(|(_, a, f)| (a.clone(), *f)).collect());
    fns.into_iter().map(|(a, f)| (a, f(host))).collect()
}

/// JEI's key for an item's recipes or uses, for a mod screen that draws its own stacks (0.5.1): `Some(false)` when
/// `key` (`key.keyboard.r`) is bound to Show Recipes, `Some(true)` for Show Uses, else None. The mod then calls
/// [`show_stack`] with the stack under the pointer. Client side.
pub fn lookup_key(host: &dyn ClientHost, key: &str) -> Option<bool> {
    match crate::key_act(host, key)? {
        crate::KeyAct::Recipes => Some(false),
        crate::KeyAct::Uses => Some(true),
        crate::KeyAct::Bookmark => None,
    }
}

/// As [`show`], for a stack with components (their JSON, empty for none): a subtype opens on its own recipes (a
/// facade of one block). Opens over a container screen or a mod's own screen (0.5.1).
pub fn show_stack(item: &str, components: &str, uses: bool) {
    with(|r| r.show = Some((item.to_owned(), components.to_owned(), uses)));
}

/// Whether a mod moves `category`'s recipes into menu type `menu` (`register_transfer`).
pub(crate) fn transfers_into(menu: &str, category: &str) -> bool {
    with(|r| r.transfers.iter().any(|(m, c)| m == menu && c == category))
}

/// JEI's Information page for items: lines are translation keys or text.
pub fn add_info(items: &[&str], lines: &[&str]) {
    with(|r| {
        r.info.push((
            items.iter().map(|s| (*s).to_owned()).collect(),
            lines.iter().map(|s| (*s).to_owned()).collect(),
        ));
        r.version += 1;
    });
}

/// Opens the recipe window on an item's recipes (or its uses) on the next frame, as R (U) does.
pub fn show(item: &str, uses: bool) {
    show_stack(item, "", uses);
}

/// R from another mod's screen or overlay (GuideME's item slots): opens JEI's recipe window on `item`'s recipes over
/// the open screen on the next frame; Back and Esc return to that screen. False when `item` is no item id (JEI then
/// does nothing); an item with no recipes says so in chat, as R does.
pub fn show_recipes(_host: &dyn ClientHost, item: &str) -> bool {
    let ok = item.contains(':') && !item.trim().is_empty();
    if ok {
        show(item, false);
    }
    ok
}

/// U from another mod's screen or overlay: as [`show_recipes`], for `item`'s uses.
pub fn show_uses(_host: &dyn ClientHost, item: &str) -> bool {
    let ok = item.contains(':') && !item.trim().is_empty();
    if ok {
        show(item, true);
    }
    ok
}

/// An argument of [`RecipeDef::text_tr`] (or a JSON text's `tr_args`) that is itself translated on the client.
pub fn tr_arg(key: &str) -> String {
    format!("\u{1}{key}")
}

/// The text in JEI's search box now (what the player last typed there; empty before the first search). AE2's
/// terminal reads it for its "Use JEI" and "Sync with JEI search" settings (`IJeiRuntime.getIngredientFilter().
/// getFilterText()`). Client-side.
pub fn search_text() -> String {
    crate::state::with(|j| j.search.clone())
}

#[cfg(test)]
mod tests;
