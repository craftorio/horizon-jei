//! The builders of a recipe card (`RecipeDef`) and a category (`CategoryDef`).

use super::*;

impl RecipeDef {
    pub fn new(id: &str, size: [f32; 2]) -> Self {
        Self {
            id: id.to_owned(),
            size,
            slots: Vec::new(),
            fluids: Vec::new(),
            texts: Vec::new(),
            arrow: None,
            shapeless: false,
            background: None,
            hovers: Vec::new(),
            sprites: Vec::new(),
            bare_fluids: Vec::new(),
            icons: Vec::new(),
            animated: Vec::new(),
            animations: Vec::new(),
            centered: Vec::new(),
            frameless: false,
            sprites_under: Vec::new(),
            cycle_texts: Vec::new(),
        }
    }
    fn slot(mut self, x: f32, y: f32, role: SlotRole, items: &[(&str, u32)]) -> Self {
        self.slots.push(SlotDef {
            x,
            y,
            role,
            items: items.iter().map(|(i, n)| ((*i).to_owned(), *n)).collect(),
            chance: None,
        });
        self
    }
    pub fn input(self, x: f32, y: f32, items: &[(&str, u32)]) -> Self {
        self.slot(x, y, SlotRole::Input, items)
    }
    pub fn output(self, x: f32, y: f32, items: &[(&str, u32)]) -> Self {
        self.slot(x, y, SlotRole::Output, items)
    }
    pub fn other(self, x: f32, y: f32, items: &[(&str, u32)]) -> Self {
        self.slot(x, y, SlotRole::Other, items)
    }
    /// The last slot's chance (0..1).
    pub fn chance(mut self, chance: f32) -> Self {
        if let Some(s) = self.slots.last_mut() {
            s.chance = Some(chance);
        }
        self
    }
    pub fn fluid(mut self, rect: [f32; 4], role: SlotRole, fluid: &str, amount: u32, capacity: u32) -> Self {
        self.fluids.push(FluidDef {
            rect,
            role,
            fluid: fluid.to_owned(),
            amount,
            capacity: capacity.max(1),
        });
        self
    }
    pub fn text(mut self, x: f32, y: f32, text: &str) -> Self {
        self.texts.push(([x, y], text.to_owned(), 0xFF40_4040));
        self
    }
    /// A line (a translation key or a literal) wrapped at the card's width from x, lines 10 px apart, and centred
    /// on the card when `centered` (Java's `Label.maxWidth`). Never cut with "…". JSON: `"wrap": true`,
    /// `"center": true` on a `texts` entry.
    pub fn text_wrapped(mut self, x: f32, y: f32, text: &str, colour: u32, centered: bool) -> Self {
        let mark = if centered { '\u{5}' } else { '\u{4}' };
        self.texts.push(([x, y], format!("{mark}{text}"), colour));
        self
    }
    /// A line from a translation key with `%s` per argument; an argument written with [`tr_arg`] is translated
    /// too (`text_tr(x, y, "%s %s", &[&tr_arg("enchantment.minecraft.sharpness"), &tr_arg("enchantment.level.2")])`
    /// shows "Sharpness II"). A key with no translation is used as written.
    pub fn text_tr(mut self, x: f32, y: f32, key: &str, args: &[&str]) -> Self {
        let mut t = key.to_owned();
        for a in args {
            t.push('\u{3}');
            t.push_str(a);
        }
        self.texts.push(([x, y], t, 0xFF40_4040));
        self
    }
    pub fn arrow(mut self, x: f32, y: f32) -> Self {
        self.arrow = Some([x, y]);
        self
    }
    pub fn shapeless(mut self) -> Self {
        self.shapeless = true;
        self
    }
    /// A tooltip over `rect` ([x, y, w, h]): its lines are translation keys or text.
    pub fn hover(mut self, rect: [f32; 4], lines: &[&str]) -> Self {
        self.hovers
            .push((rect, lines.iter().map(|l| (*l).to_owned()).collect()));
        self
    }
    /// GUI sprite `sprite`'s part `uv` ([u, v, w, h] in its pixels) drawn at its own size at (x, y), over the
    /// slots and fluids and under the texts (added 2026-11-14; Tinkers' slot and requirement icons).
    pub fn sprite(mut self, sprite: &str, uv: [f32; 4], x: f32, y: f32) -> Self {
        self.sprites.push((sprite.to_owned(), uv, [x, y]));
        self
    }
    pub fn background(mut self, sprite: &str, uv: [f32; 4]) -> Self {
        self.background = Some((sprite.to_owned(), uv));
        self
    }
    /// The last `fluid` drawn bare (no frame or grey fill, for a background that draws its own), with sprite part
    /// `overlay` ([u, v, w, h], stretched over the fluid's rect) on top: a tank's gauge (added 2026-11-14).
    pub fn fluid_bare(mut self, overlay: Option<(&str, [f32; 4])>) -> Self {
        if !self.fluids.is_empty() {
            self.bare_fluids
                .push((self.fluids.len() - 1, overlay.map(|(s, uv)| (s.to_owned(), uv))));
        }
        self
    }
    /// Item `item`'s icon at (x, y), 16 square, with no slot frame (Tinkers' table under the cast; added 2026-11-14).
    pub fn icon(mut self, item: &str, x: f32, y: f32) -> Self {
        self.icons.push((item.to_owned(), [x, y]));
        self
    }
    /// Sprite part `uv` drawn at (x, y), revealed left to right over `period_ms`, then again (JEI's
    /// `buildAnimated(.., StartDirection.LEFT, false)`; added 2026-11-14).
    pub fn animated(mut self, sprite: &str, uv: [f32; 4], x: f32, y: f32, period_ms: u32) -> Self {
        self.animated.push((sprite.to_owned(), uv, [x, y], period_ms.max(1)));
        self
    }
    /// Sprite part `uv` drawn at (x, y) and animated as JEI's
    /// `guiHelper.createAnimatedDrawable(drawable, ticks_per_cycle, start, inverted)`: the side the
    /// animation starts from, and `inverted` to run it the other way. A furnace's flame that burns
    /// down is `(AnimStart::Top, true)`; an arrow that fills from the left is `(AnimStart::Left, false)`.
    #[allow(clippy::too_many_arguments)]
    /// A line at (x, y) that steps through `texts` ((text, ARGB, shadow)), `period_ms` each, every card in step:
    /// HNN's Simulation Chamber cycling its tiers (Java's `SimChamberCategory.draw`). `align` says whether x is
    /// the line's left edge, centre or right edge.
    pub fn cycle_text(mut self, x: f32, y: f32, align: Align, period_ms: u32, texts: &[(&str, u32, bool)]) -> Self {
        let texts = texts.iter().map(|(t, c, s)| ((*t).to_owned(), *c, *s)).collect();
        self.cycle_texts.push(CycleText {
            at: [x, y],
            align,
            period_ms: period_ms.max(1),
            texts,
        });
        self
    }

    #[allow(clippy::too_many_arguments)] // public API of other mods' categories; kept as upstream has it
    pub fn animated_dir(
        mut self,
        sprite: &str,
        uv: [f32; 4],
        x: f32,
        y: f32,
        ticks_per_cycle: u32,
        start: AnimStart,
        inverted: bool,
    ) -> Self {
        self.animations.push(Animation {
            sprite: sprite.to_owned(),
            uv,
            at: [x, y],
            ticks_per_cycle: ticks_per_cycle.max(1),
            start,
            inverted,
        });
        self
    }
    /// As `sprite`, but drawn under the slots (a slot frame of the mod's own; added 2026-11-14).
    pub fn sprite_under(mut self, sprite: &str, uv: [f32; 4], x: f32, y: f32) -> Self {
        self.sprites_under.push((sprite.to_owned(), uv, [x, y]));
        self
    }
    /// Slots drawn with no frame, for a background that has its own (added 2026-11-14).
    pub fn frameless(mut self) -> Self {
        self.frameless = true;
        self
    }
    /// A line centred on x, in `argb`: a translation key or literal, with `text_tr`'s arguments (added 2026-11-14).
    pub fn text_centered(mut self, x: f32, y: f32, text: &str, argb: u32) -> Self {
        self.centered.push(([x, y], text.to_owned(), argb));
        self
    }
}

#[derive(Clone, Debug)]
pub struct CategoryDef {
    pub id: String,
    /// A translation key or the text.
    pub title: String,
    pub icon: String,
    pub catalysts: Vec<String>,
}

impl CategoryDef {
    pub fn new(id: &str, title: &str, icon: &str) -> Self {
        Self {
            id: id.to_owned(),
            title: title.to_owned(),
            icon: icon.to_owned(),
            catalysts: vec![icon.to_owned()],
        }
    }
    pub fn catalyst(mut self, item: &str) -> Self {
        if !self.catalysts.iter().any(|c| c == item) {
            self.catalysts.push(item.to_owned());
        }
        self
    }
}
