//! XML as rows (code 6, format-xml-layout): one element per row,
//! indented by depth; mixed content, `xml:space="preserve"`, comments,
//! CDATA, processing instructions and the DOCTYPE as written; a token
//! or kept element over several source lines gives one row per line,
//! the first at its depth, the others as written; invalid XML stops with
//! an offset; deep nesting needs no deep stack.
//!
//! Rows are written `depth|text` (`common::shown`); the property tests
//! are in `xml_props.rs`.

mod common;

use common::{all_rows, lines, row_text, shown};
use pathlamp_data::{Kind, Plan, plan};

fn xml(text: &str) -> Plan {
    plan(text, Kind::Xml).unwrap_or_else(|e| panic!("{text:?} stopped at {}", e.offset))
}

/// The texts of every row, without depths.
fn row_texts(text: &str) -> Vec<String> {
    let p = xml(text);
    all_rows(&p, text)
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .map(|row| row_text(text, row))
        .collect()
}

/// The rows of source line `line` (from 1) as text.
fn line_rows(text: &str, line: usize) -> Vec<String> {
    let p = xml(text);
    let range = lines(text)[line - 1].clone();
    p.rows(text, line, range)
        .iter()
        .map(|row| row_text(text, row))
        .collect()
}

fn stopped(text: &str) -> pathlamp_data::Stopped {
    let e = plan(text, Kind::Xml).expect_err(text);
    assert!(e.offset <= text.len(), "{text:?}: offset {}", e.offset);
    assert!(text.is_char_boundary(e.offset), "{text:?}: {}", e.offset);
    assert!(!e.message.is_empty(), "{text:?}");
    e
}

// ---------------------------------------------------------------------
// One element per row (criterion 1).
// ---------------------------------------------------------------------

pub const CATALOG: &str = concat!(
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

#[test]
fn one_line_xml_is_one_element_per_row_by_depth() {
    assert_eq!(
        shown(&xml(CATALOG), CATALOG),
        vec![
            r#"0|<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"0|<catalog lang="en">"#,
            r#"1|<book id="b1" year="2024">"#,
            r#"2|<title>Rust &amp; XML</title>"#,
            r#"2|<tags>"#,
            r#"3|<tag>one</tag>"#,
            r#"3|<tag>two</tag>"#,
            r#"2|</tags>"#,
            r#"2|<cover href="c.png"/>"#,
            r#"1|</book>"#,
            r#"1|<book id="b2">"#,
            r#"2|<title> spaced </title>"#,
            r#"1|</book>"#,
            r#"0|</catalog>"#,
        ]
    );
    assert_eq!(xml(CATALOG).kind(), Kind::Xml);
}

#[test]
fn an_indented_file_keeps_its_lines_and_each_starts_at_its_depth() {
    let text = "<a>\n        <b>x</b>\n    <c>\n <d/>\n    </c>\n</a>\n";
    let p = xml(text);
    let rows: Vec<(usize, String)> = all_rows(&p, text)
        .iter()
        .map(|(_, rows)| {
            assert_eq!(rows.len(), 1, "{rows:?}");
            (rows[0].depth, row_text(text, &rows[0]))
        })
        .collect();
    let expected = [
        (0, "<a>"),
        (1, "<b>x</b>"),
        (1, "<c>"),
        (2, "<d/>"),
        (1, "</c>"),
        (0, "</a>"),
    ];
    let expected: Vec<(usize, String)> =
        expected.iter().map(|(d, t)| (*d, t.to_string())).collect();
    assert_eq!(rows, expected);
}

#[test]
fn the_text_of_an_element_is_shown_with_its_white_space() {
    let text = "<a><b>  two  words </b><c>\tx</c></a>";
    assert_eq!(
        shown(&xml(text), text),
        vec!["0|<a>", "1|<b>  two  words </b>", "1|<c>\tx</c>", "0|</a>"]
    );
}

#[test]
fn a_greater_than_inside_a_quoted_attribute_value_does_not_end_the_tag() {
    let text = r#"<a x="1>2" y='>'><b z="/>"/></a>"#;
    assert_eq!(
        shown(&xml(text), text),
        vec![r#"0|<a x="1>2" y='>'>"#, r#"1|<b z="/>"/>"#, "0|</a>"]
    );
}

#[test]
fn an_empty_source_line_is_one_row_without_pieces() {
    let text = "<a>\n\n<b/>\n</a>";
    let p = xml(text);
    let rows = p.rows(text, 2, 4..4);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].pieces.is_empty());
    assert_eq!(p.row_count(text, 2, 4..4), 1);
    assert_eq!(row_texts(text), vec!["<a>", "", "<b/>", "</a>"]);
}

#[test]
fn the_longest_line_that_splits_is_reported() {
    assert_eq!(xml("<a><b/></a>\n").longest_split_line(), 11);
    assert_eq!(xml("<a>\n  <b/>\n</a>").longest_split_line(), 0);
    assert_eq!(xml("<a>\n  <b><c/></b>\n</a>").longest_split_line(), 13);
}

// ---------------------------------------------------------------------
// Shown as written (criterion 4).
// ---------------------------------------------------------------------

#[test]
fn mixed_content_is_one_row_as_written() {
    let text = "<doc><p>Some <b>bold</b>  and <i>it</i>.</p><q/></doc>";
    assert_eq!(
        shown(&xml(text), text),
        vec![
            "0|<doc>",
            "1|<p>Some <b>bold</b>  and <i>it</i>.</p>",
            "1|<q/>",
            "0|</doc>",
        ]
    );
}

#[test]
fn a_preserved_subtree_is_one_row_as_written() {
    let text = r#"<doc><pre xml:space="preserve"> <a> x </a>  <b/> </pre><q/></doc>"#;
    assert_eq!(
        shown(&xml(text), text),
        vec![
            "0|<doc>",
            r#"1|<pre xml:space="preserve"> <a> x </a>  <b/> </pre>"#,
            "1|<q/>",
            "0|</doc>",
        ]
    );
}

#[test]
fn a_comment_is_a_row_of_its_own_as_written() {
    let text = "<doc><!--  a <b>comment</b> & more --><a/></doc>";
    assert_eq!(
        shown(&xml(text), text),
        vec![
            "0|<doc>",
            "1|<!--  a <b>comment</b> & more -->",
            "1|<a/>",
            "0|</doc>",
        ]
    );
}

#[test]
fn a_cdata_section_is_shown_as_written() {
    let text = "<doc><code><![CDATA[a < b && c > d]]></code></doc>";
    let rows = row_texts(text);
    assert!(
        rows.iter()
            .any(|r| r.contains("<![CDATA[a < b && c > d]]>")),
        "{rows:?}"
    );
    assert_eq!(rows.first().map(String::as_str), Some("<doc>"), "{rows:?}");
    assert_eq!(rows.last().map(String::as_str), Some("</doc>"), "{rows:?}");
}

#[test]
fn processing_instructions_and_the_doctype_are_rows_as_written() {
    let text = concat!(
        r#"<?xml version="1.0"?>"#,
        r#"<?xml-stylesheet href="a.xsl"  type="text/xsl"?>"#,
        r#"<!DOCTYPE doc [<!ENTITY e "a>b"><!ELEMENT doc ANY>]>"#,
        r#"<doc><?pi some data?><a/></doc>"#,
    );
    assert_eq!(
        shown(&xml(text), text),
        vec![
            r#"0|<?xml version="1.0"?>"#,
            r#"0|<?xml-stylesheet href="a.xsl"  type="text/xsl"?>"#,
            r#"0|<!DOCTYPE doc [<!ENTITY e "a>b"><!ELEMENT doc ANY>]>"#,
            "0|<doc>",
            "1|<?pi some data?>",
            "1|<a/>",
            "0|</doc>",
        ]
    );
}

#[test]
fn a_comment_over_three_source_lines_is_three_rows_the_later_ones_as_written() {
    let text = "<doc>\n    <!-- one\n      two\n   three -->\n<a/>\n</doc>\n";
    let p = xml(text);
    let all = all_rows(&p, text);
    assert_eq!(all.len(), 6);
    for (line, rows) in &all {
        assert_eq!(rows.len(), 1, "line {line}: {rows:?}");
    }
    assert_eq!(all[1].1[0].depth, 1);
    assert_eq!(row_text(text, &all[1].1[0]), "<!-- one");
    // The following rows are the source lines as written, leading white
    // space included.
    assert_eq!(row_text(text, &all[2].1[0]), "      two");
    assert_eq!(row_text(text, &all[3].1[0]), "   three -->");
    assert_eq!(all[4].1[0].depth, 1);
    assert_eq!(row_text(text, &all[4].1[0]), "<a/>");
}

#[test]
fn a_comment_over_lines_in_a_one_line_element_starts_at_its_depth() {
    let text = "<doc><a/><!-- one\n  two --><b/></doc>";
    assert_eq!(line_rows(text, 1), vec!["<doc>", "<a/>", "<!-- one"]);
    assert_eq!(line_rows(text, 2), vec!["  two -->", "<b/>", "</doc>"]);
    let p = xml(text);
    let first: Vec<usize> = p
        .rows(text, 1, lines(text)[0].clone())
        .iter()
        .map(|r| r.depth)
        .collect();
    assert_eq!(first, vec![0, 1, 1]);
    let second = p.rows(text, 2, lines(text)[1].clone());
    assert_eq!(second[1].depth, 1);
    assert_eq!(second[2].depth, 0);
}

#[test]
fn a_tag_over_lines_keeps_its_attributes_one_row_per_line() {
    let text = "<r><a\n   x=\"1\"\n  y='2'/><b/></r>";
    assert_eq!(line_rows(text, 1), vec!["<r>", "<a"]);
    assert_eq!(line_rows(text, 2), vec!["   x=\"1\""]);
    assert_eq!(line_rows(text, 3), vec!["  y='2'/>", "<b/>", "</r>"]);
}

#[test]
fn a_kept_element_over_lines_is_its_lines_as_written_and_what_follows_is_formatted() {
    let text = "<r><p>a\n     <b>x</b> c</p><q/></r>";
    assert_eq!(line_rows(text, 1), vec!["<r>", "<p>a"]);
    assert_eq!(
        line_rows(text, 2),
        vec!["     <b>x</b> c</p>", "<q/>", "</r>"]
    );
    let p = xml(text);
    let second = p.rows(text, 2, lines(text)[1].clone());
    assert_eq!(second[1].depth, 1);
    assert_eq!(second[2].depth, 0);
}

#[test]
fn a_text_over_lines_is_its_lines_as_written() {
    let text = "<r><t>first\n  second\nthird</t></r>";
    assert_eq!(line_rows(text, 1), vec!["<r>", "<t>first"]);
    assert_eq!(line_rows(text, 2), vec!["  second"]);
    assert_eq!(line_rows(text, 3), vec!["third</t>", "</r>"]);
}

#[test]
fn the_rows_of_a_line_inside_a_token_follow_from_the_lines_before_it() {
    // Line 2 alone looks like a start tag; it is the inside of a comment.
    let text = "<r><!--\n<a>\n--><b/></r>";
    assert_eq!(line_rows(text, 2), vec!["<a>"]);
    assert_eq!(line_rows(text, 3), vec!["-->", "<b/>", "</r>"]);
    // And of a CDATA section, and of a quoted attribute value.
    let text = "<r><![CDATA[\n<a>\n]]></r>";
    assert_eq!(line_rows(text, 2), vec!["<a>"]);
    let text = "<r x=\"\n<a>\n\"><b/></r>";
    assert_eq!(line_rows(text, 2), vec!["<a>"]);
    assert_eq!(line_rows(text, 3), vec!["\">", "<b/>", "</r>"]);
}

#[test]
fn row_count_is_the_number_of_rows_of_every_line() {
    let texts = [
        CATALOG,
        "<doc>\n    <!-- one\n      two\n   three -->\n<a/>\n</doc>\n",
        "<r><p>a\n     <b>x</b> c</p><q/></r>",
        "<r><a\n   x=\"1\"\n  y='2'/><b/></r>",
    ];
    for text in texts {
        let p = xml(text);
        for (i, range) in lines(text).into_iter().enumerate() {
            assert_eq!(
                p.row_count(text, i + 1, range.clone()),
                p.rows(text, i + 1, range).len(),
                "{text:?} line {}",
                i + 1
            );
        }
    }
}

// ---------------------------------------------------------------------
// Invalid XML (criterion 5).
// ---------------------------------------------------------------------

#[test]
fn invalid_xml_stops_with_an_offset_inside_the_text() {
    let cases = [
        // An unclosed tag.
        "<a><b></b>",
        "<a>\n  <b>\n</a>",
        // Mismatched names.
        "<a></b>",
        "<a><b></a></b>",
        // Two roots.
        "<a/><b/>",
        "<a></a>\n<a></a>",
        // Text cut in the middle of a tag.
        "<a><b x=\"1",
        "<a><b x=\"1\"",
        "<a></a",
        // And more that is not well formed.
        "",
        "   \n",
        "text",
        "<a>text</a>tail",
        "<a x=1/>",
        "<!-- open",
        "<a><![CDATA[x</a>",
        "</a>",
    ];
    for text in cases {
        stopped(text);
    }
}

#[test]
fn a_stop_message_does_not_quote_the_text() {
    let e = stopped("<zq>\u{1b}[31m</qz>");
    assert!(!e.message.contains('\u{1b}'), "{}", e.message);
    assert!(!e.message.contains("zq"), "{}", e.message);
    assert!(!e.message.contains("qz"), "{}", e.message);
}

// ---------------------------------------------------------------------
// Deep nesting (criterion 6).
// ---------------------------------------------------------------------

#[test]
fn a_hundred_thousand_nested_elements_get_a_plan_without_overflowing_the_stack() {
    const N: usize = 100_000;
    let text = format!("{}<a/>{}", "<a>".repeat(N - 1), "</a>".repeat(N - 1));
    // A thread with a small stack: any recursion per level would overflow.
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let p = plan(&text, Kind::Xml).unwrap();
            let range = lines(&text)[0].clone();
            let count = p.row_count(&text, 1, range.clone());
            let rows = p.rows(&text, 1, range);
            assert_eq!(count, 2 * N - 1);
            assert_eq!(rows.len(), count);
            assert_eq!(rows[0].depth, 0);
            assert_eq!(rows[N - 1].depth, N - 1);
            assert_eq!(row_text(&text, &rows[N - 1]), "<a/>");
            assert_eq!(rows[2 * N - 2].depth, 0);
        })
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn a_million_unclosed_elements_stop_without_overflowing_the_stack() {
    let text = "<a>".repeat(1_000_000);
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let e = plan(&text, Kind::Xml).expect_err("unclosed");
            assert!(e.offset <= text.len());
        })
        .unwrap();
    handle.join().unwrap();
}

// ---------------------------------------------------------------------
// Where the check stops (data-check-mutants).
// ---------------------------------------------------------------------

#[test]
fn a_stop_is_at_the_byte_where_the_name_or_the_white_space_should_be() {
    // A processing instruction with no name: after the `<?`.
    assert_eq!(stopped("<a><?1?></a>").offset, 5);
    // A tag with no name: after the `<`.
    assert_eq!(stopped("<a><1/></a>").offset, 4);
    // A `/` in a tag that is not followed by `>`: after the `/`.
    assert_eq!(stopped("<a/x>").offset, 3);
    assert_eq!(stopped("<a/").offset, 3);
    // Two attributes with no white space between them: at the second.
    assert_eq!(stopped("<a x=\"1\"y=\"2\"/>").offset, 8);
    assert_eq!(stopped("<a x='1'y='2'></a>").offset, 8);
}

#[test]
fn a_doctype_is_only_allowed_once_and_before_the_root() {
    assert_eq!(stopped("<a/><!DOCTYPE a>").offset, 4);
    assert_eq!(stopped("<!DOCTYPE a><!DOCTYPE a><a/>").offset, 12);
    xml("<!DOCTYPE a><a/>");
}

#[test]
fn an_attribute_that_is_not_xml_space_preserve_does_not_keep_the_element() {
    let text = "<r><a xml:space=\"default\"><b/></a><c x=\"preserve\"><d/></c></r>";
    assert_eq!(
        shown(&xml(text), text),
        [
            "0|<r>",
            "1|<a xml:space=\"default\">",
            "2|<b/>",
            "1|</a>",
            "1|<c x=\"preserve\">",
            "2|<d/>",
            "1|</c>",
            "0|</r>",
        ]
    );
    let text = "<r><a xml:space=\"preserve\"><b/></a></r>";
    assert_eq!(
        shown(&xml(text), text),
        ["0|<r>", "1|<a xml:space=\"preserve\"><b/></a>", "0|</r>"]
    );
}

#[test]
fn a_doctype_subset_with_comments_and_quoted_angle_brackets_ends_at_its_own_end() {
    let text = "<!DOCTYPE a [<!-- one --><!-- two -->]><a/>";
    assert_eq!(
        shown(&xml(text), text),
        ["0|<!DOCTYPE a [<!-- one --><!-- two -->]>", "0|<a/>"]
    );
    let text = "<!DOCTYPE a [<!ENTITY e \"x>y\"><!ENTITY f 'p>q'>]><a/>";
    assert_eq!(
        shown(&xml(text), text),
        [
            "0|<!DOCTYPE a [<!ENTITY e \"x>y\"><!ENTITY f 'p>q'>]>",
            "0|<a/>"
        ]
    );
}

// ---------------------------------------------------------------------
// Which line splits into rows depends on how the line starts.
// ---------------------------------------------------------------------

#[test]
fn a_line_inside_a_kept_element_does_not_count_as_split_by_its_end_tag() {
    // Line 1 is two rows; line 2 is one row of what the element holds,
    // longer than line 1.
    let text = "<a><p>x\ntwo two two</p>\n</a>";
    let p = xml(text);
    assert_eq!(p.longest_split_line(), "<a><p>x".len());
    assert_eq!(p.row_count(text, 2, 8..23), 1);
}

#[test]
fn text_in_a_range_that_does_not_start_in_a_kept_element_is_a_row() {
    let text = "<a>hello</a>";
    let p = xml(text);
    let rows = p.rows(text, 1, 3..8);
    assert_eq!(rows.len(), 1);
    let pieces: Vec<&str> = rows[0]
        .pieces
        .iter()
        .map(|piece| &text[piece.range.clone()])
        .collect();
    assert_eq!(pieces, ["hello"]);
}

// ---------------------------------------------------------------------
// A range that cuts a tag.
// ---------------------------------------------------------------------

fn piece_texts(text: &str, range: std::ops::Range<usize>) -> Vec<String> {
    let rows = xml(text).rows(text, 1, range);
    rows.iter()
        .flat_map(|row| row.pieces.iter())
        .map(|piece| text[piece.range.clone()].to_string())
        .collect()
}

#[test]
fn a_range_that_ends_between_the_slash_and_the_angle_bracket_does_not_show_the_bracket() {
    assert_eq!(piece_texts("<a/>", 0..4), ["<", "a", "/>"]);
    assert_eq!(piece_texts("<a/>", 0..3), ["<", "a", "/"]);
    assert_eq!(
        piece_texts("<a b=\"1\"/>", 0..9),
        ["<", "a", " ", "b", "=", "\"1\"", "/"]
    );
}

#[test]
fn no_row_has_an_empty_piece_whatever_the_range_ends_at() {
    let text = "<a x=\"1\"><b/>t</a>";
    let p = xml(text);
    for end in 0..=text.len() {
        for row in p.rows(text, 1, 0..end) {
            for piece in row.pieces {
                assert!(!piece.range.is_empty(), "end {end}: {piece:?}");
                assert!(piece.range.end <= end, "end {end}: {piece:?}");
            }
        }
    }
}
