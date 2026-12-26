//! The record view of a delimited file: the characters of a quoted field
//! with line breaks and doubled quotes map to where they are written there
//! too, in the label and in the value.

use pathlamp_layout::{Glyphs, LayoutOptions, layout_record};
use pathlamp_text::TextStore;

#[test]
fn a_record_shows_its_fields_from_where_they_are_written() {
    let text = "k,\"x\n\"\"y\"\" z\"\nb,\"a\r\n\"\"c\"\" \\\\d &amp;e\"\n";
    let doc = pathlamp_source::parse_table("t.csv", TextStore::from_bytes(text.as_bytes()));
    let options = LayoutOptions::default();
    let layout = layout_record(&doc, &doc.blocks[0].id, 1, 60, &options, Glyphs::Unicode);
    for (written, line) in [("k", 0), ("b", 0), ("x", 1), ("y", 1), ("z", 1)]
        .into_iter()
        .chain([("a\r", 1), ("c", 1), ("\\d", 1), ("&", 1), ("e", 1)])
    {
        let offset = text.find(written).unwrap();
        let cell = layout.map.to_cell(offset).unwrap();
        assert_eq!(cell.line, line, "{written:?}");
        let shown: String = layout.lines[line]
            .runs
            .iter()
            .map(|r| r.text.as_str())
            .collect();
        let drawn = shown.chars().nth(cell.col);
        assert_eq!(drawn, written.chars().next(), "{written:?} in {shown:?}");
        assert_eq!(layout.map.to_source(cell), Some(offset));
    }
}
