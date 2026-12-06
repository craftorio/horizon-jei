//! The list's layout and pages.

use super::*;

/// The list fills the room right of the screen: whole cells, centred, the page row above and the search box below;
/// a column an area covers takes no items.
#[test]
fn the_grid_fills_the_room_beside_the_screen_and_skips_areas() {
    let screen = [126.0, 20.0, 195.0, 220.0];
    let l = layout(screen, [448.0, 252.0], &[]).unwrap();
    assert_eq!(l.grid.columns, 6);
    assert_eq!(l.grid.rows, 11);
    assert_eq!(l.cells.len(), 66);
    assert!(l.grid.origin[0] >= screen[0] + screen[2]);
    assert_eq!(l.search[1] + l.search[3], 248.0);
    // AE2's view cell column over the grid's first column.
    let column = [l.grid.origin[0] - 2.0, 20.0, 20.0, 100.0];
    let skipped = layout(screen, [448.0, 252.0], &[column]).unwrap();
    assert!(skipped.cells.len() < 66);
    assert!(
        skipped
            .cells
            .iter()
            .all(|&n| !crate::extra_areas::overlaps(skipped.grid.cell_rect(n), column))
    );
    // A panel reaching the page row pushes "<" right of it.
    let tall = [l.grid.origin[0] - 2.0, 2.0, 20.0, 100.0];
    let pushed = layout(screen, [448.0, 252.0], &[tall]).unwrap();
    assert!(!crate::extra_areas::overlaps(pushed.prev, tall));
    assert!(pushed.prev[0] < pushed.next[0]);
    assert_eq!(layout([0.0, 0.0, 440.0, 252.0], [448.0, 252.0], &[]), None);
}

#[test]
fn pages_round_up() {
    assert_eq!([pages(0, 60), pages(60, 60), pages(61, 60), pages(5, 0)], [1, 1, 2, 1]);
}
