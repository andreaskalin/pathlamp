//! Property tests of the XML plan (code 6, format-xml-layout) over
//! generated well-formed XML (`xml_common::xml`): it is accepted; every
//! byte that is not white space between tags is in exactly one piece,
//! in source order, inside its own line; every line gives at least one
//! row and `row_count` agrees with `rows`; a text cut inside the root
//! element, or given a second root, stops with an offset inside it.
//!
//! The properties of the laid-out rows (the map, the tokens read back)
//! are in `pathlamp-layout`'s `tests/format_xml.rs`.

mod common;
mod xml_common;

use common::{all_rows, lines};
use pathlamp_data::{Kind, plan};
use proptest::prelude::*;
use xml_common::xml;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn plan_accepts_every_generated_document(doc in xml(true)) {
        let p = plan(&doc.text, Kind::Xml);
        prop_assert!(p.is_ok(), "{:?}: {:?}", doc.text, p.err());
    }

    #[test]
    fn every_byte_but_white_space_between_tags_is_in_one_piece_in_order(doc in xml(true)) {
        let text = &doc.text;
        let p = plan(text, Kind::Xml).unwrap();
        let ranges = lines(text);
        let mut covered = vec![false; text.len()];
        let mut last_end = 0;
        for (line, rows) in all_rows(&p, text) {
            let range = ranges[line - 1].clone();
            prop_assert!(!rows.is_empty(), "line {} of {:?} has no row", line, text);
            for row in rows {
                for piece in row.pieces {
                    prop_assert!(piece.range.start < piece.range.end, "an empty piece in {text:?}");
                    prop_assert!(piece.range.start >= last_end, "order in {text:?}");
                    prop_assert!(
                        range.start <= piece.range.start && piece.range.end <= range.end,
                        "a row holds bytes of another line in {text:?}"
                    );
                    prop_assert!(text.is_char_boundary(piece.range.start));
                    prop_assert!(text.is_char_boundary(piece.range.end));
                    last_end = piece.range.end;
                    for b in piece.range {
                        prop_assert!(!covered[b]);
                        covered[b] = true;
                    }
                }
            }
        }
        for (i, &c) in covered.iter().enumerate() {
            if doc.required(i) {
                prop_assert!(c, "byte {} of {:?} is in no piece", i, text);
            }
        }
    }

    #[test]
    fn row_count_equals_the_rows_of_every_line(doc in xml(false)) {
        let text = &doc.text;
        let p = plan(text, Kind::Xml).unwrap();
        for (i, range) in lines(text).into_iter().enumerate() {
            let rows = p.rows(text, i + 1, range.clone());
            prop_assert!(!rows.is_empty());
            prop_assert_eq!(p.row_count(text, i + 1, range), rows.len());
        }
    }

    #[test]
    fn a_text_cut_inside_the_root_element_stops_inside_it(
        doc in xml(false),
        at in any::<prop::sample::Index>(),
    ) {
        let mut cut = at.index(doc.root_end);
        while !doc.text.is_char_boundary(cut) {
            cut -= 1;
        }
        let text = &doc.text[..cut];
        let e = plan(text, Kind::Xml);
        prop_assert!(e.is_err(), "{:?} is not valid", text);
        let e = e.unwrap_err();
        prop_assert!(e.offset <= text.len());
        prop_assert!(text.is_char_boundary(e.offset));
    }

    #[test]
    fn a_second_root_element_stops(doc in xml(false), second in "<[a-z]{1,3}/>") {
        let text = format!("{}{second}", doc.text);
        let e = plan(&text, Kind::Xml);
        prop_assert!(e.is_err(), "{:?} has two roots", text);
        let e = e.unwrap_err();
        prop_assert!(e.offset <= text.len());
        prop_assert!(e.offset >= doc.root_end, "{} is before the second root", e.offset);
    }
}
