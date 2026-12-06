//! The `/jei` client commands.

use super::*;

/// `/jei` alone: the commands, one line (`jei.commands.help`, this when no language has it).
pub(crate) const COMMANDS_HELP: &str =
    "JEI: /jei show <item>, /jei uses <item>, /jei search <text>, /jei bookmarks clear";

pub(crate) fn register(_host: &mut dyn ClientHost, event: &mut RegisterClientCommandsEvent<'_>) {
    for usage in [
        "jei",
        "jei debug",
        "jei search [text:text]",
        "jei show <item:item>",
        "jei uses <item:item>",
        "jei why <item:item>",
        "jei areas",
        "jei edit",
        "jei perf",
        "jei bookmarks clear",
    ] {
        // jeiA: why
        event.commands.push(Command::new(usage));
    }
}

/// The `/jei ...` commands, as typed: Horizon's client commands run here, not in a closure of the `Command`.
pub(crate) fn run(host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
    jei_command(host, event.command)
}

/// `/jei search <text>` sets the panel's filter as typing in its box does; `/jei show|uses <item>` opens the
/// window when a container screen is next open; `/jei bookmarks clear`.
pub(crate) fn jei_command(_host: &mut dyn ClientHost, line: &str) -> Flow {
    let line = line.trim_start_matches('/');
    // `jei` and its words only, not another command that starts with the letters (`jeiextra`).
    let Some(rest) = line.strip_prefix("jei").filter(|r| r.is_empty() || r.starts_with(' ')) else {
        return Flow::Continue;
    };
    let rest = rest.trim();
    if let Some(text) = rest.strip_prefix("search") {
        with(|j| {
            j.set_search(text.trim().to_owned());
            j.actions.push(Action::Panel);
        });
    } else if let Some(item) = rest.strip_prefix("show ").or_else(|| rest.strip_prefix("uses ")) {
        let id = item.trim();
        let id = if id.contains(':') {
            id.to_owned()
        } else {
            format!("minecraft:{id}")
        };
        api::show(&id, rest.starts_with("uses"));
    } else if let Some(item) = rest.strip_prefix("why ") {
        // jeiA: why R or U finds (or doesn't find) an item: its key, the cards that make and use it by category.
        let id = item.trim();
        let id = if id.contains(':') {
            id.to_owned()
        } else {
            format!("minecraft:{id}")
        };
        let line = with(|j| why(j, &id));
        for l in line {
            let _ = _host.chat_line(Text::literal(l));
        }
    } else if rest == "edit" {
        // Java JEI's edit mode: hidden items listed again, Ctrl-click hides or shows one.
        let on = with(|j| {
            j.edit_mode = !j.edit_mode;
            j.actions.push(Action::Panel);
            j.edit_mode
        });
        let key = if on { "jei.edit.on" } else { "jei.edit.off" };
        let fallback = if on {
            "JEI edit mode: Ctrl-click hides an item or shows it again, Ctrl-Shift-click every stack of it"
        } else {
            "JEI edit mode off"
        };
        let _ = _host.chat_line(Text::literal(
            _host.translate(key).unwrap_or_else(|| fallback.to_owned()),
        ));
    } else if rest == "perf" {
        // JEI's own time per frame since the last `/jei perf` (frame hook + screen draw hooks).
        let (frames, nanos, worst, items, areas) = perf::take();
        let per = |n: u64| {
            if frames == 0 {
                0.0
            } else {
                n as f64 / frames as f64 / 1000.0
            }
        };
        let line = format!(
            "[jei] perf: {:.3} us per frame over {frames} frames (worst hook {:.3} ms; item draws {:.3} us, extra areas {:.3} us)",
            per(nanos),
            worst as f64 / 1e6,
            per(items),
            per(areas)
        );
        eprintln!("{line}");
        let _ = _host.chat_line(Text::literal(line));
    } else if rest == "areas" {
        // Outlines, on every screen, the areas JEI's item list keeps clear of (`extra_areas`); again to stop.
        let on = !SHOW_AREAS.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
        let _ = _host.chat_line(Text::literal(format!("[jei] extra areas outlined: {on}")));
    } else if rest == "debug" {
        // What "+" needs, for testing: the server's display table and the window's answers.
        let table = displays::DISPLAYS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|m| m.len());
        let table_id = displays::of("minecraft:crafting_table");
        let line = with(|j| {
            format!(
                "[jei] items {} cards {} categories {} types {} displays {:?} ({}) crafting_table {:?} checks {:?}",
                j.items.len(),
                j.cards.len(),
                j.categories.len(),
                displays::types(),
                table,
                displays::LAST.lock().unwrap_or_else(|e| e.into_inner()),
                table_id,
                j.checks.iter().map(|(k, v)| (*k, v.result)).collect::<Vec<_>>()
            )
        });
        // Cards per category, and how many recipes the client lists per vanilla type.
        let per = with(|j| {
            j.categories
                .iter()
                .enumerate()
                .map(|(i, c)| format!("{} {}", c.id, j.cards.iter().filter(|k| k.category == i).count()))
                .collect::<Vec<_>>()
                .join(", ")
        });
        let _ = _host.chat_line(Text::literal(format!("[jei] cards: {per}")));
        // The open window's cards and what decides their "+".
        let plus = with(|j| {
            let shown: Vec<String> = j
                .window
                .as_ref()
                .map(|w| {
                    w.tabs
                        .iter()
                        .flat_map(|(_, cards)| cards.iter().take(2))
                        .copied()
                        .collect::<Vec<usize>>()
                })
                .unwrap_or_default()
                .iter()
                .map(|ci| format!("{} transfer {}", j.cards[*ci].recipe, j.cards[*ci].transfer))
                .collect();
            format!("[jei] plus: creative {} menu {:?} cards {shown:?}", j.creative, j.menu)
        });
        let _ = _host.chat_line(Text::literal(plus));
        let kinds = ["minecraft:crafting", "minecraft:smithing", "minecraft:smelting"]
            .iter()
            .map(|k| format!("{k} {}", _host.recipes_of_type(k).len()))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = _host.chat_line(Text::literal(format!("[jei] recipes: {kinds}")));
        let _ = _host.chat_line(Text::literal(format!("[jei] {}", sources::client::status())));
        // Other mods' extra stacks (`api::register_extra_stacks`): how many functions, stacks and entries.
        let extras = with(|j| {
            let with_components = j.items.iter().filter(|(_, c)| !c.is_empty()).count();
            format!(
                "[jei] extra stacks: {} functions gave {} at the last index; entries {} ({} with components, {} named)",
                j.extra_counts.0,
                j.extra_counts.1,
                j.items.len(),
                with_components,
                j.extra_names.len()
            )
        });
        let _ = _host.chat_line(Text::literal(extras));
        let _ = _host.chat_line(Text::literal(line));
    } else if rest.is_empty() {
        // `/jei`: the commands menu (`assets/jei/commands/`). JEI's commands are the client's own, so every player
        // may run them: level 0.
        // Sunrise opens GuideME's commands menu here; the Horizon port has no GuideME and lists them in chat.
        let help = tr(_host, "jei.commands.help", COMMANDS_HELP);
        let _ = _host.chat_line(Text::literal(help));
    } else if rest == "bookmarks clear" {
        with(|j| {
            j.bookmarks.clear();
            j.bookmark_recipes.clear();
            j.actions.push(Action::SaveBookmarks);
        });
    } else {
        return Flow::Continue;
    }
    Flow::Cancel
}

/// `/jei why <item>`: whether JEI knows the item, and the cards that make and use it by category. // jeiA
pub(crate) fn why(j: &state::Jei, id: &str) -> Vec<String> {
    let Some(k) = j.ids.get(id).copied() else {
        return vec![format!("[jei] {id}: not an item this client knows")];
    };
    let count = |make: bool| -> String {
        let mut per: Vec<(String, usize)> = Vec::new();
        for c in j.cards.iter().filter(|c| if make { c.makes(k) } else { c.uses(k) }) {
            let cat = j.categories.get(c.category).map(|c| c.id.clone()).unwrap_or_default();
            match per.iter_mut().find(|(n, _)| *n == cat) {
                Some((_, n)) => *n += 1,
                None => per.push((cat, 1)),
            }
        }
        if per.is_empty() {
            "none".to_owned()
        } else {
            per.iter()
                .map(|(c, n)| format!("{c} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let made = count(true);
    let used = count(false);
    vec![
        format!("[jei] {id}: made by {made}"),
        format!("[jei] {id}: used by {used}"),
        format!(
            "[jei] index {:?}, {} cards, waiting show {:?}",
            j.built,
            j.cards.len(),
            j.pending_show.as_ref().map(|p| &p.item)
        ),
    ]
}
