//! Escape from a prompt after a reload that changed the text from the
//! cursor's character on: the character is gone, though the change starts at
//! its offset, and the screen does not scroll (typed-place-after-resize,
//! release 2).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_escape_common;
mod reload_while_typing_common;

use prompt_escape_common::*;

/// The cursor is on the last letter of the last word of a row, in the
/// middle of the screen. That word grows and goes to the next row.
#[test]
fn a_change_that_starts_at_the_cursor_does_not_scroll() {
    let old = format!(
        "# Head\n\n{}\n\n{}",
        "abcd ".repeat(60),
        "more\n\n".repeat(30)
    );
    let line: String = (0..60)
        .map(|n| if n == 47 { "abcXYZXYZ " } else { "abcd " })
        .collect();
    let new = format!("# Head\n\n{line}\n\n{}", "more\n\n".repeat(30));
    let reader = Reader {
        name: "a.md",
        text: &old,
        at: (3, 47 * 5 + 4),
    };
    let (before, plain) = reader.reloaded(&[&new]);
    assert_eq!(
        before.session["offset"], plain.session["offset"],
        "the fixture"
    );
    assert_eq!(before.row + 1, plain.row, "the fixture: on the next row");
    assert_eq!(before.top, plain.top, "the fixture: the plain reload");
    for way in WAYS {
        assert_eq!(reader.escaped(way, &new), plain, "{way}");
    }
}
