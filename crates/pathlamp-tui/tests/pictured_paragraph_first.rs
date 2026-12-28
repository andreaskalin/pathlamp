//! The first row of a formula's room, where a link definition or a task's box
//! is written right before the formula (markdown 6,
//! text-beside-a-formula-has-its-row): the box is beside the picture, and what
//! is selected, copied and clicked there is the formula, with its dollar signs,
//! and not what is before it. The same while the room is empty, its size known
//! and its picture not there yet.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use serde_json::json;

const TEX: &str = "x^2";

/// The columns and the rows of its picture.
const SIZE: (u16, u16) = (7, 3);

/// The box of a task before the formula, and what its row begins with.
const BOXED: [(&str, &str); 7] = [
    ("- [ ]\n  $$x^2$$\n  below\n", "• ☐"),
    ("- [x]\n  $$x^2$$\n", "• ☑"),
    ("- [ ]\r\n  $$x^2$$\r\n  below\r\n", "• ☐"),
    ("- [ ] \n  $$\n  x^2\n  $$\n  $$y$$\n", "• ☐"),
    ("> - [x]\n>   $$x^2$$\n>   below\n", "│ • ☑"),
    ("- one\n  - [ ]\n    $$x^2$$\n    below\n", "  ◦ ☐"),
    ("- [a]: b\n  [ ]\n  $$x^2$$\n  below\n", "• ☐"),
];

/// A viewer on `text` with the pictures of its formulas or, if not `there`,
/// with their sizes alone.
fn shown(text: &str, there: bool) -> Viewer {
    let size = (40, 16);
    let pictures = [(TEX, SIZE), ("y", (4, 1))];
    let mut v = pictured(text, size, &Pictures::of(pictures));
    assert_eq!(nth_picture(&mut v.view, 0).tex, TEX, "the premise");
    if !there {
        let sizes = Pictures::default();
        for (tex, size) in pictures {
            sizes.put_size(tex, size);
        }
        let rows = screen(&mut v.view);
        v = pictured(text, size, &sizes);
        assert_eq!(pictures_on(&mut v.view), [], "the premise");
        assert_eq!(body(&mut v.view), rows[1..rows.len() - 1], "{text:?}");
    }
    v
}

/// The text goes on under the picture, with no row between.
#[test]
fn the_box_is_on_the_first_row_of_the_picture() {
    for (text, before) in BOXED {
        for there in [true, false] {
            for join_lines in [true, false] {
                let mut v = shown(text, there);
                let value = json!({"name": "view.join_lines", "value": join_lines});
                ok(&mut v.view, "config.set", value);
                settle(&mut v.view);
                let what = format!("{there}, joined {join_lines}: {text:?}");
                let rows = body(&mut v.view);
                let with_box = |row: &&String| row.contains(['☐', '☑']);
                assert_eq!(rows.iter().filter(with_box).count(), 1, "{what}");
                let first = rows.iter().position(|row| with_box(&row)).unwrap();
                assert_eq!(rows[first].trim_end(), before, "{what}");
                let under = usize::from(SIZE.1) + usize::from(text.contains("$$y$$"));
                let of_room = &rows[first + 1..first + under];
                let blank = |row: &String| row.trim_matches([' ', '│']).is_empty();
                assert!(of_room.iter().all(blank), "{what}: {rows:#?}");
                if text.contains("below") {
                    let row = &rows[first + under];
                    assert!(row.ends_with("below"), "{what}: {rows:#?}");
                }
                if there {
                    let picture = nth_picture(&mut v.view, 0);
                    let col = u16::try_from(before.chars().count()).unwrap() + 2;
                    let at = (col, u16::try_from(first).unwrap() + 1);
                    assert_eq!(picture, whole(TEX, at, SIZE), "{what}");
                }
            }
        }
    }
}
