//! What the client keeps: the item list and its names, the categories and cards, the open recipe window, the
//! bookmarks and the actions a screen hook queued for the next frame (screen hooks get a read-only host; the frame
//! hook gets the mutable one that `panel_items`, `transfer_recipe` and `give` need).

use crate::view::{Card, Category, Focus};
use mod_api::*;
use std::collections::HashMap;
use std::sync::Mutex;

mod methods;
#[cfg(test)]
mod tests;

pub(crate) enum Action {
    /// Show the panel's items again (after a search, a reload, a new world).
    Panel,
    /// Write the hidden ingredients' file (`hidden::save`).
    SaveHidden,
    /// Write the options' file (`options::save`).
    SaveOptions,
    /// An item from the list dropped on a mod's ghost target (`ghost`): its function, the target's id, the stack.
    Ghost(crate::ghost::AcceptFn, u32, ItemStack),
    /// "+": the recipe's id, and Shift (as many sets as the items allow).
    Transfer(String, bool),
    /// "+" on a mod's own screen: the mod's function, the recipe's id and Shift.
    ScreenTransfer(crate::api::ScreenTransferFn, String, bool),
    /// A line in chat for the player (`/jei show` that found nothing). // jeiA
    Say(String),
    /// Ask the server what "+" would do for these display ids.
    /// (the card's display number, its recipe id): the server's dry run is asked by recipe id.
    Check(Vec<(i32, String)>),
    SaveBookmarks,
}

#[derive(Clone, Debug)]
pub(crate) struct Window {
    pub focus: Focus,
    /// Uses (U) rather than recipes (R).
    pub uses: bool,
    /// Each tab: its category and its cards' indices.
    pub tabs: Vec<(usize, Vec<usize>)>,
    pub tab: usize,
    pub page: usize,
    /// The recipe whose alternatives the player is stepping through (the wheel over a slot), if any. // jeiA
    pub hold: Option<Hold>,
}

/// A recipe held still while the player steps through a slot's alternatives (JEI's focus linking): its slots stop
/// cycling, and every slot of it that can hold a picked stack shows that stack. Let go when the pointer leaves the
/// recipe's box. // jeiA
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hold {
    /// The card (an index into `Jei::cards`).
    pub card: usize,
    /// Its recipe's id, to find the card again when the index is made again. // jeiA
    pub recipe: String,
    /// The time the card's other slots stay at (their cycle stopped there).
    pub since: u64,
    /// The stacks picked (item and components' JSON, empty for none), the latest last: a slot shows the latest one
    /// it holds.
    pub picks: Vec<(ItemKey, String)>,
}

/// A slot drawn last frame: its rect, the card and slot index, the stack index it shows and how many it has. // jeiA
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SlotAt {
    pub rect: [f32; 4],
    pub card: usize,
    pub slot: usize,
    pub index: usize,
    pub count: usize,
}

/// `/jei show` (or a mod's `show`) that found nothing yet: tried again when the index is made again, given up after
/// a while with a line in chat. // jeiA
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PendingShow {
    pub item: String,
    pub components: String,
    pub uses: bool,
    /// When it was asked (millis).
    pub since: u64,
    /// The index it last failed on.
    pub built: Option<(u64, u64)>,
}

/// How long a show that found nothing waits for the index to change (the server's recipes and sources can arrive
/// a few seconds into a world). // jeiA
pub(crate) const SHOW_WAIT: u64 = 10_000;

/// A place drawn last frame that the pointer can act on.
#[derive(Clone, Debug)]
pub(crate) enum Target {
    Stack(ItemKey),
    /// A card's stack with components (their JSON).
    Sub(ItemKey, String),
    /// A card's own tooltip (`RecipeDef::hover`).
    Hover(Vec<String>),
    Fluid(String, u32),
    Tab(usize),
    PrevTab,
    NextTab,
    PrevPage,
    NextPage,
    /// "+" on a card: its recipe-book display id when the grid's dry run answers for it (vanilla crafting), its
    /// recipe's id, and the mod's own "+" when a mod screen offers it (`api::register_screen_transfer`).
    Plus(Option<i32>, String, Option<crate::api::ScreenTransferFn>),
    Bookmark(usize),
    Title,
    /// The item list's page buttons and search box (`list`).
    ListPrev,
    ListNext,
    ListSearch,
    /// The options button beside the search box, and an option's row in its panel (`options`).
    ListOptions,
    ListOption(usize),
    /// A recipe card's arrow: the bookmark key there bookmarks the recipe (by `Jei::cards` index).
    Card(usize),
}

/// A list entry that is a fluid, not an item: its components field is this marker and the fluid's id
/// (`minecraft:water`), and its item is the fluid's bucket. Java JEI lists fluids after the items.
pub(crate) const FLUID: &str = "\u{0}fluid:";

/// The fluid of a list entry, when it is one.
pub(crate) fn entry_fluid(components: &str) -> Option<&str> {
    components.strip_prefix(FLUID)
}

#[derive(Default)]
pub(crate) struct Jei {
    pub in_world: bool,
    pub ids: HashMap<String, ItemKey>,
    /// Items told apart by a component (`api::register_subtype`): the component.
    pub subtypes: HashMap<ItemKey, String>,
    /// Every entry, in the order the panel lists them: an item, and its components' JSON for a subtype (a potion, an
    /// enchanted book; empty for the plain item). See `subtypes::entries`.
    pub items: Vec<(ItemKey, String)>,
    /// Lower-case names and tooltips for the search, by `items` index, made on the first search.
    pub names: Vec<(String, String)>,
    /// Extra stacks' search names (`api::ExtraStack::name`), lower-case, by entry.
    pub extra_names: HashMap<(ItemKey, String), String>,
    /// (extra-stack functions, stacks they gave) at the last index, for `/jei debug`.
    pub extra_counts: (usize, usize),
    /// The open mod screen's "+" by category (`api::register_screen_transfer`), this frame.
    pub screen_plus: Vec<(String, crate::api::ScreenTransferFn)>,
    /// What the panel shows now (the search's matches).
    pub listed: Vec<(ItemKey, String)>,
    pub search: String,
    pub categories: Vec<Category>,
    pub cards: Vec<Card>,
    /// (providers' version, recipes received) the index was made from.
    pub built: Option<(u64, u64)>,
    pub received: u64,
    pub window: Option<Window>,
    pub history: Vec<Window>,
    pub bookmarks: Vec<ItemKey>,
    /// Each bookmark's recipe id, by index with `bookmarks` (empty: an item bookmark; else a recipe bookmark shown
    /// by its output, which opens that one recipe).
    pub bookmark_recipes: Vec<String>,
    pub bookmarks_loaded: bool,
    pub show_bar: bool,
    pub actions: Vec<Action>,
    /// The open screen's mod menu type (`ScreenView::menu`).
    pub menu: Option<String>,
    /// The server's answers for "+": display id -> (result, missing cells).
    pub checks: HashMap<i32, RecipeTransferCheck>,
    /// Display ids whose recipe the player's book does not hold: Horizon has no dry run for them, so their "+"
    /// shows unchecked (`frame.rs`, `Action::Check`).
    pub unchecked: std::collections::HashSet<i32>,
    /// A mod's dry run of "+" (`api::register_transfer_state`) for each card drawn this frame, by recipe id.
    pub plus_states: HashMap<String, crate::api::TransferState>,
    /// The item list JEI draws beside the screen (`list`), as laid out this frame; None with no list shown.
    pub list: Option<crate::list::Layout>,
    /// The list's page as last drawn (`list::draw`), and the generation of `listed` it was drawn from.
    pub list_cache: Option<crate::list::PageCache>,
    pub listed_gen: u64,
    /// The item list's page.
    pub list_page: usize,
    /// Whether the list's search box has the keyboard.
    pub search_focus: bool,
    /// The targets drawn last frame, front last.
    pub targets: Vec<([f32; 4], Target)>,
    /// The recipe slots drawn last frame (the wheel steps through their alternatives). // jeiA
    pub slots_at: Vec<SlotAt>,
    /// A show waiting for the index (`PendingShow`). // jeiA
    pub pending_show: Option<PendingShow>,
    /// A bookmark being dragged: its index.
    pub dragging: Option<usize>,
    /// The window's rect last frame, so a click there never reaches the screen under it.
    pub window_rect: Option<[f32; 4]>,
    /// The bookmark bar's rect last frame.
    pub bar_rect: Option<[f32; 4]>,
    /// The container screen's window rect this frame: the dimming stops at its right, so the item panel there
    /// (and its tooltips, which the game draws before JEI's window) stays bright.
    pub screen_rect: Option<[f32; 4]>,
    /// The time base for cycling a slot's stacks.
    pub millis: u64,
    pub creative: bool,
    /// A press went to JEI's window: its release is JEI's too (the creative screen picks a tab on release, so a
    /// click that closed the window would otherwise open the tab under it).
    pub swallow_release: bool,
    /// Ctrl+A selected the search text: the next typed character replaces it.
    pub search_all: bool,
    /// When the display table was last asked for (millis).
    pub asked_displays: u64,
    /// When `ensure_index` last ran its full check (millis), and the cheap key it saw then: the full check (every
    /// recipe type's list, the creative tabs) cost ~15-45 ms a frame, so it runs at most once a second unless the
    /// cheap key changes.
    pub index_checked: u64,
    pub index_quick: Option<(u64, u64, u64)>,
    /// A press on a list item, waiting for its release (`list::release`): (the item, button, Shift).
    pub list_press: Option<(Target, i32, bool)>,
    /// A container screen wanted the list before the server's recipes arrived: the index is made anyway.
    pub wants_index: bool,
    /// The screen's extra areas this frame, asked once before the screen (`screen_render_pre`).
    pub frame_areas: Vec<[f32; 4]>,
    /// Hidden ingredients (`hidden`): an item and its components, or None for every stack of it; and edit mode.
    pub hidden: Vec<(ItemKey, Option<String>)>,
    pub hidden_loaded: bool,
    pub edit_mode: bool,
    /// The options (`options`): edit mode, the bookmark bar hidden, the panel open, the file read.
    pub hide_bookmarks: bool,
    /// The item list hidden (Ctrl+O, or the options).
    pub hide_list: bool,
    pub options_open: bool,
    pub options_loaded: bool,
    /// GuideME's guide was open last frame (the list, drawn before the screen, stays off it).
    pub guide_open: bool,
}

static JEI: Mutex<Option<Jei>> = Mutex::new(None);

pub(crate) fn with<T>(f: impl FnOnce(&mut Jei) -> T) -> T {
    let mut g = JEI.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| Jei {
        show_bar: true,
        ..Jei::default()
    }))
}

pub(crate) fn inside(r: [f32; 4], at: [f32; 2]) -> bool {
    at[0] >= r[0] && at[0] < r[0] + r[2] && at[1] >= r[1] && at[1] < r[1] + r[3]
}
