//! What JEI's state does: open and close the window, find a focus's recipes and uses, the bookmarks.

use super::*;

impl Jei {
    /// A new search: the list shows its first page of matches (made again on the next frame, `Action::Panel`).
    pub(crate) fn set_search(&mut self, text: String) {
        if self.search != text {
            self.search = text;
            self.list_page = 0;
            self.actions.push(Action::Panel);
        }
    }

    pub(crate) fn target_at(&self, at: [f32; 2]) -> Option<Target> {
        self.targets
            .iter()
            .rev()
            .find(|(r, _)| inside(*r, at))
            .map(|(_, t)| t.clone())
    }

    /// The focus a stack gives: its item, or its item and subtype when the item has one registered and the stack
    /// carries that component.
    pub(crate) fn focus_of(&self, item: ItemKey, components: &str) -> Focus {
        if let Some(component) = self.subtypes.get(&item)
            && let Some(value) = crate::api::component_value(components, component)
        {
            return Focus::Sub(item, component.clone(), value);
        }
        Focus::Item(item)
    }

    /// The window for a focus, or None when nothing makes or uses it.
    pub(crate) fn window_for(&self, focus: Focus, uses: bool) -> Option<Window> {
        let mut tabs: Vec<(usize, Vec<usize>)> = Vec::new();
        let mut push = |cat: usize, card: usize| match tabs.iter_mut().find(|(c, _)| *c == cat) {
            Some((_, list)) => list.push(card),
            None => tabs.push((cat, vec![card])),
        };
        match &focus {
            Focus::Category(cat) => {
                for (i, c) in self.cards.iter().enumerate().filter(|(_, c)| c.category == *cat) {
                    push(c.category, i);
                }
            }
            Focus::Item(item) => {
                // U on a station opens its categories whole first (JEI's catalyst lookup).
                if uses {
                    for (ci, cat) in self.categories.iter().enumerate() {
                        if cat.catalysts.contains(item) {
                            for (i, _) in self.cards.iter().enumerate().filter(|(_, c)| c.category == ci) {
                                push(ci, i);
                            }
                        }
                    }
                }
                let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
                if uses {
                    for (ci, cat) in self.categories.iter().enumerate() {
                        if cat.catalysts.contains(item) {
                            seen.extend(
                                self.cards
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, c)| c.category == ci)
                                    .map(|(i, _)| i),
                            );
                        }
                    }
                }
                for (i, c) in self.cards.iter().enumerate() {
                    let hit = if uses { c.uses(*item) } else { c.makes(*item) };
                    if hit && !seen.contains(&i) {
                        push(c.category, i);
                    }
                }
            }
            Focus::Sub(item, component, value) => {
                // As an item, but only the cards with a stack of the same subtype (JEI's subtype interpreter).
                if uses {
                    for (ci, cat) in self.categories.iter().enumerate() {
                        if cat.catalysts.contains(item) {
                            for (i, _) in self.cards.iter().enumerate().filter(|(_, c)| c.category == ci) {
                                push(ci, i);
                            }
                        }
                    }
                }
                for (i, c) in self.cards.iter().enumerate() {
                    let station = uses && self.categories[c.category].catalysts.contains(item);
                    if !station && c.has_sub(uses, *item, component, value) {
                        push(c.category, i);
                    }
                }
            }
            Focus::Fluid(fluid) => {
                for (i, c) in self.cards.iter().enumerate() {
                    if if uses {
                        c.uses_fluid(fluid)
                    } else {
                        c.makes_fluid(fluid)
                    } {
                        push(c.category, i);
                    }
                }
            }
            Focus::Recipe(id) => {
                for (i, c) in self
                    .cards
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| !id.is_empty() && c.recipe == *id)
                {
                    push(c.category, i);
                }
            }
        }
        // Categories in their own order (vanilla's first), as JEI sorts its tabs.
        // U on a station shows its own categories first, as JEI's catalyst lookup does.
        let station = |cat: usize| match &focus {
            Focus::Item(item) | Focus::Sub(item, _, _) if uses => !self.categories[cat].catalysts.contains(item),
            _ => true,
        };
        tabs.sort_by_key(|(c, _)| (station(*c), *c));
        (!tabs.is_empty()).then_some(Window {
            focus,
            uses,
            tabs,
            tab: 0,
            page: 0,
            hold: None,
        }) // jeiA: hold
    }

    /// Opens the window on a focus; the one open now goes on the history (Backspace).
    pub(crate) fn open(&mut self, focus: Focus, uses: bool) -> bool {
        let Some(w) = self.window_for(focus, uses) else {
            return false;
        };
        if let Some(old) = self.window.take() {
            self.history.push(old);
            if self.history.len() > 64 {
                self.history.remove(0);
            }
        }
        self.window = Some(w);
        true
    }

    /// The open window and its history after the index was made again (a resource reload, the server's recipes or
    /// sources arriving): each found again for the new cards, on the same category (by id) and page when it is
    /// still there. One whose focus finds nothing now goes. Making the index used to close the window, so a window
    /// opened in the frames before the server's data arrived (`/jei show` right after joining) vanished. // jeiA
    pub(crate) fn reopen_after_rebuild(&mut self, old: &[Category]) {
        let again = |j: &Jei, w: &Window| -> Option<Window> {
            let focus = match &w.focus {
                Focus::Category(c) => {
                    let id = &old.get(*c)?.id;
                    Focus::Category(j.categories.iter().position(|n| n.id == *id)?)
                }
                f => f.clone(),
            };
            let mut n = j.window_for(focus, w.uses)?;
            // The held recipe stays held: its card found again by recipe id. // jeiA
            n.hold = w.hold.as_ref().and_then(|h| {
                let card = j
                    .cards
                    .iter()
                    .position(|c| !h.recipe.is_empty() && c.recipe == h.recipe)?;
                Some(Hold { card, ..h.clone() })
            });
            let tab_id = w.tabs.get(w.tab).and_then(|(c, _)| old.get(*c)).map(|c| c.id.as_str());
            if let Some(t) = tab_id.and_then(|id| n.tabs.iter().position(|(c, _)| j.categories[*c].id == id)) {
                n.tab = t;
                n.page = w.page;
            }
            Some(n)
        };
        self.window = self.window.take().and_then(|w| again(self, &w));
        let history = std::mem::take(&mut self.history);
        self.history = history.iter().filter_map(|w| again(self, w)).collect();
    }

    /// Asks for a show (`/jei show`, a mod's `api::show`): it opens now, or waits for the index to be made again
    /// (`try_show`). // jeiA
    pub(crate) fn ask_show(&mut self, item: String, components: String, uses: bool, now: u64) -> Option<String> {
        self.pending_show = Some(PendingShow {
            item,
            components,
            uses,
            since: now,
            built: None,
        });
        self.try_show(now)
    }

    /// The waiting show, tried again when the index changed since it last failed (or the first time): opened, kept
    /// waiting, or after `SHOW_WAIT` given up with the line to say. // jeiA
    pub(crate) fn try_show(&mut self, now: u64) -> Option<String> {
        let p = self.pending_show.take()?;
        let late = now.saturating_sub(p.since) >= SHOW_WAIT;
        if p.built.is_some() && p.built == self.built && !late {
            self.pending_show = Some(p);
            return None;
        }
        if let Some(k) = self.ids.get(&p.item).copied() {
            let focus = self.focus_of(k, &p.components);
            if self.open(focus, p.uses) {
                return None;
            }
        }
        if late {
            let what = if p.uses { "uses" } else { "recipes" };
            return Some(if self.ids.contains_key(&p.item) {
                format!("[jei] No {what} for {}", p.item)
            } else {
                format!("[jei] Unknown item {}", p.item)
            });
        }
        self.pending_show = Some(PendingShow { built: self.built, ..p });
        None
    }

    pub(crate) fn close(&mut self) {
        self.window = None;
        self.history.clear();
    }

    pub(crate) fn toggle_bookmark(&mut self, item: ItemKey) {
        self.toggle_bookmark_of(item, "");
    }

    /// A bookmark of `item` for recipe `recipe` (empty: the item itself) added, or taken away when there.
    pub(crate) fn toggle_bookmark_of(&mut self, item: ItemKey, recipe: &str) {
        self.bookmark_recipes.resize(self.bookmarks.len(), String::new());
        match (0..self.bookmarks.len()).find(|&i| self.bookmarks[i] == item && self.bookmark_recipes[i] == recipe) {
            Some(i) => self.remove_bookmark(i),
            None => {
                self.bookmarks.push(item);
                self.bookmark_recipes.push(recipe.to_owned());
            }
        }
        self.actions.push(Action::SaveBookmarks);
    }

    /// Bookmark `i` taken away (its recipe with it).
    pub(crate) fn remove_bookmark(&mut self, i: usize) {
        self.bookmark_recipes.resize(self.bookmarks.len(), String::new());
        if i < self.bookmarks.len() {
            self.bookmarks.remove(i);
            self.bookmark_recipes.remove(i);
        }
    }

    /// What bookmark `i` opens: its recipe, or its item.
    pub(crate) fn bookmark_focus(&self, i: usize) -> Option<Focus> {
        let item = *self.bookmarks.get(i)?;
        Some(match self.bookmark_recipes.get(i).filter(|r| !r.is_empty()) {
            Some(r) => Focus::Recipe(r.clone()),
            None => Focus::Item(item),
        })
    }

    /// The recipe bookmark for card `card`: its first output's item and the recipe's id. None for a card with no
    /// recipe id (a generated card: fuel, composting) or no output.
    pub(crate) fn recipe_bookmark_of(&self, card: usize) -> Option<(ItemKey, String)> {
        let c = self.cards.get(card).filter(|c| !c.recipe.is_empty())?;
        let out = c
            .slots
            .iter()
            .find(|s| s.role == crate::view::Role::Output)
            .and_then(|s| s.stacks.first())?
            .0;
        Some((out, c.recipe.clone()))
    }
}
