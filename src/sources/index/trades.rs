//! Villager trades.

use super::*;

/// The villager trades, from `villager_trade/<folder>/<level>/<name>`, each under the professions that offer it.
///
/// The folder is not always a profession: `smith/2/emerald_bell` is shared by the armorer, the toolsmith and the
/// weaponsmith. Who offers what is `tags/villager_trade/<profession>/level_<n>` (or a wandering trader's
/// `buying`/`common`/`uncommon`), whose nested tags (`#common_smith/level_2`) are groups, not professions. A trade
/// no tag lists keeps its folder's name.
pub(crate) fn trades(data: &Data, index: &mut Index) {
    let stack = |v: &Value| {
        Some((
            qualify(v.get("id")?.as_str()?),
            v.get("count").and_then(Value::as_u64).unwrap_or(1).clamp(1, 64) as u32,
        ))
    };
    let mut groups = HashSet::new();
    for tag in data.trade_tags.values() {
        for v in tag.get("values").and_then(Value::as_array).into_iter().flatten() {
            let name = v.as_str().or_else(|| v.get("id").and_then(Value::as_str)).unwrap_or("");
            if let Some(inner) = name.strip_prefix('#') {
                groups.insert(qualify(inner));
            }
        }
    }
    let mut owners: HashMap<String, Vec<(String, Option<u32>)>> = HashMap::new();
    let mut tag_ids: Vec<&String> = data.trade_tags.keys().filter(|id| !groups.contains(*id)).collect();
    tag_ids.sort();
    for id in tag_ids {
        let path = id.split_once(':').map_or(id.as_str(), |p| p.1);
        let (who, rest) = path.split_once('/').unwrap_or((path, ""));
        let level = rest.strip_prefix("level_").and_then(|l| l.parse().ok());
        let mut listed = BTreeSet::new();
        tag_biomes(&data.trade_tags, id, 0, &mut listed);
        for trade in listed {
            let list = owners.entry(trade).or_default();
            if !list.iter().any(|(w, l)| w == who && *l == level) {
                list.push((who.to_owned(), level));
            }
        }
    }
    for (id, trade) in &data.trades {
        let Some(gives) = trade.get("gives").and_then(stack) else {
            continue;
        };
        let mut wants: Vec<(String, u32)> = trade.get("wants").and_then(stack).into_iter().collect();
        wants.extend(trade.get("additional_wants").and_then(stack));
        let who = match owners.get(id) {
            Some(list) => list.clone(),
            None => {
                let path = id.split_once(':').map_or(id.as_str(), |p| p.1);
                let mut parts = path.split('/');
                let folder = parts.next().unwrap_or(path).to_owned();
                vec![(
                    folder,
                    parts.next().and_then(|l| l.trim_start_matches("level_").parse().ok()),
                )]
            }
        };
        for (who, level) in who {
            index.trades.push(Trade {
                who,
                level,
                wants: wants.clone(),
                gives: gives.clone(),
            });
        }
    }
    index.trades.sort_by(|a, b| {
        a.who
            .cmp(&b.who)
            .then_with(|| a.level.cmp(&b.level))
            .then_with(|| a.gives.0.cmp(&b.gives.0))
    });
}

#[cfg(test)]
mod trade_tests {
    use super::*;

    /// 26.3 keeps trades several professions share in a folder of their own (`smith/2/emerald_bell`); the tags say
    /// who offers them. A trade no tag lists keeps its folder's name.
    #[test]
    fn shared_trades_go_to_the_professions_their_tags_name() {
        let mut data = Data::default();
        let trade =
            |gives: &str| json!({ "gives": { "id": gives }, "wants": { "id": "minecraft:emerald", "count": 36 } });
        data.trades
            .insert("minecraft:smith/2/emerald_bell".into(), trade("minecraft:bell"));
        data.trades.insert(
            "minecraft:armorer/2/emerald_chainmail_boots".into(),
            trade("minecraft:chainmail_boots"),
        );
        data.trades.insert(
            "minecraft:wandering_trader/emerald_acacia_log".into(),
            trade("minecraft:acacia_log"),
        );
        data.trades
            .insert("minecraft:unlisted/1/emerald_stick".into(), trade("minecraft:stick"));
        data.trade_tags.insert(
            "minecraft:common_smith/level_2".into(),
            json!({ "values": ["minecraft:smith/2/emerald_bell"] }),
        );
        for who in ["armorer", "toolsmith", "weaponsmith"] {
            let mut values = vec![json!("#minecraft:common_smith/level_2")];
            if who == "armorer" {
                values.push(json!("minecraft:armorer/2/emerald_chainmail_boots"));
            }
            data.trade_tags
                .insert(format!("minecraft:{who}/level_2"), json!({ "values": values }));
        }
        data.trade_tags.insert(
            "minecraft:wandering_trader/common".into(),
            json!({ "values": [{ "id": "minecraft:wandering_trader/emerald_acacia_log", "required": false }] }),
        );
        let mut index = Index::default();
        trades(&data, &mut index);
        let who = |item: &str| {
            index
                .trades
                .iter()
                .filter(|t| t.gives.0 == item)
                .map(|t| (t.who.as_str(), t.level))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            who("minecraft:bell"),
            [("armorer", Some(2)), ("toolsmith", Some(2)), ("weaponsmith", Some(2))]
        );
        assert_eq!(who("minecraft:chainmail_boots"), [("armorer", Some(2))]);
        assert_eq!(who("minecraft:acacia_log"), [("wandering_trader", None)]);
        assert_eq!(who("minecraft:stick"), [("unlisted", Some(1))]);
        // No group is ever a villager.
        assert!(index.trades.iter().all(|t| t.who != "common_smith" && t.who != "smith"));
    }
}
