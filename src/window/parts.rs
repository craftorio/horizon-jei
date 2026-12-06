//! The window's drawing parts: the panel, frames, slots, buttons, arrows and the graph.

use super::*;

/// A vanilla-style panel: black outline, light top-left and dark bottom-right bevel.
pub(crate) fn panel(draw: &mut dyn DrawContext, r: [f32; 4]) {
    let [x, y, w, h] = r;
    draw.fill([x + 1.0, y, w - 2.0, h], BORDER);
    draw.fill([x, y + 1.0, w, h - 2.0], BORDER);
    draw.fill([x + 1.0, y + 1.0, w - 2.0, h - 2.0], FACE);
    draw.fill([x + 1.0, y + 1.0, w - 3.0, 2.0], LIGHT);
    draw.fill([x + 1.0, y + 1.0, 2.0, h - 3.0], LIGHT);
    draw.fill([x + 3.0, y + h - 3.0, w - 4.0, 2.0], DARK);
    draw.fill([x + w - 3.0, y + 3.0, 2.0, h - 4.0], DARK);
    draw.fill([x + 3.0, y + 3.0, w - 6.0, h - 6.0], FACE);
}

pub(crate) fn slot_frame(draw: &mut dyn DrawContext, at: [f32; 2]) {
    if !draw.sprite(
        "horizon/jei/slot",
        [0.0, 0.0, 18.0, 18.0],
        [at[0], at[1], 18.0, 18.0],
        None,
    ) {
        draw.fill([at[0], at[1], 18.0, 18.0], 0xFF37_3737);
        draw.fill([at[0] + 1.0, at[1] + 1.0, 17.0, 17.0], 0xFFFF_FFFF);
        draw.fill([at[0] + 1.0, at[1] + 1.0, 16.0, 16.0], 0xFF8B_8B8B);
    }
}

/// World Gen's graph: one bar per block of height, the world's bottom on the left, scaled to the fullest layer;
/// the pointer over it says the Y and the share there.
pub(crate) fn draw_graph(
    draw: &mut dyn DrawContext,
    g: &crate::view::Graph,
    at: [f32; 2],
    mouse: [f32; 2],
    targets: &mut Vec<([f32; 4], Target)>,
) {
    // Just Enough Resources' graph: red bars over the card, an axis on the left and the bottom, Y labels under it.
    let [gx, gy, gw, gh] = g.rect;
    let (gx, gy) = (at[0] + gx, at[1] + gy);
    let most = g.values.iter().copied().fold(0.0f32, f32::max);
    draw.fill([gx, gy, 1.0, gh], 0xFF40_4040);
    draw.fill([gx, gy + gh, gw, 1.0], 0xFF40_4040);
    if most <= 0.0 || g.values.is_empty() {
        return;
    }
    let n = g.values.len() as f32;
    let cols = (gw - 2.0).floor().max(1.0) as usize;
    for c in 0..cols {
        // Each column takes the fullest layer it covers.
        let from = (c as f32 / cols as f32 * n) as usize;
        let to = (((c + 1) as f32 / cols as f32 * n) as usize)
            .max(from + 1)
            .min(g.values.len());
        let v = g.values[from..to].iter().copied().fold(0.0f32, f32::max);
        let h = (v / most * (gh - 2.0)).round();
        if h > 0.0 {
            draw.fill([gx + 2.0 + c as f32, gy + gh - h, 1.0, h], 0xFFE0_1010);
        }
    }
    // Y under the axis, at a few even steps.
    let span = (g.top - g.bottom).max(1) as f32;
    let steps = 4;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let yv = g.bottom + (t * span).round() as i32;
        let label = format!("{yv}");
        let lw = draw.text_width(&label);
        let lx = (gx + 2.0 + t * (gw - 2.0) - lw / 2.0).clamp(gx, gx + gw - lw);
        draw.fill([gx + 2.0 + t * (gw - 3.0), gy + gh + 1.0, 1.0, 2.0], 0xFF40_4040);
        draw.text(&label, [lx, gy + gh + 4.0], TEXT, false);
    }
    if inside([gx, gy, gw, gh], mouse) {
        let i = ((((mouse[0] - gx - 2.0) / (gw - 2.0)) * n) as usize).min(g.values.len() - 1);
        targets.push((
            [gx, gy, gw, gh],
            Target::Hover(vec![
                format!("Y {}", g.bottom + i as i32),
                format!("{:.3}% of blocks", g.values[i]),
            ]),
        ));
    }
}

/// The grey strip behind the category's title and the page count (JEI's title bars).
pub(crate) fn bar(draw: &mut dyn DrawContext, r: [f32; 4]) {
    let [x, y, w, h] = r;
    draw.fill([x, y, w, h], 0xFF37_3737);
    draw.fill([x + 1.0, y + 1.0, w - 2.0, h - 2.0], 0xFF8B_8B8B);
}

/// A recipe's box: a light inset frame round the card.
pub(crate) fn card_box(draw: &mut dyn DrawContext, r: [f32; 4]) {
    let [x, y, w, h] = r;
    draw.fill([x, y, w, h], 0xFF9E_9E9E);
    draw.fill([x + 1.0, y + 1.0, w - 1.0, h - 1.0], 0xFFE8_E8E8);
    draw.fill([x + 1.0, y + 1.0, w - 2.0, h - 2.0], 0xFFC6_C6C6);
}

/// JEI's shapeless icon: two crossed arrows, 9x7.
pub(crate) fn shapeless_icon(draw: &mut dyn DrawContext, at: [f32; 2]) {
    let c = 0xFF70_7070;
    for i in 0..7 {
        let f = i as f32;
        draw.fill([at[0] + f, at[1] + f, 1.0, 1.0], c);
        draw.fill([at[0] + f, at[1] + 6.0 - f, 1.0, 1.0], c);
    }
    // The arrow heads on the right.
    for (dx, dy) in [(5.0, 0.0), (6.0, 0.0), (6.0, 1.0), (5.0, 6.0), (6.0, 6.0), (6.0, 5.0)] {
        draw.fill([at[0] + dx, at[1] + dy, 1.0, 1.0], c);
    }
}

/// JEI's recipe arrow, 22x15: a flat grey shaft and head, as the crafting table's own arrow. Drawn as fills: the
/// furnace's progress sprite, tinted, filled its transparent box too (a dark square behind the arrow).
pub(crate) fn recipe_arrow(draw: &mut dyn DrawContext, at: [f32; 2]) {
    let c = 0xFF8B_8B8B;
    draw.fill([at[0], at[1] + 5.0, 14.0, 5.0], c);
    for k in 0..8 {
        let f = k as f32;
        draw.fill([at[0] + 14.0 + f, at[1] + f, 1.0, 15.0 - 2.0 * f], c);
    }
}

/// JEI's large output slot: a 26x26 frame (the crafting result's).
pub(crate) fn big_frame(draw: &mut dyn DrawContext, at: [f32; 2]) {
    draw.fill([at[0], at[1], 26.0, 26.0], 0xFF37_3737);
    draw.fill([at[0] + 1.0, at[1] + 1.0, 25.0, 25.0], 0xFFFF_FFFF);
    draw.fill([at[0] + 1.0, at[1] + 1.0, 24.0, 24.0], 0xFF8B_8B8B);
}

pub(crate) fn button(draw: &mut dyn DrawContext, r: [f32; 4], hover: bool, enabled: bool) {
    // JEI's button: a dark outline, a light bevel, a grey face (blue-tinted under the pointer).
    let [x, y, w, h] = r;
    draw.fill([x, y, w, h], 0xFF00_0000);
    let (face, light, dark) = if !enabled {
        (0xFF6C_6C6C, 0xFF80_8080, 0xFF50_5050)
    } else if hover {
        (0xFF8C_96D8, 0xFFBF_C8FF, 0xFF5A_639E)
    } else {
        (0xFF9C_9C9C, 0xFFE0_E0E0, 0xFF58_5858)
    };
    draw.fill([x + 1.0, y + 1.0, w - 2.0, h - 2.0], dark);
    draw.fill([x + 1.0, y + 1.0, w - 3.0, h - 3.0], light);
    draw.fill([x + 2.0, y + 2.0, w - 4.0, h - 4.0], face);
}

#[allow(dead_code)]
pub(crate) fn button_sprite(draw: &mut dyn DrawContext, r: [f32; 4], hover: bool, enabled: bool) {
    let name = if !enabled {
        "horizon/jei/button_disabled_v2"
    } else if hover {
        "horizon/jei/button_highlight_v2"
    } else {
        "horizon/jei/button_enabled_v2"
    };
    draw.gui_nine_slice(name, r, 0xFFFF_FFFF);
}

pub(crate) fn arrow_icon(draw: &mut dyn DrawContext, at: [f32; 2], next: bool) {
    let name = if next {
        "horizon/jei/icons/arrow_next_v2"
    } else {
        "horizon/jei/icons/arrow_previous_v2"
    };
    if !draw.sprite(name, [0.0, 0.0, 9.0, 7.0], [at[0], at[1], 9.0, 7.0], None) {
        draw.text(if next { ">" } else { "<" }, at, 0xFFFF_FFFF, true);
    }
}
