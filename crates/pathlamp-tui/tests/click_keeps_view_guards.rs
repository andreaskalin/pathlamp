//! What holds before the change: with the column cursor on, a click in a
//! line taller than the screen leaves the view where it is and puts the
//! cursor on what was clicked.

mod click_keeps_view_common;
mod mouse_common;
mod mouse_select_common;

use click_keeps_view_common::*;
use proptest::prelude::*;

#[test]
fn a_click_on_any_row_with_the_column_cursor_leaves_the_view() {
    every_row_is_clicked(true, false);
}

#[test]
fn a_click_on_any_row_with_the_column_cursor_and_line_numbers_leaves_the_view() {
    every_row_is_clicked(true, true);
}

#[test]
fn a_click_at_the_edge_of_short_lines_with_the_column_cursor_scrolls_nothing() {
    edge_rows_of_short_lines_are_clicked(true);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_click_with_the_column_cursor_leaves_the_view(clicked in clicked()) {
        clicked.check(true)?;
    }
}
