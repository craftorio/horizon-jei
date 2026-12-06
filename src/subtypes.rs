//! The list's subtypes, as JEI lists them from the creative tabs: a potion, splash potion, lingering potion and tipped
//! arrow for each registered potion (the `minecraft:potion` registry, in order), and an enchanted book for each
//! enchantment at each level (`ClientHost::enchantments`, registry order, level 1 up to its most). Each takes the
//! plain item's place in the list. Other items with variants in the creative tabs (goat horns, ominous bottles,
//! firework rockets, paintings) are still listed once.

use mod_api::*;

/// The items listed once per potion.
const POTION_ITEMS: [&str; 4] = [
    "minecraft:potion",
    "minecraft:splash_potion",
    "minecraft:lingering_potion",
    "minecraft:tipped_arrow",
];
const BOOK: &str = "minecraft:enchanted_book";

/// Every registered potion, in registry order (`ClientHost::potions` of Sunrise; Horizon reads the registry).
pub(crate) fn potions(host: &dyn Host) -> Vec<String> {
    host.registry_entries("minecraft:potion")
        .unwrap_or_default()
        .into_iter()
        .map(|id| id.to_string())
        .collect()
}

/// `items` (every item, in list order) as the panel's entries: the item and its components' JSON (empty for none).
///
/// Horizon has no creative tabs, so a potion item lists every registered potion.
pub(crate) fn entries(host: &dyn ClientHost, items: &[ItemKey]) -> Vec<(ItemKey, String)> {
    let potions = potions(host);
    let books: Vec<(String, u32)> = host.enchantments().into_iter().map(|e| (e.id, e.max_level)).collect();
    expand(items, |k| k.id(host), &potions, &books)
}

/// The entries of `items`: one per potion for a potion item, one per enchantment level for the enchanted book.
fn expand<K: Copy>(
    items: &[K],
    id_of: impl Fn(&K) -> String,
    potions: &[String],
    books: &[(String, u32)],
) -> Vec<(K, String)> {
    let mut out = Vec::with_capacity(items.len());
    for k in items {
        let id = id_of(k);
        if POTION_ITEMS.contains(&id.as_str()) && !potions.is_empty() {
            out.extend(potions.iter().map(|p| (*k, potion_json(p))));
        } else if id == BOOK && !books.is_empty() {
            out.extend(
                books
                    .iter()
                    .flat_map(|(e, most)| (1..=*most).map(move |level| (*k, book_json(e, level)))),
            );
        } else {
            out.push((*k, String::new()));
        }
    }
    out
}

/// `PotionContents.createItemStack`'s component: `{"minecraft:potion_contents":{"potion":"<id>"}}`.
pub(crate) fn potion_json(potion: &str) -> String {
    format!(
        r#"{{"minecraft:potion_contents":{{"potion":{}}}}}"#,
        mod_api::serde_json::Value::String(potion.to_owned())
    )
}

/// `EnchantmentHelper.createBook`'s component: `{"minecraft:stored_enchantments":{"<id>":<level>}}`.
pub(crate) fn book_json(enchantment: &str, level: u32) -> String {
    format!(
        r#"{{"minecraft:stored_enchantments":{{{}:{level}}}}}"#,
        mod_api::serde_json::Value::String(enchantment.to_owned())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtype_components_are_the_games_json() {
        assert_eq!(
            potion_json("minecraft:long_swiftness"),
            r#"{"minecraft:potion_contents":{"potion":"minecraft:long_swiftness"}}"#
        );
        assert_eq!(
            book_json("minecraft:sharpness", 5),
            r#"{"minecraft:stored_enchantments":{"minecraft:sharpness":5}}"#
        );
        // Both read back as the component values a subtype's focus compares.
        let v: mod_api::serde_json::Value = mod_api::serde_json::from_str(&book_json("minecraft:mending", 1)).unwrap();
        assert_eq!(v["minecraft:stored_enchantments"]["minecraft:mending"], 1);
        assert_eq!(
            crate::api::component_value(&potion_json("minecraft:water"), "minecraft:potion_contents").as_deref(),
            Some(r#"{"potion":"minecraft:water"}"#)
        );
    }

    /// A potion item lists one entry per potion, the book one per enchantment level; others stay one entry.
    #[test]
    fn subtypes_take_the_plain_items_place() {
        let ids = ["minecraft:stone", "minecraft:potion", "minecraft:enchanted_book"];
        let potions = vec!["minecraft:water".to_owned(), "minecraft:swiftness".to_owned()];
        let books = vec![("minecraft:sharpness".to_owned(), 2)];
        let out = expand(&[0usize, 1, 2], |k| ids[*k].to_owned(), &potions, &books);
        let kinds: Vec<String> = out.iter().map(|(_, c)| c.clone()).collect();
        assert_eq!(kinds.len(), 5);
        assert_eq!(kinds[0], "");
        assert_eq!(kinds[1], potion_json("minecraft:water"));
        assert_eq!(kinds[4], book_json("minecraft:sharpness", 2));
    }
}
