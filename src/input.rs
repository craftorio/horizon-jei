//! The mouse and typed characters over a screen: the list, the bookmark bar and the recipe window take them first.

use super::*;

pub(crate) fn pressed(host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
    if overlay_screen(event.screen.id) {
        return Flow::Continue;
    }
    let shift = host.modifiers().shift();
    let ctrl = host.modifiers().control();
    let at = event.screen.mouse;
    with(|j| {
        // JEI's own item list: its items, page buttons and search box.
        if list::press(j, at, event.button, shift, ctrl) {
            return Flow::Cancel;
        }
        if j.window.is_some() {
            let over_window = j.window_rect.is_some_and(|r| state::inside(r, at));
            if !over_window {
                // The item panel and the bookmarks stay live under JEI's window, as JEI's list does beside its
                // recipe screen: a click there shows that item's recipes in the open window (the panel's click
                // comes back as `panel_event`), and only a click on nothing closes it.
                if bookmarks::press(j, at, event.button, shift) {
                    return Flow::Cancel;
                }
                if j.screen_rect.is_some_and(|s| at[0] >= s[0] + s[2]) {
                    return Flow::Continue;
                }
            }
            window::click(j, at, event.button, shift);
            j.swallow_release = true;
            return Flow::Cancel;
        }
        if bookmarks::press(j, at, event.button, shift) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    })
}

pub(crate) fn released(_host: &dyn ClientHost, event: &mut ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
    if overlay_screen(event.screen.id) {
        return Flow::Continue;
    }
    let at = event.screen.mouse;
    // A list item dragged onto a mod's ghost target (`ghost`): asked before JEI's state is locked, as a mod's
    // function may call JEI's API.
    let ghosts = if with(|j| j.list_press.is_some()) {
        ghost::targets(_host, event.screen)
    } else {
        Vec::new()
    };
    with(|j| {
        if let Some((g, accept)) = ghost::target_at(&ghosts, at)
            && let Some(stack) = list::pressed_stack(j)
        {
            j.list_press = None;
            j.actions.push(Action::Ghost(accept, g.id, stack));
            return Flow::Cancel;
        }
        if list::release(j, at) {
            return Flow::Cancel;
        }
        if bookmarks::release(j, at) {
            return Flow::Cancel;
        }
        if std::mem::take(&mut j.swallow_release) {
            return Flow::Cancel;
        }
        // A release over the item panel goes to it, as its press did.
        let on_panel =
            j.window_rect.is_none_or(|r| !state::inside(r, at)) && j.screen_rect.is_some_and(|s| at[0] >= s[0] + s[2]);
        if j.window.is_some() && !on_panel {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    })
}

pub(crate) fn dragged(_host: &dyn ClientHost, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
    if overlay_screen(event.screen.id) {
        return Flow::Continue;
    }
    with(|j| {
        if j.window.is_some() || j.dragging.is_some() || j.list_press.is_some() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    })
}

pub(crate) fn scrolled(_host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
    if overlay_screen(event.screen.id) {
        return Flow::Continue;
    }
    with(|j| {
        if list::scroll(j, event.scroll[1], event.screen.mouse) {
            return Flow::Cancel;
        }
        if j.window.is_none() {
            return Flow::Continue;
        }
        window::scroll(j, event.scroll[1], event.screen.mouse); // jeiA: the wheel over a slot steps it
        Flow::Cancel
    })
}

pub(crate) fn typed(_host: &dyn ClientHost, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
    if overlay_screen(event.screen.id) {
        return Flow::Continue;
    }
    with(|j| {
        if list::typed(j, event.c) || j.window.is_some() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    })
}
