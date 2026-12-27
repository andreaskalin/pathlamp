//! A byte order mark before a code block has no width: it takes nothing off
//! the lines of the block.

mod common;

use common::{doc, text};
use pathlamp_layout::{Glyphs, LayoutOptions, layout};

#[test]
fn the_lines_keep_their_indent() {
    let shown = |md: &str| -> Vec<String> {
        let laid = layout(&doc(md), 40, &LayoutOptions::default(), Glyphs::Unicode);
        laid.lines
            .iter()
            .map(|line| text(line).to_string())
            .collect()
    };
    let md = "```\n  a\n b\n\tc\n```\n";
    let plain = shown(md);
    assert!(plain[1].contains("  a"), "{plain:?}");
    assert_eq!(shown(&format!("\u{feff}{md}")), plain);
}
