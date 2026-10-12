//! At every tab width from 1 to 16 a line of a text document is drawn
//! with its tabs expanded to that width's stops, and the position map
//! covers every cell: all the cells of a tab map to the tab.

use codeless_layout::{Cell, Glyphs, LayoutOptions, layout};
use codeless_model::Document;
use codeless_text::TextStore;
use proptest::prelude::*;

proptest! {
    #[test]
    fn every_cell_of_a_line_maps_to_its_character_at_any_tab_width(
        tab_width in 1usize..=16,
        line in "[a-z\t]{1,24}",
    ) {
        let document = Document::from_text("t.txt", TextStore::from_bytes(line.as_bytes()));
        let options = LayoutOptions { tab_width, ..LayoutOptions::default() };
        let laid_out = layout(&document, 1_000, &options, Glyphs::Unicode);
        prop_assert_eq!(laid_out.lines.len(), 1);

        let mut col = 0;
        for (offset, c) in line.char_indices() {
            let width = if c == '\t' { tab_width - col % tab_width } else { 1 };
            prop_assert_eq!(laid_out.map.to_cell(offset), Some(Cell { line: 0, col }));
            for cell in col..col + width {
                prop_assert_eq!(laid_out.map.to_source(Cell { line: 0, col: cell }), Some(offset));
            }
            col += width;
        }
        let drawn: String = laid_out.lines[0].runs.iter().map(|run| run.text.as_str()).collect();
        prop_assert_eq!(drawn.len(), col);
        prop_assert_eq!(drawn.replace(' ', ""), line.replace('\t', ""));
    }
}
