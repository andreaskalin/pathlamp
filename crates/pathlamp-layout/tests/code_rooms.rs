//! [`code_rooms`]: the cells between the borders of a code block's frame,
//! which is the width a drawing of it is asked for at.

mod common;

use std::sync::Arc;

use common::{doc, width};
use pathlamp_draw::{Role, Run, TextDrawing};
use pathlamp_layout::{Glyphs, LayoutOptions, code_rooms, layout};

/// A code block at the top, in a list, and in a quote in a list.
const TEXT: &str = "\
```mermaid
a
```

- item

  ```mermaid
  b
  ```

- > ```rust
  > c
  > ```
";

const IDS: [&str; 3] = ["b1", "b2.1.2", "b2.2.1.1"];

/// A drawing one cell high and `cells` wide.
fn bar(cells: usize) -> Arc<TextDrawing> {
    Arc::new(TextDrawing {
        rows: vec![vec![Run {
            text: "x".repeat(cells),
            role: Role::Node,
        }]],
        width: cells,
    })
}

#[test]
fn a_room_is_the_widest_drawing_that_does_not_widen_the_frame() {
    let d = doc(TEXT);
    let ids = IDS.map(str::to_owned);
    for glyphs in [Glyphs::Unicode, Glyphs::Ascii] {
        for columns in [20, 40, 81] {
            let plain = LayoutOptions::default();
            let rooms = code_rooms(&d, &ids, columns, &plain, glyphs);
            assert_eq!(rooms.len(), 3, "{rooms:?}");
            assert_eq!(rooms["b1"], columns - 4);
            for (id, room) in rooms {
                let framed = |cells: usize| {
                    let mut options = LayoutOptions::default();
                    options
                        .drawings
                        .insert(id.clone().into(), bar(cells).into());
                    let laid_out = layout(&d, columns, &options, glyphs);
                    let of_block = laid_out.lines.iter().filter(|line| line.block == id);
                    of_block.map(width).max().unwrap()
                };
                assert_eq!(framed(room), framed(1), "{id} at {columns}");
                assert_eq!(framed(room + 1), framed(1) + 1, "{id} at {columns}");
            }
        }
    }
}

/// A numbered block's drawing has no gutter; a layout too narrow for a
/// frame still has a cell; only the blocks asked for are told.
#[test]
fn a_room_has_no_gutter_and_is_never_nothing() {
    let d = doc(TEXT);
    let one = ["b1".to_owned(), "b9".to_owned()];
    let options = LayoutOptions {
        code_line_numbers: true,
        ..LayoutOptions::default()
    };
    let at = |columns| code_rooms(&d, &one, columns, &options, Glyphs::Unicode);
    assert_eq!(at(20), [("b1".to_owned(), 16)].into());
    assert_eq!(at(3), [("b1".to_owned(), 1)].into());
}
