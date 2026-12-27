//! Where the ends of a selection are is not changed by a drawing it takes
//! whole (markdown 6, mermaid-copy), nor by the copy the release of a drag
//! makes: with the source shown again it is the reader's own range.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{copied, copy_on_select, drag, sel_range};

#[test]
fn a_drag_that_is_copied_keeps_its_ends_over_a_drawing() {
    let text = two();
    let code = text.find("flowchart").unwrap();
    for copies in [false, true] {
        let mut v = copying(&text);
        copy_on_select(&mut v.view, copies);
        let above = cell_of(&mut v.view, "one", 0);
        let inside = cell_of(&mut v.view, "Alpha", 2);
        drag(&mut v.view, above, inside);
        let whole = 6..blocks(&text)[0].end;
        assert_selected(&mut v, &text, whole.clone(), "drawn");
        assert_eq!(copied().len(), usize::from(copies));
        set_draw(&mut v.view, false);
        let range = sel_range(&mut v.view);
        assert_eq!(range, Some((6, code + 1)), "copied: {copies}");
    }
}
