//! A reload keeps the cursor on its character when lines added above, in
//! the same paragraph, put the character on another row of its line, below
//! the screen (beside reload-character-above-top, release 2).

mod above_top_common;
mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use above_top_common::on_screen;
use column_motions_common::*;
use mouse_select_common::selecting;
use reload_while_typing_common::reload;

const HEIGHT: u16 = 7;

fn text(above: &str) -> String {
    let start = "p\n\n".repeat(4);
    format!("{start}{above}abcd efgh ijkl zeta mnop\nlast words\n\ntail\n\ntail\n")
}

#[test]
fn the_cursor_stays_on_its_character_on_the_last_row() {
    // `zeta` is on the first row of its line, which is the last of the
    // screen; with a line above it, on the second.
    let (mut view, _tmp) = selecting(&text(""), "a.md", 25, HEIGHT);
    column_on(&mut view);
    assert_eq!(place(&mut view, 9, 16), (9, 16));
    reload(&mut view, &text("one two three\n"));
    assert_eq!(here(&mut view), (10, 16));
    assert!(on_screen(&mut view, HEIGHT));
}
