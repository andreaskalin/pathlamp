//! A click never scrolls: without the column cursor too, a click on any
//! screen line of a line taller than the screen leaves the view where it is
//! and puts the cursor on the row clicked.

mod click_keeps_view_common;
mod mouse_common;
mod mouse_select_common;

use click_keeps_view_common::*;
use proptest::prelude::*;

#[test]
fn a_click_on_any_row_of_a_tall_line_leaves_the_view() {
    every_row_is_clicked(false, false);
}

#[test]
fn a_click_on_any_row_of_a_tall_line_with_line_numbers_leaves_the_view() {
    every_row_is_clicked(false, true);
}

#[test]
fn a_click_at_the_edge_of_short_lines_scrolls_nothing() {
    edge_rows_of_short_lines_are_clicked(false);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_click_in_a_tall_line_leaves_the_view(clicked in clicked()) {
        clicked.check(false)?;
    }
}
