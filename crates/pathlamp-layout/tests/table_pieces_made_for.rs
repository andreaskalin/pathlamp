//! Pieces of tables hold the plan of each table they cut, for the width and
//! the options they were made for: with others a debug build panics, and
//! says what they were made for (release 5, table-rows-as-pieces).
#![cfg(debug_assertions)]

use pathlamp_layout::{
    BlockMode, Glyphs, LayoutOptions, heights_pieces, layout_pieces, pieces_with_tables,
};
use pathlamp_markdown::parse;
use pathlamp_text::{AmbiguousWidth, TextStore};

/// What a table is laid out with.
struct With {
    width: usize,
    options: LayoutOptions,
    glyphs: Glyphs,
}

/// Which of the functions gets the pieces.
#[derive(Clone, Copy)]
enum Use {
    Layout,
    Heights,
}

/// Makes the pieces of a table of 201 rows of 8 cells, and uses the second
/// with what `change` makes other.
fn use_with(which: Use, change: impl FnOnce(&mut With)) {
    let row = "| some words ".repeat(8) + "|\n";
    let md = row.clone() + &"|---".repeat(8) + "|\n" + &row.repeat(200);
    let document = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut with = With {
        width: 80,
        options: LayoutOptions::default(),
        glyphs: Glyphs::Unicode,
    };
    let pieces = pieces_with_tables(&document, with.width, &with.options, with.glyphs);
    change(&mut with);
    let (width, options, glyphs) = (with.width, &with.options, with.glyphs);
    match which {
        Use::Layout => {
            layout_pieces(&document, &pieces, width, options, glyphs, 1..2, None);
        }
        Use::Heights => {
            heights_pieces(&document, &pieces, width, options, glyphs, 1..2);
        }
    }
}

/// For each change a test that lays a piece out and one that measures it.
macro_rules! panics_with_another {
    ($($name:ident: $change:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            #[should_panic(expected = "made for")]
            fn laid_out() {
                use_with(Use::Layout, $change);
            }

            #[test]
            #[should_panic(expected = "made for")]
            fn measured() {
                use_with(Use::Heights, $change);
            }
        }
    )*};
}

panics_with_another! {
    another_width: |with| with.width = 81;
    another_block_mode: |with| {
        let mode = ("b1".to_string(), BlockMode::Scroll);
        with.options.block_modes.extend([mode]);
    };
    another_tab_width: |with| with.options.tab_width = 8;
    another_ambiguous_width: |with| with.options.width.ambiguous = AmbiguousWidth::Wide;
    another_join_lines: |with| with.options.join_lines = false;
    other_glyphs: |with| with.glyphs = Glyphs::Ascii;
}

/// `wrap_lines` changes at each sideways scroll, and says nothing of tables.
#[test]
fn lines_wrapped_or_not_are_no_other_options() {
    for which in [Use::Layout, Use::Heights] {
        use_with(which, |with| with.options.wrap_lines = false);
    }
}
