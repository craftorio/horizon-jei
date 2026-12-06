//! Text in the window: translated lines, wrapping, a card's height, amounts and the tooltip.

use super::*;

pub(crate) fn text_of(host: &dyn ClientHost, raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix('\u{2}') {
        let mut parts = rest.split('\u{3}');
        let key = parts.next().unwrap_or("");
        let args: Vec<&str> = parts.filter(|a| !a.is_empty()).collect();
        let mut text = host.translate(key).unwrap_or_else(|| key.to_owned());
        for (i, a) in args.iter().enumerate() {
            // An argument marked `\u{1}` is a translation key of its own (text_tr / tr_args).
            let a = match a.strip_prefix('\u{1}') {
                Some(k) => host.translate(k).unwrap_or_else(|| k.to_owned()),
                None => (*a).to_owned(),
            };
            // Vanilla's positional `%1$s` as well as `%s`.
            let positional = format!("%{}$s", i + 1);
            if text.contains(&positional) {
                text = text.replace(&positional, &a);
            } else {
                text = text.replacen("%s", &a, 1);
            }
        }
        text
    } else if let Some(key) = raw.strip_prefix('\u{1}') {
        host.translate(key).unwrap_or_else(|| key.to_owned())
    } else {
        raw.to_owned()
    }
}

/// Words wrapped to a width.
pub(crate) fn wrap(draw: &dyn DrawContext, text: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if draw.text_width(&candidate) > width && !line.is_empty() {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = candidate;
            }
        }
        lines.push(line);
    }
    lines
}

pub(crate) fn card_height(card: &Card, draw: &dyn DrawContext, host: &dyn ClientHost) -> f32 {
    let mut h = card.size[1];
    // Information cards grow with their text.
    let info: Vec<&str> = card
        .texts
        .iter()
        .filter(|t| t.1.starts_with('\u{1}'))
        .map(|t| t.1.as_str())
        .collect();
    if !info.is_empty() {
        let lines: usize = info
            .iter()
            .map(|t| wrap(draw, &text_of(host, t), card.size[0]).len())
            .sum();
        h = 24.0 + lines as f32 * 10.0;
    }
    // Wrapped lines (`"wrap"`): the card grows to the last one's bottom.
    for (p, t, _) in &card.texts {
        if let Some(rest) = t.strip_prefix(['\u{4}', '\u{5}']) {
            let width = if t.starts_with('\u{5}') {
                card.size[0]
            } else {
                card.size[0] - p[0]
            };
            let n = wrap(draw, &text_of(host, rest), width).len();
            h = h.max(p[1] + 10.0 * n as f32);
        }
    }
    h
}

/// The game's tooltip of the stack under the pointer, with JEI's lines (the mod's name, the keys).
pub(crate) fn tooltip(jei: &Jei, host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let Some(target) = jei.target_at(mouse) else { return };
    let mut lines: Vec<Text> = Vec::new();
    match target {
        Target::Stack(_) | Target::Sub(_, _) => {
            let (item, stack) = match &target {
                Target::Sub(item, json) => (
                    *item,
                    crate::api::stack_with(*item, 1, json).unwrap_or_else(|| ItemStack::of(*item)),
                ),
                Target::Stack(item) => (*item, ItemStack::of(*item)),
                _ => unreachable!(),
            };
            let advanced = host.gui_options().advanced_item_tooltips;
            for e in ItemResource::of(&stack)
                .tooltip(host, advanced, jei.creative)
                .unwrap_or_default()
            {
                if let TooltipElement::Text(t, _) = e {
                    lines.push(t);
                }
            }
            // The game's tooltip already ends in the mod's name: JEI adds none of its own (it showed twice).
            let _ = item;
            // jeiA: a slot with alternatives says how to step through them, and which one this is.
            if let Some(sa) = jei
                .slots_at
                .iter()
                .rev()
                .find(|s| inside(s.rect, mouse))
                .filter(|s| s.count > 1)
            {
                let hint = tr(host, "jei.tooltip.cycle", "Scroll for the others");
                lines.push(Text::literal(format!("§8{hint} ({}/{})", sa.index + 1, sa.count)));
            }
        }
        Target::Fluid(fluid, amount) => {
            lines.push(Text::literal(host.fluid_name(&fluid)));
            lines.push(Text::literal(format!("§7{}", fmt_amount(amount))));
            let ns = fluid.split(':').next().unwrap_or("minecraft");
            lines.push(Text::literal(format!("§9§o{}", mod_name(host, ns))));
        }
        Target::Hover(own) => {
            for l in own {
                lines.push(Text::literal(host.translate(&l).unwrap_or(l)));
            }
        }
        Target::Plus(_, recipe, _) if jei.plus_states.get(&recipe).is_some_and(|s| !s.lines.is_empty()) => {
            for l in &jei.plus_states[&recipe].lines {
                lines.push(Text::literal(l.clone()));
            }
        }
        Target::Plus(display, _, _) => {
            let key = match display.map_or(Some(RecipeTransferResult::Moves), |d| {
                jei.checks.get(&d).map(|c| c.result)
            }) {
                Some(RecipeTransferResult::Moves) => "jei.tooltip.transfer",
                Some(RecipeTransferResult::Missing) => "jei.tooltip.error.recipe.transfer.missing",
                Some(RecipeTransferResult::NoRoom) => "jei.tooltip.error.recipe.transfer.inventory.full",
                _ => "jei.tooltip.error.recipe.transfer.unsupported",
            };
            lines.push(Text::literal(tr(host, key, "Move Items")));
        }
        Target::Bookmark(_) | Target::Tab(_) | Target::Title => {
            if let Target::Tab(n) = target
                && let Some(w) = &jei.window
                && let Some((cat, _)) = w.tabs.get(n)
            {
                let c = &jei.categories[*cat];
                lines.push(Text::literal(tr(host, &c.title, &c.title)));
            } else {
                return;
            }
        }
        _ => return,
    }
    OWN_TOOLTIP.store(true, Ordering::Relaxed);
    let _ = draw.gui_tooltip(&lines, mouse);
    OWN_TOOLTIP.store(false, Ordering::Relaxed);
}

/// JEI writes amounts in buckets and mB: 1.5 B, 250 mB.
pub(crate) fn fmt_amount(mb: u32) -> String {
    if mb >= 1000 && mb.is_multiple_of(100) {
        let b = mb as f32 / 1000.0;
        format!(
            "{} B",
            if b.fract() == 0.0 {
                format!("{b:.0}")
            } else {
                format!("{b}")
            }
        )
    } else {
        format!("{mb} mB")
    }
}

pub(crate) fn mod_name(host: &dyn ClientHost, ns: &str) -> String {
    if ns == "minecraft" {
        return "Minecraft".to_owned();
    }
    host.translate(&format!("jei.modname.{ns}")).unwrap_or_else(|| {
        let mut s = ns.replace('_', " ");
        if let Some(c) = s.get_mut(0..1) {
            c.make_ascii_uppercase();
        }
        s
    })
}
