//! JEI's recipe window (`RecipesGui`) over the open screen: a row of category tabs, the category's title and page
//! arrows, its catalysts down the left side, and as many recipe cards as fit, each with its "+" where it can go into
//! the open crafting grid. Drawn in `screen_render_post`, which draws over any screen; its input comes in the
//! `screen_*_pre` hooks, which it cancels so nothing reaches the screen under it.

use crate::state::{Action, Hold, Jei, SlotAt, Target, Window, inside};
use crate::view::{Card, Focus, Role};
use crate::{bookmarks, displays, tr};
use mod_api::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

mod card;
mod parts;
mod text;

use card::*;
pub(crate) use parts::*;
pub(crate) use text::*;

/// The open window's rectangle this frame, for `render_tooltip_pre`: a tooltip the screen behind hangs from a slot
/// under the window would draw under it, so it is not drawn (as JEI's own recipe screen leaves the inventory
/// unhovered). Kept apart from `Jei`, whose lock is held while the window draws.
pub(crate) static OPEN_RECT: Mutex<Option<[f32; 4]>> = Mutex::new(None);
/// Set while the window draws its own tooltip, which the hook must let through.
pub(crate) static OWN_TOOLTIP: AtomicBool = AtomicBool::new(false);

const SLOT: f32 = 18.0;
/// A recipe's box: its padding round the card, and the room between two boxes.
const PAD: f32 = 5.0;
const GAP: f32 = 2.0 * PAD + 6.0;
const TAB: f32 = 24.0;
const BORDER: u32 = 0xFF00_0000;
const FACE: u32 = 0xFFC6_C6C6;
const LIGHT: u32 = 0xFFFF_FFFF;
const DARK: u32 = 0xFF55_5555;
const TEXT: u32 = 0xFF40_4040;

// jeiA: a slot's stack is chosen by `shown_index` (its cycle, once a second as JEI's, or its recipe's pick).

/// A slot's stack `i` with its components' JSON (empty for none). // jeiA
fn stack_at<'a>(stacks: &[(ItemKey, u32)], components: &'a [String], i: usize) -> (ItemKey, &'a str) {
    (stacks[i].0, components.get(i).map(String::as_str).unwrap_or(""))
}

/// The index of the stack a slot shows: the latest pick of its recipe it holds (so slots holding the same tag show
/// the same choice, as JEI's focus links them), else its cycle at `millis`. // jeiA
pub(crate) fn shown_index(
    stacks: &[(ItemKey, u32)],
    components: &[String],
    millis: u64,
    picks: &[(ItemKey, String)],
) -> Option<usize> {
    if stacks.is_empty() {
        return None;
    }
    for (k, c) in picks.iter().rev() {
        if let Some(i) = (0..stacks.len()).find(|i| stack_at(stacks, components, *i) == (*k, c.as_str())) {
            return Some(i);
        }
    }
    Some((millis / 1000) as usize % stacks.len())
}

/// Steps a slot `by` places from the stack it shows (`shown`), and picks that stack for its recipe: the picks this
/// slot could show give way, so the new one is shown here and in every slot that can hold it. // jeiA
pub(crate) fn step(
    picks: &mut Vec<(ItemKey, String)>,
    stacks: &[(ItemKey, u32)],
    components: &[String],
    shown: usize,
    by: i32,
) {
    let n = stacks.len() as i32;
    if n < 2 {
        return;
    }
    let next = (shown as i32 + by).rem_euclid(n) as usize;
    let (item, json) = stack_at(stacks, components, next);
    let pick = (item, json.to_owned());
    picks.retain(|(k, c)| !(0..stacks.len()).any(|i| stack_at(stacks, components, i) == (*k, c.as_str())));
    picks.push(pick);
}

/// The recipe window over the screen. The caller clears `jei.targets` first (the item list adds its own before this).
pub(crate) fn draw(jei: &mut Jei, host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    jei.window_rect = None;
    *OPEN_RECT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    bookmarks::draw(jei, host, draw, mouse);
    let Some(w) = jei.window.clone() else { return };
    let [sw, sh] = draw.size();
    let widest = w
        .tabs
        .iter()
        .flat_map(|(_, cards)| cards.iter())
        .map(|i| jei.cards[*i].size[0])
        .fold(160.0, f32::max);
    let width = (widest + 40.0).max(196.0).min(sw - 50.0);
    // The tabs sit above the window: keep them on screen.
    let most = (sh - TAB - 12.0).min(260.0);
    // The window is as tall as its fullest page (the cards from 40 below its top, 8 above its bottom), up to
    // `most`, so one small card doesn't sit in a big empty window.
    let (cat, cards) = &w.tabs[w.tab.min(w.tabs.len() - 1)];
    let heights: Vec<f32> = cards.iter().map(|i| card_height(&jei.cards[*i], draw, host)).collect();
    let room = most - 8.0 - 40.0;
    let mut pages: Vec<usize> = vec![0];
    let mut used = 0.0f32;
    let mut fullest = 0.0f32;
    for (i, h) in heights.iter().enumerate() {
        if used > 0.0 && used + h > room {
            pages.push(i);
            used = 0.0;
        }
        used += h + GAP;
        fullest = fullest.max(used - 8.0);
    }
    let mut height = (40.0 + fullest + 8.0).clamp(110.0, most.max(110.0));
    let mut width = width;
    let (mut x0, mut y0) = (
        ((sw - width) / 2.0).floor(),
        (TAB + 4.0 + (sh - TAB - 8.0 - height) / 2.0).floor(),
    );
    // JEI's recipe screen takes the container's place: the window covers the container (the screen under it stays
    // drawn, so the game's item panel beside it stays live), centred on it.
    if let Some([sx, sy, sw_, sh_]) = jei.screen_rect {
        width = width.max(sw_ + 8.0).min(sw - 50.0);
        height = height.max(sh_ + 8.0).min(sh - TAB - 8.0);
        x0 = (sx + sw_ / 2.0 - width / 2.0).floor().max(26.0);
        y0 = (sy + sh_ / 2.0 - height / 2.0).floor().max(TAB + 4.0);
    }
    let r = [x0, y0, width, height];
    jei.window_rect = Some([x0 - 26.0, y0 - TAB, width + 26.0, height + TAB]);
    *OPEN_RECT.lock().unwrap_or_else(|e| e.into_inner()) = jei.window_rect;
    // The window covers the container; the game's background dim and `screen_render_background`'s strip dim the
    // world behind it, and the item panel stays lit beside it.
    // Tabs above the window, as many as fit; the selected one joins the window.
    let per = (((width - 8.0) / TAB).floor() as usize).max(1);
    let first = (w.tab / per) * per;
    for (n, (cat, _)) in w.tabs.iter().enumerate().skip(first).take(per) {
        let tr_ = [x0 + 4.0 + (n - first) as f32 * TAB, y0 - TAB + 3.0, TAB - 1.0, TAB];
        let sel = n == w.tab;
        panel(draw, [tr_[0], tr_[1] + if sel { 0.0 } else { 3.0 }, tr_[2], tr_[3]]);
        if let Some(icon) = jei.categories[*cat].icon {
            draw.item(icon, [tr_[0] + 3.5, tr_[1] + if sel { 4.0 } else { 6.0 }], 16.0);
        }
        jei.targets.push((tr_, Target::Tab(n)));
    }
    panel(draw, r);
    // Join the selected tab to the window.
    if w.tab >= first && w.tab < first + per {
        let tx = x0 + 4.0 + (w.tab - first) as f32 * TAB;
        draw.fill([tx + 1.0, y0, TAB - 3.0, 4.0], FACE);
    }
    let category = &jei.categories[*cat];
    // Title row: category arrows and its name.
    let row = y0 + 6.0;
    for (rect, next, target) in [
        ([x0 + 6.0, row, 13.0, 13.0], false, Target::PrevTab),
        ([x0 + width - 19.0, row, 13.0, 13.0], true, Target::NextTab),
    ] {
        button(draw, rect, inside(rect, mouse), w.tabs.len() > 1);
        arrow_icon(draw, [rect[0] + 2.0, rect[1] + 3.0], next);
        jei.targets.push((rect, target));
    }
    bar(draw, [x0 + 20.0, row, width - 40.0, 13.0]);
    let title = tr(host, &category.title, &category.title);
    let tw = draw.text_width(&title);
    draw.text(&title, [x0 + (width - tw) / 2.0, row + 3.0], 0xFFFF_FFFF, true);
    jei.targets
        .push(([x0 + (width - tw) / 2.0, row, tw, 12.0], Target::Title));
    // Cards that fit, then the page row.
    let top = row + 34.0 + PAD;
    let page = w.page.min(pages.len() - 1);
    if let Some(win) = jei.window.as_mut() {
        win.page = page;
    }
    let page_row = row + 16.0;
    for (rect, next, target) in [
        ([x0 + 6.0, page_row, 13.0, 13.0], false, Target::PrevPage),
        ([x0 + width - 19.0, page_row, 13.0, 13.0], true, Target::NextPage),
    ] {
        button(draw, rect, inside(rect, mouse), pages.len() > 1);
        arrow_icon(draw, [rect[0] + 2.0, rect[1] + 3.0], next);
        jei.targets.push((rect, target));
    }
    bar(draw, [x0 + 20.0, page_row, width - 40.0, 13.0]);
    let label = format!("{}/{}", page + 1, pages.len());
    let lw = draw.text_width(&label);
    draw.text(&label, [x0 + (width - lw) / 2.0, page_row + 3.0], 0xFFFF_FFFF, true);
    // Catalysts down the left side (JEI's `RecipeCatalysts`).
    if !category.catalysts.is_empty() {
        let n = category.catalysts.len().min(((height - 8.0) / SLOT) as usize);
        panel(draw, [x0 - 25.0, y0 + 4.0, 26.0, n as f32 * SLOT + 8.0]);
        for (i, c) in category.catalysts.iter().take(n).enumerate() {
            let at = [x0 - 21.0, y0 + 8.0 + i as f32 * SLOT];
            slot_frame(draw, at);
            draw.item(*c, [at[0] + 1.0, at[1] + 1.0], 16.0);
            jei.targets.push(([at[0], at[1], SLOT, SLOT], Target::Stack(*c)));
        }
    }
    let start = pages[page];
    let end = pages.get(page + 1).copied().unwrap_or(cards.len());
    let mut y = top;
    let mut checks = Vec::new();
    jei.slots_at.clear();
    // jeiA: each recipe's box with its "+" beside it: the pointer leaving the held recipe's lets its slots cycle again.
    let mut areas: Vec<(usize, [f32; 4])> = Vec::new();
    for (k, ci) in cards[start..end].iter().enumerate() {
        let card = jei.cards[*ci].clone();
        let h = heights[start + k];
        let x = x0 + ((width - card.size[0]) / 2.0).floor();
        // Each recipe in a box of its own, as JEI draws them.
        card_box(draw, [x - PAD, y - PAD, card.size[0] + 2.0 * PAD, h + 2.0 * PAD]);
        areas.push((*ci, [x - PAD, y - PAD, card.size[0] + 2.0 * PAD + 16.0, h + 2.0 * PAD]));
        draw_card(jei, host, draw, &card, *ci, [x, y], h, mouse, &mut checks);
        y += h + GAP;
    }
    if let Some(win) = jei.window.as_mut()
        && let Some(hold) = &win.hold
        && !areas.iter().any(|(ci, r)| *ci == hold.card && inside(*r, mouse))
    {
        win.hold = None;
    }
    if !checks.is_empty() {
        jei.actions.push(Action::Check(checks));
    }
    // Tooltips last, over everything.
    tooltip(jei, host, draw, mouse);
}

/// A click on the window: true when it took it (every click over the window does).
pub(crate) fn click(jei: &mut Jei, at: [f32; 2], button: i32, shift: bool) -> bool {
    let Some(rect) = jei.window_rect else { return false };
    let Some(mut w) = jei.window.clone() else { return false };
    let target = jei.target_at(at);
    match target {
        Some(Target::Tab(n)) => {
            w.tab = n;
            w.page = 0;
        }
        Some(Target::PrevTab) => {
            w.tab = (w.tab + w.tabs.len() - 1) % w.tabs.len();
            w.page = 0;
        }
        Some(Target::NextTab) => {
            w.tab = (w.tab + 1) % w.tabs.len();
            w.page = 0;
        }
        Some(Target::PrevPage) => w.page = w.page.saturating_sub(1),
        Some(Target::NextPage) => w.page += 1,
        Some(Target::Title) => {
            // The title shows the whole category.
            let cat = w.tabs[w.tab].0;
            jei.open(Focus::Category(cat), false);
            return true;
        }
        Some(Target::Sub(item, json)) => {
            let focus = jei.focus_of(item, &json);
            jei.open(focus, button == 1);
            return true;
        }
        Some(Target::Stack(item)) => {
            jei.open(Focus::Item(item), button == 1);
            return true;
        }
        Some(Target::Fluid(fluid, _)) => {
            jei.open(Focus::Fluid(fluid), button == 1);
            return true;
        }
        Some(Target::Plus(display, recipe, screen_plus)) => {
            if let Some(transfer) = screen_plus {
                jei.actions.push(Action::ScreenTransfer(transfer, recipe, shift));
                jei.close();
            } else if jei.plus_states.get(&recipe).is_some_and(|s| s.blocked) {
                // The mod's dry run blocks "+" (nothing to move): the click does nothing, as JEI's inactive button.
            } else if display.is_none_or(|d| {
                jei.checks
                    .get(&d)
                    .is_some_and(|c| c.result == RecipeTransferResult::Moves)
            }) {
                jei.actions.push(Action::Transfer(recipe, shift));
                jei.close();
            }
            return true;
        }
        // A card's own tooltip area takes the click as the card does.
        Some(Target::Hover(_)) => return true,
        Some(Target::Bookmark(_)) => return false,
        // The item list's own controls: `list::press` takes them before the window is asked.
        Some(
            Target::ListPrev
            | Target::ListNext
            | Target::ListSearch
            | Target::ListOptions
            | Target::ListOption(_)
            | Target::Card(_),
        ) => return false,
        None => {
            if !inside(rect, at) {
                // A click beside the window closes it, as clicking off JEI's recipe screen goes back.
                jei.close();
            }
            return true;
        }
    }
    // Keep the page in range: the draw clamps it, so do the same here.
    jei.window = Some(Window { ..w });
    true
}

pub(crate) fn scroll(jei: &mut Jei, dy: f64, at: [f32; 2]) {
    // jeiA: the wheel over a slot with alternatives steps through them (up: the one before), holding its recipe
    // still until the pointer leaves it; elsewhere it turns the page.
    if let Some(sa) = jei
        .slots_at
        .iter()
        .rev()
        .find(|s| inside(s.rect, at))
        .filter(|s| s.count > 1)
        .copied()
    {
        let by = if dy > 0.0 {
            -1
        } else if dy < 0.0 {
            1
        } else {
            return;
        };
        let millis = jei.millis;
        let Some(slot) = jei.cards.get(sa.card).and_then(|c| c.slots.get(sa.slot)).cloned() else {
            return;
        };
        let recipe = jei.cards[sa.card].recipe.clone();
        if let Some(w) = jei.window.as_mut() {
            let hold = match &mut w.hold {
                Some(h) if h.card == sa.card => h,
                other => other.insert(Hold {
                    card: sa.card,
                    recipe,
                    since: millis,
                    picks: Vec::new(),
                }),
            };
            step(&mut hold.picks, &slot.stacks, &slot.components, sa.index, by);
        }
        return;
    }
    if let Some(w) = jei.window.as_mut() {
        if dy > 0.0 {
            w.page = w.page.saturating_sub(1);
        } else if dy < 0.0 {
            w.page += 1;
        }
    }
}

/// The focus of the card stack under the pointer, its subtype included.
pub(crate) fn hovered_focus(jei: &Jei, at: [f32; 2]) -> Option<crate::view::Focus> {
    match jei.target_at(at) {
        Some(Target::Stack(k)) => Some(crate::view::Focus::Item(k)),
        Some(Target::Sub(k, json)) => Some(jei.focus_of(k, &json)),
        _ => None,
    }
}

pub(crate) fn hovered_fluid(jei: &Jei, at: [f32; 2]) -> Option<String> {
    match jei.target_at(at) {
        Some(Target::Fluid(f, _)) => Some(f),
        _ => None,
    }
}

#[allow(dead_code)]
pub(crate) fn role_name(r: Role) -> &'static str {
    match r {
        Role::Input => "input",
        Role::Output => "output",
        Role::Other => "other",
    }
}

// jeiA: stepping through a slot's alternatives and the links between a recipe's slots.

#[cfg(test)]
mod tests;
