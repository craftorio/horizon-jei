//! The item tags by name, for `#` search terms and tag ingredients. Sunrise lists the names
//! (`Tags::item_tag_names`); Horizon does not, so the names come from each item's tags
//! (`Tags::item_tags`). The table is made once and again after `tags_updated`.

use mod_api::*;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// Bumped by `tags_updated`: the table is made again on the next read.
pub(crate) static VERSION: AtomicU64 = AtomicU64::new(0);

/// (the version it was made at, tag name -> items in item registry order).
type Table = (u64, BTreeMap<String, Vec<ItemKey>>);
static TABLE: Mutex<Option<Table>> = Mutex::new(None);

/// The items of every item tag whose name contains `name` (`#ingot` finds `c:ingots` and `c:ingots/iron`).
pub(crate) fn matching(host: &dyn Host, name: &str) -> Vec<ItemKey> {
    let version = VERSION.load(Ordering::Relaxed);
    let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    if table.as_ref().is_none_or(|(v, t)| *v != version || t.is_empty()) {
        *table = Some((version, build(host)));
    }
    let Some((_, tags)) = table.as_ref() else {
        return Vec::new();
    };
    find(tags, name)
}

/// The tag that hides items from every recipe viewer (the common convention of NeoForge and Fabric).
pub(crate) const HIDDEN_TAG: &str = "c:hidden_from_recipe_viewers";

/// The items of the tag `c:hidden_from_recipe_viewers` (exactly that tag, not a longer name): out of the item list.
pub(crate) fn hidden(host: &dyn Host) -> Vec<ItemKey> {
    let version = VERSION.load(Ordering::Relaxed);
    let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    if table.as_ref().is_none_or(|(v, t)| *v != version || t.is_empty()) {
        *table = Some((version, build(host)));
    }
    table
        .as_ref()
        .and_then(|(_, tags)| tags.get(HIDDEN_TAG).cloned())
        .unwrap_or_default()
}

/// Walks every item once and files it under each of its tags.
fn build(host: &dyn Host) -> BTreeMap<String, Vec<ItemKey>> {
    let tags = host.tags();
    let mut names: std::collections::HashMap<TagKey, String> = std::collections::HashMap::new();
    let mut out: BTreeMap<String, Vec<ItemKey>> = BTreeMap::new();
    for item in host.item_keys() {
        for tag in tags.item_tags(item).unwrap_or_default() {
            let name = names
                .entry(tag)
                .or_insert_with(|| tags.name(tag).map(|n| n.to_string()).unwrap_or_default());
            if !name.is_empty() {
                out.entry(name.clone()).or_default().push(item);
            }
        }
    }
    out
}

/// The members of the tags whose name contains `name`, each item once, in the order of the tags' names.
fn find<K: Copy + PartialEq>(tags: &BTreeMap<String, Vec<K>>, name: &str) -> Vec<K> {
    let mut out: Vec<K> = Vec::new();
    for (_, items) in tags.iter().filter(|(n, _)| n.contains(name)) {
        for k in items {
            if !out.contains(k) {
                out.push(*k);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hidden_tag_is_the_common_one() {
        // `c:hidden_from_recipe_viewers`, as NeoForge and Fabric name it; a data pack lists items in it
        assert_eq!(HIDDEN_TAG, "c:hidden_from_recipe_viewers");
        let mut tags = BTreeMap::new();
        tags.insert(HIDDEN_TAG.to_owned(), vec![5]);
        tags.insert("c:ingots".to_owned(), vec![1]);
        assert_eq!(tags.get(HIDDEN_TAG), Some(&vec![5]));
        assert_eq!(find(&tags, "hidden_from"), vec![5]);
    }

    #[test]
    fn a_term_matches_every_tag_whose_name_contains_it() {
        let mut tags = BTreeMap::new();
        tags.insert("c:ingots".to_owned(), vec![1, 2]);
        tags.insert("c:ingots/iron".to_owned(), vec![1]);
        tags.insert("minecraft:logs".to_owned(), vec![3]);
        assert_eq!(find(&tags, "ingot"), vec![1, 2]);
        assert_eq!(find(&tags, "minecraft:logs"), vec![3]);
        assert!(find(&tags, "gem").is_empty());
    }
}
