//! The list's layout: where it goes beside the screen, its cells and pages.

use super::*;

/// Where the list sits this frame: its whole rect, the grid and its usable cells, the page row's buttons and the search
/// box. None when there is no room beside the screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layout {
    pub rect: [f32; 4],
    pub grid: Grid,
    pub cells: Vec<usize>,
    pub prev: [f32; 4],
    pub next: [f32; 4],
    pub search: [f32; 4],
}

/// The list's layout right of `screen` on a GUI of size `gui`, around `areas`.
pub(crate) fn layout(screen: [f32; 4], gui: [f32; 2], areas: &[[f32; 4]]) -> Option<Layout> {
    let left = screen[0] + screen[2] + MARGIN;
    let width = gui[0] - MARGIN - left;
    let columns = (width / CELL).floor() as usize;
    let top = MARGIN + NAV;
    let bottom = gui[1] - MARGIN - SEARCH - 2.0;
    let rows = ((bottom - top) / CELL).floor() as usize;
    if columns == 0 || rows == 0 {
        return None;
    }
    let grid_w = columns as f32 * CELL;
    let x = (left + (width - grid_w) / 2.0).floor();
    let grid = Grid {
        origin: [x, top],
        columns,
        rows,
        cell: CELL,
    };
    // Areas grown by 2 pixels: a panel's shadow or border (the effects panel's) never touches an item.
    let padded: Vec<[f32; 4]> = areas
        .iter()
        .map(|a| [a[0] - 2.0, a[1] - 2.0, a[2] + 4.0, a[3] + 4.0])
        .collect();
    let cells = grid.open_cells(&padded);
    // The page row keeps clear of the areas too: "<" moves right past any that covers it.
    let mut prev_x = x;
    while let Some(a) = areas
        .iter()
        .find(|&&a| crate::extra_areas::overlaps([prev_x, MARGIN, 13.0, 13.0], a))
    {
        prev_x = (a[0] + a[2] + 1.0).ceil();
        if prev_x > x + grid_w - 40.0 {
            prev_x = x;
            break;
        }
    }
    Some(Layout {
        rect: [x, MARGIN, grid_w, gui[1] - 2.0 * MARGIN],
        grid,
        cells,
        prev: [prev_x, MARGIN, 13.0, 13.0],
        next: [x + grid_w - 13.0, MARGIN, 13.0, 13.0],
        // Room for the options button right of the box (`options::button_rect`).
        search: [x, gui[1] - MARGIN - SEARCH, grid_w - SEARCH - 2.0, SEARCH],
    })
}

/// The number of pages `count` items take in `per_page` cells (at least one).
pub(crate) fn pages(count: usize, per_page: usize) -> usize {
    if per_page == 0 {
        1
    } else {
        count.div_ceil(per_page).max(1)
    }
}
