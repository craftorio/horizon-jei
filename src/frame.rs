//! Each frame: the index, the actions the hooks queued, the list and the window drawn over the screen.

use super::*;

pub(crate) fn frame_pre(host: &mut dyn ClientHost, _event: &mut RenderFramePreEvent) {
    let _perf = perf::Timer::start(true);
    if !with(|j| j.in_world) {
        return;
    }
    let millis = host.millis();
    ensure_index(host, millis);
    sources::client::request(host, millis);
    // No display table yet: ask the server, every five seconds.
    if displays::DISPLAYS.lock().unwrap_or_else(|e| e.into_inner()).is_none()
        && with(|j| {
            let due = millis >= j.asked_displays + 5000;
            if due {
                j.asked_displays = millis;
            }
            due
        })
    {
        displays::request(host);
    }
    with(|j| {
        j.millis = millis;
        bookmarks::load(j, host);
        hidden::load(j, host);
        options::load(j, host);
    });
    let actions = with(|j| std::mem::take(&mut j.actions));
    for action in actions {
        match action {
            Action::Panel => show_panel(host),
            // The game's viewer transfer: the open mod menu's `menu_transfer` part first, then the crafting grid.
            Action::Transfer(recipe, max) => host.transfer_recipe_id(&recipe, max),
            // A mod's own screen: the mod's "+" sends its own payload (`api::register_screen_transfer`).
            Action::ScreenTransfer(transfer, recipe, max) => transfer(host, &recipe, max),
            Action::Check(list) => {
                for (display, recipe) in list {
                    // Horizon's dry run takes the recipe book's number: a recipe the player's book does not
                    // hold gets no check (its "+" still works, without the missing inputs marked).
                    let Some(book) = host.recipe_book_ids(&recipe).first().copied() else {
                        with(|j| j.unchecked.insert(display));
                        continue;
                    };
                    if let Some(check) = host.transfer_recipe_check(book) {
                        with(|j| j.checks.insert(display, check));
                    }
                }
            }
            Action::SaveBookmarks => with(|j| bookmarks::save(j, host)),
            Action::SaveHidden => with(|j| hidden::save(j, host)),
            Action::SaveOptions => with(|j| options::save(j, host)),
            Action::Ghost(accept, id, stack) => accept(host, id, &stack),
            // jeiA
            Action::Say(line) => {
                let _ = host.chat_line(Text::literal(line));
            }
        }
    }
}

pub(crate) fn panel_event(host: &mut dyn ClientHost, event: &mut PanelEventEvent<'_>) {
    if event.mod_id != ID {
        return;
    }
    // The list goes back while the game still dispatches the search: only then does an empty result keep the
    // panel and its search box (sent later, it took the panel away until the world was rejoined).
    if let PanelEvent::Search(text) = event.event {
        with(|j| j.search = text.clone());
        show_panel(host);
        return;
    }
    let act = match event.event {
        PanelEvent::Key { key, .. } => key_act(host, key),
        _ => None,
    };
    with(|j| match event.event {
        PanelEvent::Clicked { index, right } => {
            let Some((item, components)) = j.listed.get(*index as usize) else {
                return;
            };
            let item = *item;
            // A stack with components (a potion, a book, a mod's extra stack) opens on its subtype.
            let focus = j.focus_of(item, components);
            j.open(focus, *right);
        }
        PanelEvent::Search(text) => {
            j.search = text.clone();
        }
        PanelEvent::Key { stack, .. } => {
            if let Some(act) = act {
                // The stack's components come with it (a screen's slot, the creative screen's): a subtype finds
                // only its own recipes.
                let focus = j.focus_of(stack.item, &stack.components);
                act_on(j, act, focus);
            }
        }
        _ => {}
    });
}

/// Sends the item list, filtered by the search text, to the game's panel.
pub(crate) fn show_panel(host: &mut dyn ClientHost) {
    let listed = with(|j| {
        if !j.search.is_empty() {
            search::ensure_names(j, host);
        }
        let mut listed = search::filter(j, host, &j.search.clone());
        // Hidden ingredients are listed only in edit mode (on a red background there).
        if !j.edit_mode && !j.hidden.is_empty() {
            listed.retain(|(k, c)| !hidden::is_hidden(j, *k, c));
        }
        j.listed = listed.clone();
        j.listed_gen += 1;
        listed
    });
    // The panel reads components in the item syntax (`[k=v]`); JEI keeps them as JSON.
    // JEI draws the list itself (`list`), around other mods' panels: the game's panel is left empty.
    let _ = listed;
}

/// The even dark background in its place, then JEI's item list, both before the screen: the screen's own
/// tooltips (drawn with the screen) go over the list, as in Java JEI. JEI's window and its tooltips draw after
/// the screen (`screen_render_post`).
pub(crate) fn render_pre(host: &dyn ClientHost, event: &mut ScreenRenderPreEvent<'_>) -> Flow {
    let _perf = perf::Timer::start(false);
    if event.screen.id == "inventory" || event.screen.id == "creative" {
        let [w, h] = event.draw.size();
        event.draw.fill([0.0, 0.0, w, h], DIM);
        let screen = event.screen;
        // Asked before JEI's state is locked: the game's answer includes JEI's own `screen_exclusion_areas`.
        let t = std::time::Instant::now();
        let areas = extra_areas::areas(host, screen);
        perf::add(&perf::AREAS, t);
        with(|j| {
            if !j.in_world {
                return;
            }
            j.targets.clear();
            j.frame_areas.clone_from(&areas);
            if j.guide_open || j.hide_list {
                j.list = None;
                j.search_focus = false;
            } else {
                list::draw(j, host, &mut *event.draw, screen, &areas, screen.mouse);
            }
        });
    } else {
        // The window draws only over these screens (and a mod's own, which draws itself before the window):
        // another screen's tooltips stay.
        if event.screen.id != "mod" {
            *window::OPEN_RECT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
    Flow::Continue
}

/// The screen drawn: JEI's list, bar and window over it (the hook runs last of every mod's, see `lib.rs`).
pub(crate) fn render_post(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    let _perf = perf::Timer::start(false);
    let screen = event.screen;
    let container = screen.id == "inventory" || screen.id == "creative";
    // `jei::api::show` and `/jei show` wait for a container screen (or a mod's own screen, `api::show_stack`):
    // the chat a command came from closes first.
    let show = if container || screen.id == "mod" {
        api::with(|r| r.show.take())
    } else {
        None
    };
    // The "+" a mod offers on its own screen now (`api::register_screen_transfer`).
    let screen_plus = match host.mod_screen().filter(|_| screen.id == "mod") {
        Some(s) => api::screen_transfers(host, s),
        None => Vec::new(),
    };
    let guide_open = false;
    // While a list item is dragged: the mods' ghost targets here (`ghost`), asked before JEI's state is locked.
    let ghosts = if with(|j| j.list_press.is_some()) {
        ghost::targets(host, screen)
    } else {
        Vec::new()
    };
    // The areas the item list keeps clear of: this frame's, asked once before the screen (`screen_render_pre`): asking every mod again cost as much.
    let areas = if container {
        with(|j| j.frame_areas.clone())
    } else {
        Vec::new()
    };
    with(|j| {
        if !j.in_world {
            return;
        }
        // jeiA: a show that finds nothing yet waits for the index to be made again (the server's recipes and
        // sources arrive a few seconds into a world), and says so in chat if it still finds nothing.
        let now = j.millis;
        let gave_up = match show {
            Some((item, components, uses)) => j.ask_show(item, components, uses, now),
            None => j.try_show(now),
        };
        if let Some(line) = gave_up {
            j.actions.push(Action::Say(line));
        }
        j.screen_plus = screen_plus;
        j.creative = screen.id == "creative";
        // The open mod menu's type, for "+" on the categories a mod moves into it (`api::register_transfer`).
        if j.menu.as_deref() != screen.menu {
            j.menu = screen.menu.map(str::to_owned);
        }
        j.bar_rect = if container && !guide_open && !j.hide_bookmarks {
            bookmarks::rect(j, screen.rect, &areas)
        } else {
            None
        };
        j.screen_rect = container.then_some(screen.rect);
        j.guide_open = guide_open;
        // The list needs the index even when the server's recipes never arrived (`ensure_index`).
        if container {
            j.wants_index = true;
        }
        // A container screen's targets were cleared, and its list drawn, before the screen (`screen_render_pre`).
        if !container {
            j.targets.clear();
        }
        // JEI's own item list beside a container screen (`list`), around every extra area.
        // On the creative inventory too, as JEI's list is (beside its tabs, which the areas keep clear).
        // With the recipe window open, the screen under it (the creative tabs above it too) is dimmed as
        // inactive: Java JEI's recipes are a screen of their own, so nothing of the inventory shows.
        if container && j.window.is_some() {
            let [sx, sy, sw, sh] = screen.rect;
            event.draw.fill([sx - 4.0, sy - 36.0, sw + 8.0, sh + 72.0], 0xE010_1010);
        }
        if !container || guide_open {
            j.list = None;
            j.search_focus = false;
        }
        window::draw(j, host, &mut *event.draw, screen.mouse);
        // A list item dragged toward ghost targets: the targets outlined (the one under the pointer lit), the item
        // under the pointer, as Java JEI draws a drag.
        if !ghosts.is_empty()
            && let Some(stack) = list::pressed_stack(j)
        {
            let over = ghost::target_at(&ghosts, screen.mouse).map(|(g, _)| g);
            for (g, _) in &ghosts {
                let [x, y, w, h] = g.rect;
                let c = if over == Some(*g) { 0xFFFF_FF80 } else { 0xFF80_FF80 };
                for r in [
                    [x, y, w, 1.0],
                    [x, y + h - 1.0, w, 1.0],
                    [x, y, 1.0, h],
                    [x + w - 1.0, y, 1.0, h],
                ] {
                    event.draw.fill(r, c);
                }
                if over == Some(*g) {
                    event.draw.fill(g.rect, 0x40FF_FF80);
                }
            }
            event
                .draw
                .gui_draw_item_with(&stack, [screen.mouse[0] - 8.0, screen.mouse[1] - 8.0], None);
        }
        // The list's tooltip (the recipe window draws its own, over everything).
        if j.window.is_none()
            && j.list.as_ref().is_some_and(|l| state::inside(l.rect, screen.mouse))
            && matches!(
                j.target_at(screen.mouse),
                Some(state::Target::Stack(_) | state::Target::Sub(..) | state::Target::Fluid(..))
            )
        {
            window::tooltip(j, host, &mut *event.draw, screen.mouse);
        }
    });
    // `/jei areas`: outline every area the item list keeps clear of on this screen, for mod authors checking
    // what they register (`extra_areas`).
    if SHOW_AREAS.load(std::sync::atomic::Ordering::Relaxed) {
        let labelled = extra_areas::areas_labelled(host, screen);
        for ([x, y, w, h], who) in &labelled {
            let (x, y, w, h) = (*x, *y, *w, *h);
            let draw = &mut *event.draw;
            draw.fill([x, y, w, 1.0], 0xFFFF_4040);
            draw.fill([x, y + h - 1.0, w, 1.0], 0xFFFF_4040);
            draw.fill([x, y, 1.0, h], 0xFFFF_4040);
            draw.fill([x + w - 1.0, y, 1.0, h], 0xFFFF_4040);
            // Where it came from, so a stale or wrong area names its source.
            draw.text(who, [x + 2.0, y + 2.0], 0xFFFF_8080, true);
        }
        // The same once per change in the game log, for reports.
        let line = labelled
            .iter()
            .map(|(a, who)| format!("{who} [{:.0},{:.0},{:.0},{:.0}]", a[0], a[1], a[2], a[3]))
            .collect::<Vec<_>>()
            .join("; ");
        static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if *last != line {
            eprintln!("[jei] areas on {} ({}): {line}", screen.id, screen.menu.unwrap_or("-"));
            *last = line;
        }
    }
}
