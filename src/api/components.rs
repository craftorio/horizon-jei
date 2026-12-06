//! Item components: a stack's components as JSON or in vanilla's item syntax, and their values.

/// An item spec as a slot names it: the id, and the components' JSON (empty for none).
pub(crate) fn split_spec(spec: &str) -> (&str, &str) {
    match spec.find('{') {
        Some(i) => (&spec[..i], &spec[i..]),
        None => (spec, ""),
    }
}

/// The value, as compact JSON, of `component` in a stack's components JSON (`Stack::components`).
pub(crate) fn component_value(components: &str, component: &str) -> Option<String> {
    if components.is_empty() {
        return None;
    }
    // A screen's slot gives its components in vanilla's item syntax (`[ns:name="value",other={...}]`).
    if components.starts_with('[') {
        return syntax_value(components, component);
    }
    let v: mod_api::serde_json::Value = mod_api::serde_json::from_str(components).ok()?;
    v.get(component).map(|x| x.to_string())
}

/// `component`'s value in vanilla's item syntax, as `component_value` gives a JSON one: a quoted string as a JSON
/// string, anything else as written.
fn syntax_value(components: &str, component: &str) -> Option<String> {
    let inner = components.strip_prefix('[')?.strip_suffix(']')?;
    let bytes: Vec<char> = inner.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        // A key, up to `=`.
        let start = i;
        while i < bytes.len() && bytes[i] != '=' {
            i += 1;
        }
        let key: String = bytes[start..i].iter().collect();
        i += 1;
        // Its value, up to a `,` outside brackets and quotes.
        let vstart = i;
        let (mut depth, mut quoted, mut escaped) = (0i32, false, false);
        while i < bytes.len() {
            let c = bytes[i];
            if quoted {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    quoted = false;
                }
            } else if c == '"' {
                quoted = true;
            } else if c == '{' || c == '[' {
                depth += 1;
            } else if c == '}' || c == ']' {
                depth -= 1;
            } else if c == ',' && depth == 0 {
                break;
            }
            i += 1;
        }
        let value: String = bytes[vstart..i.min(bytes.len())].iter().collect();
        i += 1;
        if key.trim() == component {
            let v = value.trim();
            return Some(match v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
                Some(text) => mod_api::serde_json::Value::String(text.replace("\\\"", "\"")).to_string(),
                // A compound or list (`{item:"minecraft:stone"}`) as the JSON a recipe's slot writes, so the two
                // compare (a facade in an inventory slot finds its own recipe).
                None => snbt_json(v).unwrap_or_else(|| v.to_owned()),
            });
        }
    }
    None
}

/// A compound or list in vanilla's item syntax as compact JSON: bare keys quoted, numbers' type letters dropped
/// (`{item:"minecraft:stone",n:1b}` is `{"item":"minecraft:stone","n":1}`). None when it isn't one.
pub(crate) fn snbt_json(text: &str) -> Option<String> {
    let t = text.trim();
    if !(t.starts_with('{') || t.starts_with('[')) {
        return None;
    }
    let chars: Vec<char> = t.chars().collect();
    let mut out = String::with_capacity(t.len() + 16);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\'' {
            // A string: copied as a JSON string.
            let quote = c;
            let mut s = String::new();
            i += 1;
            while i < chars.len() && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                }
                s.push(chars[i]);
                i += 1;
            }
            out.push_str(&mod_api::serde_json::Value::String(s).to_string());
            i += 1;
        } else if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' || c == '+' {
            // A bare word: a key (before `:`), or a number with an optional type letter, or true/false.
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || "_-.+".contains(chars[i])) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if chars.get(j) == Some(&':') {
                out.push_str(&mod_api::serde_json::Value::String(word).to_string());
            } else if word == "true" || word == "false" {
                out.push_str(&word);
            } else {
                let num = word.trim_end_matches(['b', 'B', 's', 'S', 'l', 'L', 'f', 'F', 'd', 'D']);
                num.parse::<f64>().ok()?;
                out.push_str(num);
            }
        } else if c.is_whitespace() {
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    let v: mod_api::serde_json::Value = mod_api::serde_json::from_str(&out).ok()?;
    Some(v.to_string())
}

/// Components' JSON (`{"minecraft:custom_data":{"item":"minecraft:stone"}}`) in the item syntax the game's panel
/// reads (`[minecraft:custom_data={item:"minecraft:stone"}]`, as `/give` writes them); text already in that syntax,
/// or not JSON, is kept. The panel (`panel_items`) reads only this syntax: JSON drew every subtype as its plain item.
#[cfg(test)] // Sunrise's panel read this syntax; JEI draws its own list now.
pub(crate) fn panel_components(json: &str) -> String {
    use mod_api::serde_json::Value;
    fn snbt(v: &Value, out: &mut String) {
        match v {
            Value::Null => out.push_str("\"\""),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Number(n) => out.push_str(&n.to_string()),
            Value::String(s) => quoted(s, out),
            Value::Array(a) => {
                out.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    snbt(x, out);
                }
                out.push(']');
            }
            Value::Object(o) => {
                out.push('{');
                for (i, (k, x)) in o.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    key(k, out);
                    out.push(':');
                    snbt(x, out);
                }
                out.push('}');
            }
        }
    }
    fn quoted(s: &str, out: &mut String) {
        out.push('"');
        for c in s.chars() {
            if c == '"' || c == '\\' {
                out.push('\\');
            }
            out.push(c);
        }
        out.push('"');
    }
    fn key(k: &str, out: &mut String) {
        if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || "_-.+".contains(c)) {
            out.push_str(k);
        } else {
            quoted(k, out);
        }
    }
    let t = json.trim();
    if t.is_empty() || t.starts_with('[') {
        return t.to_owned();
    }
    let Ok(Value::Object(o)) = mod_api::serde_json::from_str::<Value>(t) else {
        return t.to_owned();
    };
    let mut out = String::from("[");
    for (i, (k, v)) in o.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(k);
        out.push('=');
        snbt(v, &mut out);
    }
    out.push(']');
    out
}

/// A stack of `item` with the components in `json` (the game's JSON form, as `Stack::components` gives it).
pub(crate) fn stack_with(item: mod_api::ItemKey, count: u32, json: &str) -> Option<mod_api::ItemStack> {
    // Nested: the launcher makes every crate-level fn an injection point, and its generated file names a
    // signature's types by their crate path, which a mod's `serde_json` (reached through `mod_api`) has none of.
    fn to_tag(v: &mod_api::serde_json::Value) -> mod_api::Tag {
        use mod_api::Tag;
        use mod_api::serde_json::Value;
        match v {
            Value::Null => Tag::String("".into()),
            Value::Bool(b) => Tag::Byte(i8::from(*b)),
            Value::Number(n) => match n.as_i64() {
                Some(i) => i32::try_from(i).map_or(Tag::Long(i), Tag::Int),
                None => Tag::Double(n.as_f64().unwrap_or(0.0).to_bits()),
            },
            Value::String(s) => Tag::String(s.as_str().into()),
            Value::Array(a) => Tag::List(a.iter().map(to_tag).collect()),
            Value::Object(o) => Tag::Compound(o.iter().map(|(k, v)| (k.as_str().into(), to_tag(v))).collect()),
        }
    }
    let mut stack = mod_api::ItemStack::new(item, count.max(1))?;
    if json.is_empty() {
        return Some(stack);
    }
    let v: mod_api::serde_json::Value = mod_api::serde_json::from_str(json).ok()?;
    if let mod_api::Tag::Compound(c) = to_tag(&v) {
        stack.set_components(c).ok()?;
    }
    Some(stack)
}
