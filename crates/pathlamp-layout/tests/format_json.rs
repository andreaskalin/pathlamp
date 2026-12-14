//! A `line` block of JSON laid out as the rows of its plan (code 6,
//! format-json-layout): one value to a row, two spaces of indent per
//! depth (class `prefix`, no source), `{}` and `[]` on their row, one
//! unmapped space of class `text` after a key's colon. A row wider than
//! the width is broken hard and its continuation rows hang at its
//! indent. Text inside a row is sanitised as an unformatted line's is,
//! and a row's runs carry the `token.*` class the highlighter gives the
//! same text on a short line. JSON Lines: each line's rows, one blank
//! row between records, a line that is not one value as written behind
//! `!` (class `format.broken`).
//!
//! The property tests are in `format_json_props.rs` (the map, the
//! values) and `format_heights.rs` (the height pass, the window).

mod format_common;

use format_common::*;
use pathlamp_data::Kind;
use pathlamp_layout::{Cell, Glyphs, LayoutOptions, layout};

// ---------------------------------------------------------------------
// One value per row, indented two spaces per depth (criterion 1).
// ---------------------------------------------------------------------

const SMALL: &str = r#"{"name":"pathlamp","tags":["a","b"],"empty":{},"none":[],"n":1,"ok":true,"z":null,"nested":{"x":[1,{"y":2}]}}"#;

#[test]
fn a_one_line_document_is_one_value_per_row_indented_two_spaces_per_depth() {
    let l = lay_json(SMALL, 80, true);
    let expected = [
        "{",
        r#"  "name": "pathlamp","#,
        r#"  "tags": ["#,
        r#"    "a","#,
        r#"    "b""#,
        "  ],",
        r#"  "empty": {},"#,
        r#"  "none": [],"#,
        r#"  "n": 1,"#,
        r#"  "ok": true,"#,
        r#"  "z": null,"#,
        r#"  "nested": {"#,
        r#"    "x": ["#,
        "      1,",
        "      {",
        r#"        "y": 2"#,
        "      }",
        "    ]",
        "  }",
        "}",
    ];
    assert_eq!(texts(&l), expected);
}

#[test]
fn every_row_is_a_line_of_the_source_line_s_block() {
    let l = lay_json(SMALL, 80, true);
    assert_eq!(l.lines.len(), 20, "{:?}", texts(&l));
    for line in &l.lines {
        assert_eq!(line.block, "b1");
        assert_eq!(line.source.start.line, 1);
        assert_eq!(line.source.end.line, 1);
    }
}

#[test]
fn a_row_s_source_runs_from_its_first_piece_to_its_last() {
    let l = lay_json(SMALL, 80, true);
    let ranges: Vec<(usize, usize)> = l
        .lines
        .iter()
        .map(|line| (line.source.start.offset, line.source.end.offset))
        .collect();
    let n = SMALL.len();
    // `{`, then `"name":"pathlamp",` (bytes 1..19), then `"tags":[`.
    assert_eq!(ranges[0], (0, 1));
    assert_eq!(ranges[1], (1, 19));
    assert_eq!(ranges[2], (19, 27));
    assert_eq!(*ranges.last().unwrap(), (n - 1, n));
}

#[test]
fn the_indent_and_the_space_after_a_colon_map_to_nothing() {
    let l = lay_json(SMALL, 80, true);
    // `  "name": "pathlamp",`: the indent is cells 0 and 1, the space
    // after the colon cell 9.
    assert_eq!(unmapped(&l, 1), [0, 1, 9]);
    assert_eq!(class_at(&l.lines[1], 0).as_deref(), Some("prefix"));
    assert_eq!(class_at(&l.lines[1], 9).as_deref(), Some("text"));
    // `        "y": 2`: eight cells of indent, the space at 12.
    let y = texts(&l).iter().position(|t| t.contains("\"y\"")).unwrap();
    assert_eq!(unmapped(&l, y), [0, 1, 2, 3, 4, 5, 6, 7, 12]);
}

#[test]
fn an_indented_file_is_re_indented_to_two_spaces() {
    let text = "{\n    \"a\": [\n        1\n    ]\n}\n";
    let l = lay_json(text, 80, true);
    assert_eq!(texts(&l), ["{", "  \"a\": [", "    1", "  ]", "}"]);
    let blocks: Vec<&str> = l.lines.iter().map(|line| line.block.as_str()).collect();
    assert_eq!(blocks, ["b1", "b2", "b3", "b4", "b5"]);
}

#[test]
fn an_empty_source_line_is_laid_out_as_an_empty_line_is_today() {
    let text = "[\n\n    1\n]\n";
    let l = lay_json(text, 80, true);
    assert_eq!(texts(&l), ["[", "", "  1", "]"]);
    let plain = layout(
        &text_doc(text),
        80,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    assert_eq!(l.lines[1], plain.lines[1]);
    assert!(unmapped(&l, 1).is_empty());
}

#[test]
fn nesting_deeper_than_64_levels_indents_no_further() {
    let text = format!("{}1{}", "[".repeat(70), "]".repeat(70));
    let l = lay_json(&text, 1000, false);
    let t = texts(&l);
    assert_eq!(t.len(), 141, "70 opening rows, the value, 70 closing rows");
    assert_eq!(t[63], format!("{}[", " ".repeat(126)));
    assert_eq!(t[64], format!("{}[", " ".repeat(128)));
    assert_eq!(t[69], format!("{}[", " ".repeat(128)));
    assert_eq!(t[70], format!("{}1", " ".repeat(128)));
    assert_eq!(t[140], "]");
}

#[test]
fn a_source_document_s_line_is_formatted_as_a_text_document_s_is() {
    let p = plan_of(SMALL, Kind::Json);
    let options = formatted(&p, true);
    let source = layout(&token_doc(SMALL), 80, &options, Glyphs::Unicode);
    let plain = layout(&text_doc(SMALL), 80, &options, Glyphs::Unicode);
    assert_eq!(texts(&source), texts(&plain));
    assert_eq!(texts(&source).len(), 20);
}

// ---------------------------------------------------------------------
// A row wider than the width (criterion 4).
// ---------------------------------------------------------------------

#[test]
fn a_wide_row_is_broken_at_the_width_and_hangs_at_its_indent() {
    let text = r#"{"key":"a long string value that is wider"}"#;
    let l = lay_json(text, 12, true);
    assert_eq!(
        texts(&l),
        [
            "{",
            r#"  "key": "a "#,
            "  long strin",
            "  g value th",
            "  at is wide",
            r#"  r""#,
            "}",
        ]
    );
    for (i, line) in l.lines.iter().enumerate() {
        assert!(width(line) <= 12, "{:?}", line_text(line));
        assert_eq!(line.block, "b1");
        if (2..=5).contains(&i) {
            assert_eq!(unmapped(&l, i), [0, 1], "line {i}");
            assert_eq!(class_at(line, 0).as_deref(), Some("prefix"));
        }
    }
}

#[test]
fn a_deeper_row_hangs_at_its_own_indent() {
    let text = r#"{"a":{"b":"0123456789abcdef"}}"#;
    let l = lay_json(text, 10, true);
    assert_eq!(
        texts(&l),
        [
            "{",
            r#"  "a": {"#,
            r#"    "b": ""#,
            "    012345",
            "    6789ab",
            r#"    cdef""#,
            "  }",
            "}",
        ]
    );
    for i in 3..=5 {
        assert_eq!(unmapped(&l, i), [0, 1, 2, 3], "line {i}");
        // The continuation row starts with the piece it shows.
        let first = l.map.to_source(Cell { line: i, col: 4 }).unwrap();
        assert_eq!(l.lines[i].source.start.offset, first);
    }
}

#[test]
fn with_wrap_lines_off_a_wide_row_is_one_line() {
    let text = r#"{"a":{"b":"0123456789abcdef"}}"#;
    let l = lay_json(text, 10, false);
    assert_eq!(
        texts(&l),
        [
            "{",
            r#"  "a": {"#,
            r#"    "b": "0123456789abcdef""#,
            "  }",
            "}",
        ]
    );
}

// ---------------------------------------------------------------------
// Sanitised and expanded as an unformatted line (criterion 6).
// ---------------------------------------------------------------------

#[test]
fn a_control_character_in_a_string_is_sanitised_as_in_an_unformatted_line() {
    // DEL, a C1 control (CSI) and a bidi override are valid inside a
    // JSON string; the sanitiser shows them as `^?` and U+FFFD.
    let text = "{\"k\u{7f}\":\"a\u{7f}b\u{9b}c\u{202e}d\"}";
    let l = lay_json(text, 80, true);
    let plain = layout(
        &text_doc(text),
        80,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    let value = "\"a^?b\u{fffd}c\u{fffd}d\"";
    assert!(texts(&plain)[0].contains(value), "{:?}", texts(&plain));
    assert_eq!(
        texts(&l),
        [
            "{".to_string(),
            format!("  \"k^?\": {value}"),
            "}".to_string()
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

#[test]
fn the_map_accounts_for_a_sanitised_character() {
    let text = "{\"k\":\"a\u{7f}b\u{9b}c\"}";
    let l = lay_json(text, 80, true);
    // `  "k": "a^?b�c"`: `a` at cell 8, `^?` at 9 and 10.
    let del = text.find('\u{7f}').unwrap();
    let csi = text.find('\u{9b}').unwrap();
    assert_eq!(l.map.to_cell(del), Some(Cell { line: 1, col: 9 }));
    assert_eq!(l.map.to_source(Cell { line: 1, col: 9 }), Some(del));
    assert_eq!(l.map.to_source(Cell { line: 1, col: 10 }), Some(del));
    assert_eq!(l.map.to_source(Cell { line: 1, col: 11 }), Some(del + 1));
    assert_eq!(l.map.to_cell(csi), Some(Cell { line: 1, col: 12 }));
    assert_eq!(l.map.to_source(Cell { line: 1, col: 12 }), Some(csi));
    assert_eq!(l.map.to_source(Cell { line: 1, col: 13 }), Some(csi + 2));
}

/// JSON allows no raw tab or control character inside a string, so
/// they reach a formatted view only on a JSON Lines line that is not
/// one value, which is shown as written.
#[test]
fn a_tab_and_an_escape_on_a_broken_line_are_expanded_and_sanitised() {
    let text = "{\"a\":1}\nnot\tjson \u{1b}[31m\n{\"b\":2}\n";
    let p = plan_of(text, Kind::JsonLines);
    // Tab stops every 2 columns: the tab after `not` is one space
    // whether it is counted from the start of the row or after `! `.
    let options = LayoutOptions {
        tab_width: 2,
        ..formatted(&p, true)
    };
    let l = layout(&text_doc(text), 80, &options, Glyphs::Unicode);
    assert_eq!(
        texts(&l).get(4).map(String::as_str),
        Some("! not json ^[[31m")
    );
    let tab = text.find('\t').unwrap();
    let esc = text.find('\u{1b}').unwrap();
    assert_eq!(l.map.to_cell(tab), Some(Cell { line: 4, col: 5 }));
    assert_eq!(l.map.to_source(Cell { line: 4, col: 5 }), Some(tab));
    assert_eq!(l.map.to_cell(esc), Some(Cell { line: 4, col: 11 }));
    assert_eq!(l.map.to_source(Cell { line: 4, col: 11 }), Some(esc));
    assert_eq!(l.map.to_source(Cell { line: 4, col: 12 }), Some(esc));
    assert_eq!(l.map.to_source(Cell { line: 4, col: 13 }), Some(esc + 1));
}

// ---------------------------------------------------------------------
// Token classes (criterion 7).
// ---------------------------------------------------------------------

fn r(text: &str, class: &str) -> (String, String) {
    (text.to_string(), class.to_string())
}

/// The classes `pathlamp-highlight` gives JSON on a short line (bat's
/// JSON syntax through `SCOPE_CLASSES`): keys and strings, escapes
/// included, `token.string`; numbers `token.number`; `true`, `false`
/// and `null` `token.constant`; punctuation no class (so `text`).
#[test]
fn a_row_s_runs_have_the_highlighter_s_classes() {
    let text = r#"{"k":"v\n","n":-1.5e3,"t":true,"f":false,"z":null,"a":[]}"#;
    let l = lay_json(text, 80, true);
    let all: Vec<Vec<(String, String)>> = l.lines.iter().map(runs).collect();
    assert_eq!(
        all,
        [
            vec![r("{", "text")],
            vec![
                r("  ", "prefix"),
                r("\"k\"", "token.string"),
                r(": ", "text"),
                r("\"v\\n\"", "token.string"),
                r(",", "text"),
            ],
            vec![
                r("  ", "prefix"),
                r("\"n\"", "token.string"),
                r(": ", "text"),
                r("-1.5e3", "token.number"),
                r(",", "text"),
            ],
            vec![
                r("  ", "prefix"),
                r("\"t\"", "token.string"),
                r(": ", "text"),
                r("true", "token.constant"),
                r(",", "text"),
            ],
            vec![
                r("  ", "prefix"),
                r("\"f\"", "token.string"),
                r(": ", "text"),
                r("false", "token.constant"),
                r(",", "text"),
            ],
            vec![
                r("  ", "prefix"),
                r("\"z\"", "token.string"),
                r(": ", "text"),
                r("null", "token.constant"),
                r(",", "text"),
            ],
            vec![
                r("  ", "prefix"),
                r("\"a\"", "token.string"),
                r(": []", "text"),
            ],
            vec![r("}", "text")],
        ]
    );
}

#[test]
fn an_array_s_values_have_their_classes() {
    let l = lay_json(r#"["s",2,null]"#, 80, true);
    let all: Vec<Vec<(String, String)>> = l.lines.iter().map(runs).collect();
    assert_eq!(
        all,
        [
            vec![r("[", "text")],
            vec![
                r("  ", "prefix"),
                r("\"s\"", "token.string"),
                r(",", "text")
            ],
            vec![r("  ", "prefix"), r("2", "token.number"), r(",", "text")],
            vec![r("  ", "prefix"), r("null", "token.constant")],
            vec![r("]", "text")],
        ]
    );
}

// ---------------------------------------------------------------------
// JSON Lines (criterion 8).
// ---------------------------------------------------------------------

#[test]
fn json_lines_are_each_line_s_rows_with_a_blank_row_between_records() {
    let text = "{\"a\":1}\nnot json\n[true]\n";
    let p = plan_of(text, Kind::JsonLines);
    let l = layout(&text_doc(text), 80, &formatted(&p, true), Glyphs::Unicode);
    assert_eq!(
        texts(&l),
        [
            "{",
            "  \"a\": 1",
            "}",
            "",
            "! not json",
            "",
            "[",
            "  true",
            "]",
        ]
    );
    let blocks: Vec<&str> = l.lines.iter().map(|line| line.block.as_str()).collect();
    assert_eq!(&blocks[0..3], ["b1", "b1", "b1"]);
    assert_eq!(blocks[4], "b2");
    assert_eq!(&blocks[6..9], ["b3", "b3", "b3"]);
    for blank in [3, 5] {
        assert!(l.lines[blank].runs.iter().all(|run| run.text.is_empty()));
        assert_eq!(
            l.map.to_source(Cell {
                line: blank,
                col: 0
            }),
            None
        );
        assert_eq!(l.map.units(blank).count(), 0);
    }
}

#[test]
fn a_broken_line_is_shown_as_written_behind_an_unmapped_marker() {
    let text = "{\"a\":1}\nnot json\n[true]\n";
    let p = plan_of(text, Kind::JsonLines);
    let l = layout(&text_doc(text), 80, &formatted(&p, true), Glyphs::Unicode);
    assert_eq!(l.lines.len(), 9, "{:?}", texts(&l));
    let line = &l.lines[4];
    assert_eq!(class_at(line, 0).as_deref(), Some("format.broken"));
    assert_eq!(unmapped(&l, 4), [0, 1]);
    let start = text.find("not").unwrap();
    assert_eq!(l.map.to_cell(start), Some(Cell { line: 4, col: 2 }));
    assert_eq!(line.source.start.offset, start);
    assert_eq!(line.source.end.offset, start + "not json".len());
}

#[test]
fn the_last_record_has_no_blank_row_after_it() {
    let text = "1\n2\n";
    let p = plan_of(text, Kind::JsonLines);
    let l = layout(&text_doc(text), 80, &formatted(&p, true), Glyphs::Unicode);
    assert_eq!(texts(&l), ["1", "", "2"]);
}
