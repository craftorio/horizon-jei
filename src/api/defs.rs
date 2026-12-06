//! The recipe API's data: slots, fluids, texts, sprites and animations of a recipe card.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotRole {
    Input,
    Output,
    /// Shown but neither used up nor made (a fuel, a tool that stays).
    Other,
}

#[derive(Clone, Debug)]
pub struct SlotDef {
    pub x: f32,
    pub y: f32,
    pub role: SlotRole,
    /// Item ids and counts the slot cycles through.
    pub items: Vec<(String, u32)>,
    /// A chance under 1 is written under the slot.
    pub chance: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct FluidDef {
    pub rect: [f32; 4],
    pub role: SlotRole,
    pub fluid: String,
    /// mB.
    pub amount: u32,
    /// What a full well holds, mB.
    pub capacity: u32,
}

/// One recipe card: its size and parts, placed from its top left in GUI pixels.
#[derive(Clone, Debug)]
pub struct RecipeDef {
    pub id: String,
    pub size: [f32; 2],
    pub slots: Vec<SlotDef>,
    pub fluids: Vec<FluidDef>,
    /// (where, text, ARGB colour). The text is a translation key or literal.
    pub texts: Vec<([f32; 2], String, u32)>,
    pub arrow: Option<[f32; 2]>,
    pub shapeless: bool,
    /// A GUI sprite under the card: (sprite, [u, v, w, h]).
    pub background: Option<(String, [f32; 4])>,
    /// Places with a tooltip of their own: [x, y, w, h] from the card's top left, and its lines (translation keys
    /// or text, `§` codes allowed).
    pub hovers: Vec<([f32; 4], Vec<String>)>,
    /// GUI sprites over the slots (a slot's empty icon, a status icon): (sprite, [u, v, w, h], [x, y] on the card).
    pub sprites: Vec<(String, [f32; 4], [f32; 2])>,
    /// Fluids drawn bare (no frame, no grey fill: the background has its own), each with an optional sprite part
    /// drawn over it (a tank's gauge): (index into `fluids`, overlay).
    pub bare_fluids: Vec<(usize, Option<SpritePart>)>,
    /// Items drawn as plain icons, not slots (a station block under a cast): (item id, [x, y]).
    pub icons: Vec<(String, [f32; 2])>,
    /// Sprite parts revealed left to right over a period in ms, again and again (JEI's animated arrow):
    /// (sprite, [u, v, w, h], [x, y], period).
    pub animated: Vec<(String, [f32; 4], [f32; 2], u32)>,
    /// Sprite parts animated as JEI's `IDrawableAnimated` (`RecipeDef::animated_dir`).
    pub animations: Vec<Animation>,
    /// Lines centred on x: (where, text, ARGB colour), as `texts`.
    pub centered: Vec<([f32; 2], String, u32)>,
    /// No slot frames: the background draws its own (or none, as Java's cast slot).
    pub frameless: bool,
    /// GUI sprite parts drawn under the slots, over the background: as `sprites`.
    pub sprites_under: Vec<(String, [f32; 4], [f32; 2])>,
    /// Lines that step through texts over time (`RecipeDef::cycle_text`).
    pub cycle_texts: Vec<CycleText>,
}

/// Where a cycling line's x is: its left edge, centre or right edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// A line that shows `texts` one after another, `period_ms` each, all cards in step (`RecipeDef::cycle_text`).
#[derive(Clone, Debug, PartialEq)]
pub struct CycleText {
    pub at: [f32; 2],
    pub align: Align,
    pub period_ms: u32,
    /// (text, ARGB colour, shadow).
    pub texts: Vec<(String, u32, bool)>,
}

impl CycleText {
    /// The entry shown at `millis` (the same for every card: one shared clock).
    pub fn current(&self, millis: u64) -> Option<&(String, u32, bool)> {
        if self.texts.is_empty() {
            return None;
        }
        let step = (millis / self.period_ms.max(1) as u64) as usize;
        self.texts.get(step % self.texts.len())
    }
}

/// The side an animated sprite part starts from (JEI's `IDrawableAnimated.StartDirection`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimStart {
    Top,
    Bottom,
    Left,
    Right,
}

/// A sprite part animated as JEI's `DrawableAnimated` (`RecipeDef::animated_dir`).
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub sprite: String,
    /// [u, v, w, h] of the part in the sprite.
    pub uv: [f32; 4],
    /// Where its top left goes on the card.
    pub at: [f32; 2],
    pub ticks_per_cycle: u32,
    pub start: AnimStart,
    pub inverted: bool,
}

impl Animation {
    /// The part to draw at `millis`: ([u, v, w, h], [x, y] offset from `at`), as JEI's
    /// `DrawableAnimated.draw` masks it with `TickTimer.getValue` (whole pixels, one cycle every
    /// `ticks_per_cycle` × 50 ms). `None` when nothing shows.
    pub fn part(&self, millis: u64) -> Option<([f32; 4], [f32; 2])> {
        let (w, h) = (self.uv[2].max(0.0) as i64, self.uv[3].max(0.0) as i64);
        let start = if self.inverted {
            match self.start {
                AnimStart::Top => AnimStart::Bottom,
                AnimStart::Bottom => AnimStart::Top,
                AnimStart::Left => AnimStart::Right,
                AnimStart::Right => AnimStart::Left,
            }
        } else {
            self.start
        };
        let max = if matches!(start, AnimStart::Top | AnimStart::Bottom) {
            h
        } else {
            w
        };
        if max <= 0 {
            return None;
        }
        let ms = self.ticks_per_cycle as i64 * 50;
        let passed = (millis % ms as u64) as i64;
        let mut value = (passed * (max + 1)).div_euclid(ms);
        if !self.inverted {
            value = max - value;
        }
        let (mut top, mut bottom, mut left, mut right) = (0, 0, 0, 0);
        match start {
            AnimStart::Top => bottom = value,
            AnimStart::Bottom => top = value,
            AnimStart::Left => right = value,
            AnimStart::Right => left = value,
        }
        let (dw, dh) = (w - left - right, h - top - bottom);
        if dw <= 0 || dh <= 0 {
            return None;
        }
        let (l, t) = (left as f32, top as f32);
        Some(([self.uv[0] + l, self.uv[1] + t, dw as f32, dh as f32], [l, t]))
    }
}

#[cfg(test)]
mod animation_tests {
    use super::*;

    fn anim(start: AnimStart, inverted: bool) -> Animation {
        Animation {
            sprite: "s".into(),
            uv: [10.0, 20.0, 14.0, 14.0],
            at: [0.0, 0.0],
            ticks_per_cycle: 300,
            start,
            inverted,
        }
    }

    #[test]
    fn a_cycling_line_steps_every_period_and_wraps() {
        let d = RecipeDef::new("x", [10.0, 10.0]).cycle_text(
            33.0,
            30.0,
            Align::Center,
            2500,
            &[("a", 1, false), ("b", 2, true)],
        );
        let ct = &d.cycle_texts[0];
        assert_eq!(ct.current(0).map(|t| t.0.as_str()), Some("a"));
        assert_eq!(ct.current(2499).map(|t| t.0.as_str()), Some("a"));
        assert_eq!(ct.current(2500).map(|t| t.0.as_str()), Some("b"));
        assert_eq!(ct.current(5000).map(|t| t.0.as_str()), Some("a"));
    }

    #[test]
    fn a_flame_burns_down_from_the_top() {
        // JEI's furnace flame: (TOP, inverted): full at the cycle's start, gone at its end.
        let a = anim(AnimStart::Top, true);
        assert_eq!(a.part(0), Some(([10.0, 20.0, 14.0, 14.0], [0.0, 0.0])));
        let half = a.part(7_500).unwrap();
        assert_eq!(half.0[3], 7.0, "half way the top half is gone");
        assert_eq!(half.1, [0.0, 7.0]);
        assert_eq!(half.0[1], 27.0);
        assert_eq!(a.part(14_999), None);
    }

    #[test]
    fn an_arrow_fills_from_the_left() {
        let a = anim(AnimStart::Left, false);
        assert_eq!(a.part(0), None);
        let half = a.part(7_500).unwrap();
        assert_eq!((half.0[2], half.1), (7.0, [0.0, 0.0]));
        assert_eq!(a.part(14_999).unwrap().0[2], 14.0);
    }

    #[test]
    fn a_bar_drains_from_the_bottom_up() {
        // (BOTTOM, false): the part shows from the bottom up, growing; inverted shrinks it.
        let up = anim(AnimStart::Bottom, false).part(7_500).unwrap();
        assert_eq!((up.0[3], up.1), (7.0, [0.0, 7.0]));
        let down = anim(AnimStart::Bottom, true).part(7_500).unwrap();
        assert_eq!((down.0[3], down.1), (7.0, [0.0, 0.0]));
    }
}
