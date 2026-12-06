//! One recipe card: its slots, wells, texts, sprites and the "+" button.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_card(
    jei: &mut Jei,
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    card: &Card,
    ci: usize,
    at: [f32; 2],
    h: f32,
    mouse: [f32; 2],
    checks: &mut Vec<(i32, String)>,
) {
    let [x, y] = at;
    // jeiA: a held recipe's slots stay at the time it was held and show its picks.
    let (time, picks) = match jei
        .window
        .as_ref()
        .and_then(|w| w.hold.as_ref())
        .filter(|h| h.card == ci)
    {
        Some(h) => (h.since, h.picks.clone()),
        None => (jei.millis, Vec::new()),
    };
    if let Some((sprite, uv, tex)) = &card.background {
        draw.sprite(sprite, *uv, [x, y, uv[2], uv[3]], None);
        let _ = tex;
    }
    for (sprite, uv, p) in &card.sprites_under {
        draw.sprite(sprite, *uv, [x + p[0], y + p[1], uv[2], uv[3]], None);
    }
    // "+": the server's dry run says what it would do; missing inputs are marked red.
    let mut missing: Vec<u32> = Vec::new();
    let mut plus = None;
    // A mod's own screen offers "+" for this category (`api::register_screen_transfer`): the mod answers the click.
    let screen_plus = crate::api::screen_transfer_for(&jei.screen_plus, &jei.categories[card.category].id);
    if screen_plus.is_some() {
        plus = Some((None, RecipeTransferResult::Moves));
    } else if card.transfer && !jei.creative {
        let display = displays::of(&card.recipe);
        let check = display.and_then(|d| {
            checks.push((d, card.recipe.clone()));
            jei.checks.get(&d)
        });
        plus = Some(match check {
            Some(check) => {
                if check.result == RecipeTransferResult::Missing {
                    missing = check.missing_cells.clone();
                }
                (display, check.result)
            }
            // No dry run answer: the recipe has no display number, or it is not in the player's book (Horizon's
            // dry run takes the book's number). "+" shows unchecked; the server's transfer answers the click.
            None => (None, RecipeTransferResult::Moves),
        });
    } else if let Some(menu) = jei
        .menu
        .clone()
        .filter(|menu| crate::api::transfers_into(menu, &jei.categories[card.category].id))
    {
        // A mod moves this category into the open menu (`menu_transfer`). The server's part answers the click; the
        // mod's client-side dry run (`api::register_transfer_state`), if it has one, marks the cells and the tooltip.
        let _ = menu;
        plus = Some((None, RecipeTransferResult::Moves));
    }
    // The open mod menu's own dry run of "+" (`api::register_transfer_state`), whichever way "+" came: a mod menu's
    // category, or the game's transfer into a mod menu that takes crafting recipes (AE2's crafting terminal).
    jei.plus_states.remove(&card.recipe);
    if plus.is_some()
        && screen_plus.is_none()
        && let Some(menu) = jei.menu.clone()
        && let Some(state_fn) = crate::api::transfer_state_for(&menu)
    {
        let category = jei.categories[card.category].id.clone();
        let cells: Vec<crate::api::TransferCell> = card
            .slots
            .iter()
            .filter(|s| s.role == Role::Input && !s.stacks.is_empty())
            .filter_map(|s| {
                Some(crate::api::TransferCell {
                    cell: s.cell?,
                    items: s.stacks.iter().map(|(k, _)| *k).collect(),
                })
            })
            .collect();
        if let Some(state) = state_fn(host, &menu, &category, &cells) {
            jei.plus_states.insert(card.recipe.clone(), state);
        }
    }
    let marks: Vec<(u32, u32)> = jei
        .plus_states
        .get(&card.recipe)
        .map(|s| s.marks.clone())
        .unwrap_or_default();
    // JEI marks the missing ingredients only while the pointer is on "+".
    let plus_rect = [x + card.size[0] + PAD + 3.0, y + h + PAD - 13.0, 13.0, 13.0];
    let on_plus = plus.is_some() && inside(plus_rect, mouse);
    if !on_plus {
        missing.clear();
    }
    for (si, s) in card.slots.iter().enumerate() {
        let sx = [x + s.at[0] - 1.0, y + s.at[1] - 1.0];
        if s.big {
            big_frame(draw, [sx[0] - 4.0, sx[1] - 4.0]);
        } else if !card.frameless {
            slot_frame(draw, sx);
        }
        if s.cell.is_some_and(|c| missing.contains(&c)) && !s.stacks.is_empty() {
            draw.fill([sx[0] + 1.0, sx[1] + 1.0, 16.0, 16.0], 0x80FF_0000);
        }
        if on_plus
            && !s.stacks.is_empty()
            && let Some(&(_, colour)) = s.cell.and_then(|c| marks.iter().find(|(m, _)| *m == c))
        {
            draw.fill([sx[0] + 1.0, sx[1] + 1.0, 16.0, 16.0], colour);
        }
        // jeiA: the stack shown is the recipe's pick when it holds one, else the cycle's; the tooltip, R/U and "+"
        // all take that one.
        let index = shown_index(&s.stacks, &s.components, time, &picks);
        let json = index
            .and_then(|i| s.components.get(i))
            .filter(|c| !c.is_empty())
            .cloned();
        let now = index.map(|i| s.stacks[i]);
        if let Some(i) = index {
            jei.slots_at.push(SlotAt {
                rect: [sx[0], sx[1], SLOT, SLOT],
                card: ci,
                slot: si,
                index: i,
                count: s.stacks.len(),
            });
        }
        if let (Some((item, count)), Some(json)) = (now, json) {
            // A stack with components (a subtype): drawn as itself, and its focus is its subtype.
            if let Some(stack) = crate::api::stack_with(item, count, &json) {
                draw.gui_draw_item_with(&stack, [sx[0] + 1.0, sx[1] + 1.0], None);
            }
            jei.targets.push(([sx[0], sx[1], SLOT, SLOT], Target::Sub(item, json)));
        } else if let Some((item, count)) = now {
            match ItemStack::new(item, count.max(1)) {
                Some(stack) if count > 1 => draw.gui_draw_item_with(&stack, [sx[0] + 1.0, sx[1] + 1.0], None),
                _ => {
                    draw.item(item, [sx[0] + 1.0, sx[1] + 1.0], 16.0);
                }
            }
            jei.targets.push(([sx[0], sx[1], SLOT, SLOT], Target::Stack(item)));
        }
        if let Some(c) = s.chance.filter(|c| *c < 1.0) {
            // Short, as JER writes them: whole percents from 10 up, one decimal under.
            let pct = c * 100.0;
            let t = if pct >= 9.95 {
                format!("{pct:.0}%")
            } else if pct >= 0.95 {
                format!("{pct:.1}%")
            } else if pct >= 0.1 {
                format!("{pct:.1}%").trim_start_matches('0').to_owned()
            } else {
                "<.1%".to_owned()
            };
            let tw = draw.text_width(&t);
            draw.text(&t, [sx[0] + ((18.0 - tw) / 2.0).floor(), sx[1] + 19.0], TEXT, false);
        }
    }
    for wl in &card.wells {
        let [wx, wy, ww, wh] = wl.rect;
        let (wx, wy) = (x + wx, y + wy);
        if !wl.bare {
            draw.fill([wx - 1.0, wy - 1.0, ww + 2.0, wh + 2.0], 0xFF37_3737);
            draw.fill([wx, wy, ww, wh], 0xFF8B_8B8B);
        }
        // The fluid's own texture, tiled up from the bottom to its share of the well in squares (the host draws a
        // fluid only square): rows as tall as what is left (16 at most), each row's squares edge to edge.
        let filled = (wh * (wl.amount as f32 / wl.capacity as f32).min(1.0)).max(1.0).round();
        let mut yy = wy + wh;
        while yy > wy + wh - filled + 0.01 {
            let step = (yy - (wy + wh - filled)).min(16.0);
            let mut xx = wx;
            while xx < wx + ww - 0.01 {
                let size = (wx + ww - xx).min(step);
                // A square narrower than the row (the row's last) is drawn as a column of squares.
                let mut ty = yy - size;
                loop {
                    // The top square overlaps the one under it rather than spill out of the row.
                    draw.fluid(&wl.fluid, [xx, ty.max(yy - step)], size);
                    if ty <= yy - step + 0.01 {
                        break;
                    }
                    ty -= size;
                }
                xx += size;
            }
            yy -= step;
        }
        if let Some((sprite, uv)) = &wl.overlay {
            draw.sprite(sprite, *uv, [wx, wy, ww, wh], None);
        }
        jei.targets
            .push(([wx, wy, ww, wh], Target::Fluid(wl.fluid.clone(), wl.amount)));
    }
    for (item, p) in &card.icons {
        draw.item(*item, [x + p[0], y + p[1]], 16.0);
    }
    // The arrow under the animations: a furnace's fill (`animations`) draws over it, as Java JEI's does.
    if let Some(a) = card.arrow {
        recipe_arrow(draw, [x + a[0] + 1.0, y + a[1]]);
        // The bookmark key over the arrow bookmarks this recipe (Java JEI's recipe bookmarks).
        jei.targets.push(([x + a[0], y + a[1], 24.0, 17.0], Target::Card(ci)));
    }
    for (sprite, uv, p, period) in &card.animated {
        let shown = ((jei.millis % *period as u64) as f32 / *period as f32 * uv[2]).floor();
        if shown > 0.0 {
            draw.sprite(
                sprite,
                [uv[0], uv[1], shown, uv[3]],
                [x + p[0], y + p[1], shown, uv[3]],
                None,
            );
        }
    }
    for a in &card.animations {
        if let Some((uv, off)) = a.part(jei.millis) {
            draw.sprite(
                &a.sprite,
                uv,
                [x + a.at[0] + off[0], y + a.at[1] + off[1], uv[2], uv[3]],
                None,
            );
        }
    }
    for ct in &card.cycle_texts {
        if let Some((t, colour, shadow)) = ct.current(jei.millis) {
            // A bare translation key ("hostilenetworks.tier.superior") is translated too.
            let text = if !t.starts_with(['\u{1}', '\u{2}']) && !t.contains(char::is_whitespace) {
                host.translate(t).unwrap_or_else(|| t.clone())
            } else {
                text_of(host, t)
            };
            let tw = draw.text_width(&text);
            let dx = match ct.align {
                crate::api::Align::Left => 0.0,
                crate::api::Align::Center => (tw / 2.0).floor(),
                crate::api::Align::Right => tw,
            };
            draw.text(&text, [x + ct.at[0] - dx, y + ct.at[1]], *colour, *shadow);
        }
    }
    for (p, t, colour) in &card.centered {
        let text = text_of(host, t);
        let tw = draw.text_width(&text);
        draw.text(&text, [x + p[0] - (tw / 2.0).floor(), y + p[1]], *colour, false);
    }
    for (sprite, uv, p) in &card.sprites {
        draw.sprite(sprite, *uv, [x + p[0], y + p[1], uv[2], uv[3]], None);
    }
    if card.shapeless {
        let ix = x + card.size[0] - 6.0;
        shapeless_icon(draw, [ix, y - PAD + 2.0]);
        // The word beside the icon, so it reads without a hover.
        let word = tr(host, "jei.tooltip.shapeless.recipe", "Shapeless");
        let tw = draw.text_width(&word);
        draw.text(&word, [ix - tw - 2.0, y - PAD + 1.0], 0xFF80_8080, false);
    }
    let mut info_y = y + 24.0;
    for (p, t, colour) in &card.texts {
        // A wrapped line (`"wrap"` / `RecipeDef::text_wrapped`): split at the card's width, optionally centred.
        if let Some(rest) = t.strip_prefix(['\u{4}', '\u{5}']) {
            let centered = t.starts_with('\u{5}');
            let text = text_of(host, rest);
            let width = if centered { card.size[0] } else { card.size[0] - p[0] };
            for (i, line) in wrap(draw, &text, width).into_iter().enumerate() {
                let lx = if centered {
                    x + ((card.size[0] - draw.text_width(&line)) / 2.0).floor()
                } else {
                    x + p[0]
                };
                draw.text(&line, [lx, y + p[1] + 10.0 * i as f32], *colour, false);
            }
            continue;
        }
        let text = text_of(host, t);
        if t.starts_with('\u{1}') {
            for line in wrap(draw, &text, card.size[0]) {
                draw.text(&line, [x, info_y], *colour, false);
                info_y += 10.0;
            }
        } else {
            // A line wider than the card (a long loot table's name) ends in "…" at its edge; the whole line shows
            // under the pointer.
            let room = card.size[0] - p[0];
            if draw.text_width(&text) <= room {
                draw.text(&text, [x + p[0], y + p[1]], *colour, false);
            } else {
                let mut cut: String = text.clone();
                while !cut.is_empty() && draw.text_width(&format!("{cut}…")) > room {
                    cut.pop();
                }
                draw.text(&format!("{}…", cut.trim_end()), [x + p[0], y + p[1]], *colour, false);
                jei.targets.push((
                    [x + p[0], y + p[1] - 1.0, room, 10.0],
                    Target::Hover(vec![text.clone()]),
                ));
            }
        }
    }
    if let Some(g) = &card.graph {
        draw_graph(draw, g, [x, y], mouse, &mut jei.targets);
    }
    if let Some((kind, snbt, r)) = &card.entity {
        let rect = [x + r[0], y + r[1], x + r[0] + r[2], y + r[1] + r[3]];
        let data = mod_api::Compound::new();
        let entity = if snbt.is_empty() {
            GuiEntity::kind(kind.clone())
        } else {
            GuiEntity::with_data(kind.clone(), crate::sources::client::snbt(snbt).unwrap_or(data))
        };
        // Feet a little above the box's bottom (small mobs' legs stay in), the tallest mobs still fit.
        let size = (r[3] * 0.34).max(8.0);
        let _ = draw.entity(&entity, GuiEntityView::new(rect, size, -0.35, GuiEntityLook::At(mouse)));
    }
    for (r, lines) in &card.hovers {
        jei.targets
            .push(([x + r[0], y + r[1], r[2], r[3]], Target::Hover(lines.clone())));
    }
    if let Some((display, result)) = plus {
        let r = plus_rect;
        let state = jei.plus_states.get(&card.recipe);
        let ok = result == RecipeTransferResult::Moves;
        let usable = (ok || result == RecipeTransferResult::Missing) && !state.is_some_and(|s| s.blocked);
        button(draw, r, inside(r, mouse) && usable, usable);
        if let Some(tint) = state.and_then(|s| s.tint).filter(|_| usable) {
            draw.fill([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.0], tint);
        }
        let tw = draw.text_width("+");
        draw.text(
            "+",
            [r[0] + ((r[2] - tw) / 2.0).floor() + 0.5, r[1] + 3.0],
            if usable { 0xFFFF_FFFF } else { 0xFFA0_A0A0 },
            true,
        );
        jei.targets
            .push((r, Target::Plus(display, card.recipe.clone(), screen_plus)));
    }
}
