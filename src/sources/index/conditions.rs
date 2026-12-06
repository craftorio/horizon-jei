//! Loot conditions: whether a pool or entry drops with a given tool (Silk Touch, shears, a player kill).

use super::*;

#[derive(Clone, Copy)]
pub(crate) struct Test {
    pub(crate) pass: bool,
    pub(crate) chance: f64,
    pub(crate) flags: u8,
}

pub(crate) const YES: Test = Test {
    pass: true,
    chance: 1.0,
    flags: 0,
};

/// Whether a loot condition's tool predicate matches the tool a source is read for.
pub(crate) fn tool_matches(v: &Value, tool: Tool) -> bool {
    let text = v.get("predicate").unwrap_or(&Value::Null).to_string();
    match tool {
        Tool::Hand => false,
        Tool::Silk => text.contains("silk_touch"),
        Tool::Shears => text.contains("shears"),
    }
}

/// One loot condition, tested for the source's tool.
pub(crate) fn condition(v: &Value, tool: Tool, depth: u32) -> Test {
    if depth > 16 {
        return Test { flags: MAYBE, ..YES };
    }
    // A named predicate: the tools are all a page needs of them.
    if let Value::String(name) = v {
        return match (name.contains("silk_touch"), name.contains("shear")) {
            (true, _) => Test {
                pass: tool == Tool::Silk,
                ..YES
            },
            (_, true) => Test {
                pass: tool == Tool::Shears,
                ..YES
            },
            _ => Test { flags: MAYBE, ..YES },
        };
    }
    let kind = v
        .get("type")
        .or_else(|| v.get("condition"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim_start_matches("minecraft:");
    let list = |key: &str| v.get(key).and_then(Value::as_array).map_or(&[][..], |a| a.as_slice());
    match kind {
        "random_chance" => Test {
            chance: v.get("chance").map_or(1.0, average),
            ..YES
        },
        "random_chance_with_enchanted_bonus" => Test {
            chance: v.get("unenchanted_chance").map_or(1.0, average),
            flags: LOOTING,
            ..YES
        },
        "table_bonus" => Test {
            chance: v
                .get("chances")
                .and_then(Value::as_array)
                .and_then(|c| c.first())
                .map_or(1.0, average),
            flags: FORTUNE,
            ..YES
        },
        "killed_by_player" => Test { flags: PLAYER, ..YES },
        "match_tool" => Test {
            pass: tool_matches(v, tool),
            ..YES
        },
        "survives_explosion" => YES,
        "block_state_property" | "match_block" => Test { flags: STATE, ..YES },
        "inverted" => {
            let t = v.get("term").map_or(YES, |t| condition(t, tool, depth + 1));
            if t.flags & (MAYBE | STATE) != 0 {
                t
            } else {
                Test {
                    pass: !t.pass,
                    chance: 1.0,
                    flags: t.flags,
                }
            }
        }
        "any_of" => {
            let mut out = Test {
                pass: false,
                chance: 0.0,
                flags: 0,
            };
            for t in list("terms").iter().map(|t| condition(t, tool, depth + 1)) {
                if t.pass {
                    out.pass = true;
                    out.chance = out.chance.max(t.chance);
                    out.flags |= t.flags;
                }
            }
            out
        }
        "all_of" => all(list("terms"), tool, depth + 1),
        _ => Test { flags: MAYBE, ..YES },
    }
}

/// All of a list of conditions (an `all_of`, or an entry's conditions).
pub(crate) fn all(list: &[Value], tool: Tool, depth: u32) -> Test {
    let mut out = YES;
    for t in list.iter().map(|t| condition(t, tool, depth)) {
        out.pass &= t.pass;
        out.chance *= t.chance;
        out.flags |= t.flags;
    }
    out
}

/// An entry's or pool's conditions, tested together.
pub(crate) fn conditions(v: &Value, tool: Tool) -> Test {
    let mut out = v
        .get("conditions")
        .and_then(Value::as_array)
        .map_or(YES, |l| all(l, tool, 0));
    match v.get("condition") {
        Some(Value::Array(l)) => {
            let t = all(l, tool, 0);
            out = Test {
                pass: out.pass && t.pass,
                chance: out.chance * t.chance,
                flags: out.flags | t.flags,
            };
        }
        Some(c) => {
            let t = condition(c, tool, 0);
            out = Test {
                pass: out.pass && t.pass,
                chance: out.chance * t.chance,
                flags: out.flags | t.flags,
            };
        }
        None => {}
    }
    out
}
