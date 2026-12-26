//! The cells of an ordinary table, with rows that are short of them or have
//! too many. A cell that is missing at the end of a row and an empty one are
//! the same here.

use pathlamp_markdown::parse;
use pathlamp_model::{Alignment, BlockKind, Span};
use pathlamp_text::TextStore;

/// The source of a cell: from its first span to its last.
fn source<'m>(md: &'m str, spans: &[Span]) -> &'m str {
    match (spans.first(), spans.last()) {
        (Some(first), Some(last)) => &md[first.source.start.offset..last.source.end.offset],
        _ => "",
    }
}

#[test]
fn every_cell_is_in_its_column_with_its_own_source() {
    let md = "| a | *b* | c |\n|:--|:-:|--:|\n| one | two | three |\n| x |\n| | y |\n\
              | 日本 | 語 | z | extra |\n";
    let lf = md.to_string();
    for md in [lf.clone(), lf.replace('\n', "\r\n")] {
        let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
        let [table] = doc.blocks.as_slice() else {
            panic!("{} blocks", doc.blocks.len());
        };
        let BlockKind::Table { alignments, widths } = &table.kind else {
            panic!("no table: {table:?}");
        };
        assert_eq!(
            alignments,
            &[Alignment::Left, Alignment::Center, Alignment::Right]
        );
        assert_eq!(widths, &[4, 3, 5]);
        let rows: Vec<Vec<&str>> = table
            .rows
            .iter()
            .map(|row| {
                assert!(row.len() <= 3, "{row:?}");
                (0..3)
                    .map(|c| row.get(c).map_or("", |cell| source(&md, cell)))
                    .collect()
            })
            .collect();
        assert_eq!(
            rows,
            [
                ["a", "*b*", "c"],
                ["one", "two", "three"],
                ["x", "", ""],
                ["", "y", ""],
                ["日本", "語", "z"],
            ]
        );
    }
}
