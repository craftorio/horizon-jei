//! The state's tests: `/jei show` waiting for its screen, and the bookmarks.

use super::*;

// jeiA: `/jei show` on a mod's output, and the window kept when the index is made again.
#[cfg(test)]
mod show_tests {
    use super::*;
    use crate::view::Role;

    fn k(n: u32) -> ItemKey {
        mod_api::__private::parts_installation::item_key(n)
    }

    fn cat(id: &str) -> Category {
        Category {
            id: id.to_owned(),
            title: id.to_owned(),
            icon: None,
            catalysts: Vec::new(),
        }
    }

    /// AE2's inscriber card for the logic processor: printed silicon, redstone and the printed circuit in, the
    /// processor out.
    fn inscriber(category: usize) -> Card {
        let mut c = Card::new(category, [97.0, 64.0], "ae2:inscriber/logic_processor");
        c.slot([1.0, 1.0], Role::Input, vec![(k(11), 1)]);
        c.slot([19.0, 24.0], Role::Input, vec![(k(12), 1)]);
        c.slot([1.0, 47.0], Role::Input, vec![(k(10), 1)]);
        c.slot([69.0, 25.0], Role::Output, vec![(k(20), 1)]);
        c
    }

    fn jei() -> Jei {
        let mut j = Jei::default();
        j.ids.insert("ae2:printed_silicon".into(), k(10));
        j.ids.insert("ae2:printed_logic_processor".into(), k(11));
        j.ids.insert("minecraft:redstone".into(), k(12));
        j.ids.insert("ae2:logic_processor".into(), k(20));
        j.categories = vec![cat("minecraft:crafting"), cat("ae2:inscriber")];
        j.built = Some((1, 1));
        j
    }

    #[test]
    fn show_opens_on_a_mods_output() {
        let mut j = jei();
        j.cards = vec![inscriber(1)];
        assert_eq!(j.ask_show("ae2:logic_processor".into(), String::new(), false, 0), None);
        let w = j.window.clone().expect("the window opens on the processor's recipe");
        assert_eq!(w.tabs, vec![(1, vec![0])]);
        // Its inputs' uses find the same card.
        j.close();
        assert_eq!(j.ask_show("ae2:printed_silicon".into(), String::new(), true, 0), None);
        assert!(j.window.is_some());
    }

    /// A show asked before the server's recipes arrived waits for the index and opens once the card is there; one
    /// that still finds nothing gives up after `SHOW_WAIT` with a line to say.
    #[test]
    fn show_waits_for_the_index() {
        let mut j = jei();
        assert_eq!(
            j.ask_show("ae2:logic_processor".into(), String::new(), false, 1_000),
            None
        );
        assert!(j.window.is_none());
        assert!(j.pending_show.is_some());
        // The same index: not tried again.
        assert_eq!(j.try_show(2_000), None);
        assert!(j.pending_show.is_some());
        // The recipes arrived: the index is made again with the card, and the show opens.
        j.cards = vec![inscriber(1)];
        j.built = Some((1, 2));
        assert_eq!(j.try_show(3_000), None);
        assert!(j.window.is_some());
        assert!(j.pending_show.is_none());

        let mut j = jei();
        assert_eq!(j.ask_show("ae2:logic_processor".into(), String::new(), false, 0), None);
        assert_eq!(
            j.try_show(SHOW_WAIT),
            Some("[jei] No recipes for ae2:logic_processor".to_owned())
        );
        assert!(j.pending_show.is_none());
        assert_eq!(j.ask_show("ae2:nothing".into(), String::new(), false, 0), None);
        assert_eq!(
            j.try_show(SHOW_WAIT + 1),
            Some("[jei] Unknown item ae2:nothing".to_owned())
        );
    }

    /// Making the index again keeps the open window on its category and page, its cards found again.
    #[test]
    fn the_window_stays_through_a_rebuild() {
        let mut j = jei();
        j.cards = vec![inscriber(1), inscriber(1)];
        assert!(j.open(Focus::Item(k(20)), false));
        j.window.as_mut().unwrap().page = 1;
        // The sources arrive: a category is added before the inscriber's and the cards move.
        let old = std::mem::replace(
            &mut j.categories,
            vec![cat("minecraft:crafting"), cat("jei:world_gen"), cat("ae2:inscriber")],
        );
        j.cards = vec![Card::new(1, [10.0, 10.0], "x"), inscriber(2), inscriber(2)];
        j.reopen_after_rebuild(&old);
        let w = j.window.clone().expect("still open");
        assert_eq!(w.tabs, vec![(2, vec![1, 2])]);
        // A held recipe stays held on its card's new index.
        j.window.as_mut().unwrap().hold = Some(Hold {
            card: 1,
            recipe: "ae2:inscriber/logic_processor".into(),
            since: 5,
            picks: Vec::new(),
        });
        let old2 = j.categories.clone();
        j.cards.insert(0, Card::new(1, [10.0, 10.0], "y"));
        j.reopen_after_rebuild(&old2);
        assert_eq!(
            j.window
                .as_ref()
                .and_then(|w| w.hold.as_ref())
                .map(|h| (h.card, h.since)),
            Some((2, 5))
        );
        assert_eq!((w.tab, w.page), (0, 1));
        // A focus that finds nothing in the new index closes.
        let old = std::mem::replace(&mut j.categories, vec![cat("minecraft:crafting")]);
        j.cards = Vec::new();
        j.reopen_after_rebuild(&old);
        assert!(j.window.is_none());
    }
}

#[cfg(test)]
mod bookmark_tests {
    use super::*;

    fn k(n: u32) -> ItemKey {
        mod_api::__private::parts_installation::item_key(n)
    }

    #[test]
    fn a_recipe_bookmark_is_apart_from_its_items_and_opens_that_recipe() {
        let mut j = Jei::default();
        j.toggle_bookmark(k(1));
        j.toggle_bookmark_of(k(1), "minecraft:iron_ingot_from_nuggets");
        assert_eq!(j.bookmarks.len(), 2);
        assert!(matches!(j.bookmark_focus(0), Some(Focus::Item(_))));
        assert!(matches!(j.bookmark_focus(1), Some(Focus::Recipe(ref r)) if r == "minecraft:iron_ingot_from_nuggets"));
        j.toggle_bookmark_of(k(1), "minecraft:iron_ingot_from_nuggets");
        assert_eq!((j.bookmarks.len(), j.bookmark_recipes.len()), (1, 1));
        j.remove_bookmark(0);
        assert!(j.bookmarks.is_empty() && j.bookmark_recipes.is_empty());
    }
}
