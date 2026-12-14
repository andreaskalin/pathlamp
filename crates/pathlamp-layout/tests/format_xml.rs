//! A `line` block of XML laid out as the rows of its plan (code 6,
//! format-xml-layout): one element per row, two spaces of indent per
//! depth (class `prefix`, no source); text, mixed content,
//! `xml:space="preserve"`, comments, CDATA and processing instructions
//! as written; a token over several source lines gives one row per line,
//! the later ones as written with no indent; the runs carry the
//! `token.*` classes the highlighter gives XML on a short line.
//!
//! Property tests over generated well-formed XML (`xml_common::xml`):
//!
//! * **Every row maps to the part of the file it shows** (criterion 2):
//!   each cell with a source shows the character at that offset; the
//!   cells that map to nothing are the indent in front of a line; every
//!   byte that is not white space between tags is shown exactly once,
//!   and what is shown is in source order over the whole layout.
//! * **Formatting changes no content** (criterion 3): the text of the
//!   layout's lines at a very large width is valid XML whose tokens are
//!   the source's (text that is only white space aside), and the inside
//!   of every element with text is byte for byte the source's.

mod format_common;
#[path = "../../pathlamp-data/tests/xml_common/mod.rs"]
mod xml_common;

use format_common::*;
use pathlamp_data::Kind;
use pathlamp_layout::{Cell, Glyphs, Layout, layout};
use pathlamp_text::{graphemes, sanitise};
use proptest::prelude::*;
use xml_common::{Xml, element_insides, significant_tokens, xml};

/// `text` as an XML document laid out with its plan at `width`.
fn lay_xml(text: &str, width: usize, wrap: bool) -> Layout {
    let p = plan_of(text, Kind::Xml);
    layout(
        &text_doc(text),
        width,
        &formatted(&p, wrap),
        Glyphs::Unicode,
    )
}

// ---------------------------------------------------------------------
// One element per row, indented two spaces per depth (criterion 1).
// ---------------------------------------------------------------------

const CATALOG: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8"?>"#,
    r#"<catalog lang="en">"#,
    r#"<book id="b1" year="2024">"#,
    r#"<title>Rust &amp; XML</title>"#,
    r#"<tags><tag>one</tag><tag>two</tag></tags>"#,
    r#"<cover href="c.png"/>"#,
    r#"</book>"#,
    r#"<book id="b2"><title> spaced </title></book>"#,
    r#"</catalog>"#,
);

const CATALOG_ROWS: [&str; 14] = [
    r#"<?xml version="1.0" encoding="UTF-8"?>"#,
    r#"<catalog lang="en">"#,
    r#"  <book id="b1" year="2024">"#,
    r#"    <title>Rust &amp; XML</title>"#,
    r#"    <tags>"#,
    r#"      <tag>one</tag>"#,
    r#"      <tag>two</tag>"#,
    r#"    </tags>"#,
    r#"    <cover href="c.png"/>"#,
    r#"  </book>"#,
    r#"  <book id="b2">"#,
    r#"    <title> spaced </title>"#,
    r#"  </book>"#,
    r#"</catalog>"#,
];

#[test]
fn one_line_xml_is_one_element_per_row_indented_two_spaces_per_depth() {
    let l = lay_xml(CATALOG, 80, true);
    assert_eq!(texts(&l), CATALOG_ROWS);
    for line in &l.lines {
        assert_eq!(line.block, "b1");
        assert_eq!(line.source.start.line, 1);
    }
}

#[test]
fn a_source_document_s_line_is_formatted_as_a_text_document_s_is() {
    let p = plan_of(CATALOG, Kind::Xml);
    let options = formatted(&p, true);
    let source = layout(&token_doc(CATALOG), 80, &options, Glyphs::Unicode);
    assert_eq!(texts(&source), CATALOG_ROWS);
}

#[test]
fn the_indent_maps_to_nothing() {
    let l = lay_xml(CATALOG, 80, true);
    assert_eq!(texts(&l), CATALOG_ROWS);
    assert!(unmapped(&l, 0).is_empty());
    assert_eq!(unmapped(&l, 2), [0, 1]);
    assert_eq!(class_at(&l.lines[2], 0).as_deref(), Some("prefix"));
    assert_eq!(unmapped(&l, 5), [0, 1, 2, 3, 4, 5]);
    // `    <title> spaced </title>`: the text's spaces are the file's.
    assert_eq!(unmapped(&l, 11), [0, 1, 2, 3]);
    let space = CATALOG.find("> spaced").unwrap() + 1;
    assert_eq!(l.map.to_cell(space), Some(Cell { line: 11, col: 11 }));
    assert_eq!(l.map.to_source(Cell { line: 11, col: 11 }), Some(space));
}

#[test]
fn an_indented_file_is_re_indented_to_two_spaces() {
    let text = "<a>\n        <b>x</b>\n    <c>\n <d/>\n    </c>\n</a>\n";
    let l = lay_xml(text, 80, true);
    assert_eq!(
        texts(&l),
        ["<a>", "  <b>x</b>", "  <c>", "    <d/>", "  </c>", "</a>"]
    );
}

// ---------------------------------------------------------------------
// Shown as written (criterion 4).
// ---------------------------------------------------------------------

#[test]
fn mixed_content_a_preserved_subtree_and_a_comment_are_shown_as_written() {
    let text = concat!(
        "<doc>",
        "<p>Some <b>bold</b>  and <i>it</i>.</p>",
        r#"<pre xml:space="preserve"> <a> x </a>  <b/> </pre>"#,
        "<!--  a <b>comment</b> & more -->",
        "<?pi some data?>",
        "<code><![CDATA[a < b && c > d]]></code>",
        "</doc>",
    );
    let l = lay_xml(text, 200, true);
    let t = texts(&l);
    assert_eq!(t[0], "<doc>");
    assert_eq!(t[1], "  <p>Some <b>bold</b>  and <i>it</i>.</p>");
    assert_eq!(
        t[2],
        r#"  <pre xml:space="preserve"> <a> x </a>  <b/> </pre>"#
    );
    assert_eq!(t[3], "  <!--  a <b>comment</b> & more -->");
    assert_eq!(t[4], "  <?pi some data?>");
    assert!(
        t.iter()
            .any(|row| row.contains("<![CDATA[a < b && c > d]]>")),
        "{t:?}"
    );
    assert_eq!(t.last().map(String::as_str), Some("</doc>"));
}

#[test]
fn a_comment_over_three_source_lines_is_three_rows_the_later_ones_as_written() {
    let text = "<doc>\n    <!-- one\n      two\n   three -->\n<a/>\n</doc>\n";
    let l = lay_xml(text, 80, true);
    assert_eq!(
        texts(&l),
        [
            "<doc>",
            "  <!-- one",
            "      two",
            "   three -->",
            "  <a/>",
            "</doc>"
        ]
    );
    // The later rows add no indent: their white space is the file's.
    assert!(unmapped(&l, 2).is_empty());
    assert!(unmapped(&l, 3).is_empty());
    let two = text.find("      two").unwrap();
    assert_eq!(l.map.to_source(Cell { line: 2, col: 0 }), Some(two));
    for i in 1..=3 {
        assert_eq!(l.lines[i].block, format!("b{}", i + 1));
    }
}

#[test]
fn a_tag_over_lines_is_its_lines_and_what_follows_is_formatted() {
    let text = "<r><a\n   x=\"1\"\n  y='2'/><b/></r>";
    let l = lay_xml(text, 80, true);
    assert_eq!(
        texts(&l),
        ["<r>", "  <a", "   x=\"1\"", "  y='2'/>", "  <b/>", "</r>"]
    );
    assert!(unmapped(&l, 2).is_empty());
    assert!(unmapped(&l, 3).is_empty());
    assert_eq!(unmapped(&l, 4), [0, 1]);
}

// ---------------------------------------------------------------------
// Sanitised as an unformatted line (hard rule).
// ---------------------------------------------------------------------

#[test]
fn a_control_character_in_text_a_value_or_a_comment_is_sanitised() {
    let text = "<r a=\"v\u{7f}\"><t>a\u{7f}b\u{9b}c\u{202e}d</t><!--x\u{9b}--></r>";
    let l = lay_xml(text, 80, true);
    assert_eq!(
        texts(&l),
        [
            "<r a=\"v^?\">".to_string(),
            "  <t>a^?b\u{fffd}c\u{fffd}d</t>".to_string(),
            "  <!--x\u{fffd}-->".to_string(),
            "</r>".to_string(),
        ]
    );
    for line in &l.lines {
        for run in &line.runs {
            assert!(
                !run.text
                    .chars()
                    .any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c)),
                "{:?}",
                run.text
            );
        }
    }
}

// ---------------------------------------------------------------------
// The highlighter's classes.
// ---------------------------------------------------------------------

/// The classes `pathlamp-highlight` gives XML on a short line (bat's XML
/// syntax through `SCOPE_CLASSES`): attribute names `token.attribute`,
/// their quoted values `token.string`, a comment `token.comment`; a
/// text no class (so `text`).
#[test]
fn a_row_s_runs_have_the_highlighter_s_classes() {
    let text = r#"<r><i name="v" b='w'>words</i><!-- note --></r>"#;
    let l = lay_xml(text, 80, true);
    assert_eq!(
        texts(&l),
        [
            "<r>",
            r#"  <i name="v" b='w'>words</i>"#,
            "  <!-- note -->",
            "</r>"
        ]
    );
    let line = &l.lines[1];
    let at = |needle: &str| texts(&l)[1].find(needle).unwrap();
    for col in at("name")..at("name") + 4 {
        assert_eq!(class_at(line, col).as_deref(), Some("token.attribute"));
    }
    for col in at("\"v\"")..at("\"v\"") + 3 {
        assert_eq!(class_at(line, col).as_deref(), Some("token.string"));
    }
    assert_eq!(
        class_at(line, at(" b=") + 1).as_deref(),
        Some("token.attribute")
    );
    for col in at("'w'")..at("'w'") + 3 {
        assert_eq!(class_at(line, col).as_deref(), Some("token.string"));
    }
    for col in at("words")..at("words") + 5 {
        assert_eq!(class_at(line, col).as_deref(), Some("text"));
    }
    assert_eq!(texts(&l)[2], "  <!-- note -->");
    for col in 2..15 {
        assert_eq!(
            class_at(&l.lines[2], col).as_deref(),
            Some("token.comment"),
            "col {col}"
        );
    }
}

// ---------------------------------------------------------------------
// Properties (criteria 2 and 3).
// ---------------------------------------------------------------------

/// What the source grapheme at `offset` is drawn as, and where it ends:
/// graphemes are read inside the offset's line.
fn drawn(text: &str, offset: usize) -> (usize, String) {
    let end = text[offset..]
        .find(['\n', '\r'])
        .map_or(text.len(), |k| offset + k);
    let g = graphemes(&text[offset..end]).next().unwrap();
    (offset + g.len(), sanitise(g).into_owned())
}

/// Checks the map of `l`, the layout of `doc` at `at_width`.
fn check_map(doc: &Xml, l: &Layout, at_width: usize) -> Result<(), TestCaseError> {
    let text = &doc.text;
    let mut shown_bytes: Vec<usize> = Vec::new();
    for (i, line) in l.lines.iter().enumerate() {
        for unit in l.map.units(i) {
            let (end, expected) = drawn(text, unit.offset);
            let cells = shown(line, unit.col..unit.col + unit.width);
            if expected == "\t" {
                // A tab is expanded to blanks, as in an unformatted line.
                prop_assert!(unit.width > 0 && cells.chars().all(|c| c == ' '));
            } else if unit.width > 0 {
                prop_assert_eq!(
                    &cells,
                    &expected,
                    "line {} col {} at width {}",
                    i,
                    unit.col,
                    at_width
                );
            }
            shown_bytes.extend(unit.offset..end);
        }
        // The cells that map to nothing are the indent: blanks of class
        // `prefix` in front of everything the line shows.
        let blank = unmapped(l, i);
        prop_assert_eq!(
            &blank,
            &(0..blank.len()).collect::<Vec<_>>(),
            "line {} {:?}",
            i,
            line_text(line)
        );
        for col in blank {
            prop_assert_eq!(shown(line, col..col + 1), " ");
            prop_assert_eq!(class_at(line, col), Some("prefix".to_string()));
        }
    }
    for pair in shown_bytes.windows(2) {
        prop_assert!(
            pair[0] < pair[1],
            "byte {} shown after byte {} in {:?}",
            pair[1],
            pair[0],
            text
        );
    }
    let mut is_shown = vec![false; text.len()];
    for &b in &shown_bytes {
        prop_assert!(
            !matches!(text.as_bytes()[b], b'\n' | b'\r'),
            "a line terminator is shown"
        );
        is_shown[b] = true;
    }
    for (i, &s) in is_shown.iter().enumerate() {
        if doc.required(i) {
            prop_assert!(s, "byte {} of {:?} is not shown", i, text);
        }
    }

    // Every cell with a source maps back to the first cell of its unit.
    for (i, line) in l.lines.iter().enumerate() {
        for col in 0..width(line) {
            let c = Cell { line: i, col };
            if let Some(o) = l.map.to_source(c) {
                let back = l.map.to_cell(o);
                prop_assert!(
                    back.is_some_and(|b| b.line == i && b.col <= col),
                    "{c:?} -> {o} -> {back:?}"
                );
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn every_row_maps_to_the_part_of_the_file_it_shows(
        x in xml(true),
        width in prop_oneof![1usize..40, Just(80usize), Just(10_000usize)],
        wrap in any::<bool>(),
        tokens in any::<bool>(),
    ) {
        let p = plan_of(&x.text, Kind::Xml);
        let l = layout(&doc(&x.text, tokens), width, &formatted(&p, wrap), Glyphs::Unicode);
        check_map(&x, &l, width)?;
    }

    #[test]
    fn formatting_changes_no_content(
        x in xml(false),
        wrap in any::<bool>(),
        tokens in any::<bool>(),
    ) {
        let text = &x.text;
        let p = plan_of(text, Kind::Xml);
        let l = layout(&doc(text, tokens), 1_000_000, &formatted(&p, wrap), Glyphs::Unicode);
        let shown = texts(&l).join("\n");
        prop_assert!(
            pathlamp_data::plan(&shown, Kind::Xml).is_ok(),
            "the rows read back are not valid: {:?} from {:?}",
            shown,
            text
        );
        prop_assert_eq!(significant_tokens(&shown), significant_tokens(text), "from {:?}", text);
        let before = element_insides(text);
        let after = element_insides(&shown);
        prop_assert_eq!(after.len(), before.len());
        for ((inside, has_text), (shown_inside, _)) in before.iter().zip(&after) {
            if *has_text {
                prop_assert_eq!(shown_inside, inside, "in {:?}", shown);
            }
        }
    }
}
