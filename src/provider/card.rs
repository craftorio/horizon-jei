//! One provider file's recipe as a card: its slots, fluids, texts and sprites as the category file says.

use super::*;

pub(crate) fn strings(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        _ => Vec::new(),
    }
}

/// The values a path picks from a recipe's JSON: `a.b[0]`, `a[*]` (every element), or `a` (an array spreads).
pub(crate) fn pick<'a>(v: &'a Value, path: &str) -> Vec<&'a Value> {
    let mut at = vec![v];
    for part in path.split('.').filter(|p| !p.is_empty()) {
        let (name, index) = match part.find('[') {
            Some(i) => (&part[..i], Some(part[i + 1..].trim_end_matches(']'))),
            None => (part, None),
        };
        let mut next = Vec::new();
        for v in at {
            let v = if name.is_empty() { v } else { &v[name] };
            match index {
                Some("*") => next.extend(v.as_array().into_iter().flatten()),
                Some(i) => {
                    if let Some(x) = i.parse::<usize>().ok().and_then(|i| v.get(i)) {
                        next.push(x)
                    }
                }
                None if !v.is_null() => next.push(v),
                None => {}
            }
        }
        at = next;
    }
    at
}

pub(crate) fn f(v: &Value, key: &str, default: f32) -> f32 {
    v[key].as_f64().map(|n| n as f32).unwrap_or(default)
}

pub(crate) fn role(v: &Value) -> Role {
    match v["role"].as_str() {
        Some("output") => Role::Output,
        Some("input") | None => Role::Input,
        _ => Role::Other,
    }
}

/// A fluid stack in the shapes recipe files use: `{"fluid"|"id": .., "amount": n}`, or an id.
pub(crate) fn fluid(v: &Value) -> Option<(String, u32)> {
    if let Some(id) = v.as_str() {
        return Some((id.to_owned(), 1000));
    }
    let id = v
        .get("fluid")
        .or_else(|| v.get("id"))
        .or_else(|| v.get("name"))
        .and_then(Value::as_str)?;
    let amount = v.get("amount").and_then(Value::as_u64).unwrap_or(1000) as u32;
    let id = if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    };
    Some((id, amount))
}

/// One card from a category file and one recipe's JSON.
pub(crate) fn card(cx: &Ctx<'_>, index: usize, cat: &Value, id: &str, r: &Value) -> Option<Card> {
    let size = [
        cat["size"][0].as_f64().unwrap_or(120.0) as f32,
        cat["size"][1].as_f64().unwrap_or(40.0) as f32,
    ];
    let mut c = Card::new(index, size, id);
    if let Some(arrow) = cat["arrow"].as_array() {
        c.arrow = Some([arrow.first()?.as_f64()? as f32, arrow.get(1)?.as_f64()? as f32]);
    }
    c.shapeless = cat["shapeless"].as_bool().unwrap_or(false);
    if let Some(bg) = cat["background"].as_object() {
        let uv: Vec<f32> = bg
            .get("uv")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .map(|n| n as f32)
            .collect();
        let tex: Vec<f32> = bg
            .get("texture_size")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .map(|n| n as f32)
            .collect();
        if let Some(sprite) = bg.get("sprite").and_then(Value::as_str) {
            let uv = if uv.len() == 4 {
                [uv[0], uv[1], uv[2], uv[3]]
            } else {
                [0.0, 0.0, size[0], size[1]]
            };
            let tex = if tex.len() == 2 {
                [tex[0], tex[1]]
            } else {
                [256.0, 256.0]
            };
            c.background = Some((sprite.to_owned(), uv, tex));
        }
    }
    // `animations`: sprite parts animated as JEI's IDrawableAnimated (`RecipeDef::animated_dir`):
    // {"sprite", "uv": [u, v, w, h], "x", "y", "ticks", "start": "top|bottom|left|right", "inverted"}.
    for a in cat["animations"].as_array().into_iter().flatten() {
        let uv: Vec<f32> = a["uv"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .map(|n| n as f32)
            .collect();
        let (Some(sprite), true) = (a["sprite"].as_str(), uv.len() == 4) else {
            continue;
        };
        let start = match a["start"].as_str().unwrap_or("left") {
            "top" => crate::api::AnimStart::Top,
            "bottom" => crate::api::AnimStart::Bottom,
            "right" => crate::api::AnimStart::Right,
            _ => crate::api::AnimStart::Left,
        };
        c.animations.push(crate::api::Animation {
            sprite: sprite.to_owned(),
            uv: [uv[0], uv[1], uv[2], uv[3]],
            at: [f(a, "x", 0.0), f(a, "y", 0.0)],
            ticks_per_cycle: a["ticks"].as_u64().unwrap_or(200).max(1) as u32,
            start,
            inverted: a["inverted"].as_bool().unwrap_or(false),
        });
    }
    let mut any = false;
    for s in cat["slots"].as_array().into_iter().flatten() {
        let path = s["path"].as_str().unwrap_or("");
        let (x, y) = (f(s, "x", 0.0), f(s, "y", 0.0));
        let (columns, step) = (s["columns"].as_u64().unwrap_or(9).max(1) as usize, f(s, "step", 18.0));
        let output = role(s) == Role::Output;
        let picked = pick(r, path);
        // An array (or `[*]`) spreads over consecutive slots, `columns` to a row.
        let values: Vec<&Value> = if picked.len() == 1 && picked[0].is_array() && !s["one"].as_bool().unwrap_or(false) {
            picked[0].as_array().map(|a| a.iter().collect()).unwrap_or_default()
        } else {
            picked
        };
        let max = s["max"].as_u64().map(|m| m as usize).unwrap_or(usize::MAX);
        for (i, v) in values.into_iter().take(max).enumerate() {
            let stacks = if output {
                cx.result_json(v)
            } else {
                cx.ingredient_json(v)
            };
            let stacks = if stacks.is_empty() && output {
                cx.ingredient_json(v)
            } else {
                stacks
            };
            if stacks.is_empty() && s["keep_empty"].as_bool() != Some(true) {
                continue;
            }
            any |= !stacks.is_empty();
            let at = [x + (i % columns) as f32 * step, y + (i / columns) as f32 * step];
            let slot = c.slot(at, role(s), stacks);
            if let Some(chance) = s["chance"]
                .as_str()
                .and_then(|p| pick(v, p).first().and_then(|n| n.as_f64()))
                .or_else(|| v.get("chance").and_then(Value::as_f64))
            {
                slot.chance = Some(chance as f32);
            }
        }
    }
    for w in cat["fluids"].as_array().into_iter().flatten() {
        let path = w["path"].as_str().unwrap_or("");
        for (i, v) in pick(r, path).into_iter().enumerate() {
            let Some((fluid, amount)) = fluid(v) else { continue };
            any = true;
            let (x, y) = (f(w, "x", 0.0) + i as f32 * f(w, "step", 18.0), f(w, "y", 0.0));
            c.wells.push(Well {
                rect: [x, y, f(w, "w", 16.0), f(w, "h", 16.0)],
                role: role(w),
                fluid,
                amount,
                capacity: w["capacity"].as_u64().map(|c| c as u32).unwrap_or(amount).max(1),
                bare: false,
                overlay: None,
            });
        }
    }
    for t in cat["texts"].as_array().into_iter().flatten() {
        // `text` is a translation key with %s for each of `args` (paths into the recipe), or a literal.
        let args: Vec<String> = t["args"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|p| {
                pick(r, p)
                    .first()
                    .map(|v| match v {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .unwrap_or_default()
            })
            .collect();
        // `tr_args`: the args whose values are translation keys themselves (by index), translated on the client.
        let tr: Vec<u64> = t["tr_args"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        let args: Vec<String> = args
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                if tr.contains(&(i as u64)) {
                    format!("\u{1}{a}")
                } else {
                    a
                }
            })
            .collect();
        if t["needs"].as_str().is_some_and(|p| pick(r, p).is_empty()) {
            continue;
        }
        let colour = t["color"].as_u64().map(|c| c as u32).unwrap_or(0xFF40_4040);
        // `"wrap": true` wraps the line at the card's width (from its x), lines 10 px apart; `"center": true` with it
        // centres each line on the card (Java's Label.maxWidth). A wrapped line is never cut with "…".
        let mark = match (
            t["wrap"].as_bool().unwrap_or(false),
            t["center"].as_bool().unwrap_or(false),
        ) {
            (true, true) => "\u{5}",
            (true, false) => "\u{4}",
            _ => "",
        };
        let text = format!(
            "{mark}\u{2}{}\u{3}{}",
            t["text"].as_str().unwrap_or(""),
            args.join("\u{3}")
        );
        c.texts.push(([f(t, "x", 0.0), f(t, "y", 0.0)], text, colour));
    }
    any.then_some(c)
}
