mod common;

use common::{all_rows, lines, shown};
use pathlamp_data::{Class, Kind, plan};

fn json(text: &str) -> pathlamp_data::Plan {
    plan(text, Kind::Json).unwrap_or_else(|e| panic!("{text:?} stopped at {}", e.offset))
}

fn stopped_at(text: &str) -> usize {
    let e = plan(text, Kind::Json).expect_err(text);
    assert!(e.offset <= text.len(), "{text:?}: offset {}", e.offset);
    assert!(text.is_char_boundary(e.offset));
    assert!(!e.message.is_empty());
    e.offset
}

#[test]
fn a_compact_value_becomes_rows_by_depth() {
    let text = r#"{"a":[1,2],"b":{},"c":"x"}"#;
    assert_eq!(
        shown(&json(text), text),
        vec![
            "0|{",
            "1|\"a\": [",
            "2|1,",
            "2|2",
            "1|],",
            "1|\"b\": {},",
            "1|\"c\": \"x\"",
            "0|}",
        ]
    );
}

#[test]
fn an_indented_value_keeps_its_lines_and_every_line_starts_at_its_depth() {
    let text = "{\n  \"a\": 1,\n  \"b\": [\n    2\n  ]\n}\n";
    let p = json(text);
    let depths: Vec<usize> = all_rows(&p, text)
        .iter()
        .map(|(_, rows)| {
            assert_eq!(rows.len(), 1);
            rows[0].depth
        })
        .collect();
    assert_eq!(depths, vec![0, 1, 1, 2, 1, 0]);
}

#[test]
fn an_empty_line_is_one_row_without_pieces() {
    let text = "[\n\n1\n]";
    let p = json(text);
    let rows = p.rows(text, 2, 2..2);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].pieces.is_empty());
    assert!(!rows[0].broken);
    assert_eq!(p.row_count(text, 2, 2..2), 1);
}

#[test]
fn an_empty_container_across_lines_closes_at_its_openers_depth() {
    let text = "{\n  \"a\": [\n  ]\n}";
    assert_eq!(
        shown(&json(text), text),
        vec!["0|{", "1|\"a\": [", "1|]", "0|}"]
    );
}

#[test]
fn a_container_with_only_white_space_inside_stays_one_row() {
    let text = "[ ]";
    assert_eq!(shown(&json(text), text), vec!["0|[]"]);
    let text = "{ \t}";
    assert_eq!(shown(&json(text), text), vec!["0|{}"]);
}

#[test]
fn a_value_after_a_colon_has_a_space_before_it_and_nothing_else_has() {
    let text = r#"{"a": true, "b": [1]}"#;
    let p = json(text);
    for (_, rows) in all_rows(&p, text) {
        for row in rows {
            for (i, piece) in row.pieces.iter().enumerate() {
                let after_colon = i > 0 && &text[row.pieces[i - 1].range.clone()] == ":";
                assert_eq!(piece.space_before, after_colon, "{:?}", piece);
            }
        }
    }
}

#[test]
fn pieces_are_classed() {
    let text = r#"{"k": ["s", -1.5e3, true, null]}"#;
    let p = json(text);
    let classes: Vec<(String, Class)> = all_rows(&p, text)
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .flat_map(|r| r.pieces.iter())
        .map(|piece| (text[piece.range.clone()].to_string(), piece.class))
        .collect();
    let expect = |s: &str, c: Class| {
        assert!(
            classes.iter().any(|(t, k)| t == s && *k == c),
            "{s} as {c:?} in {classes:?}"
        )
    };
    expect("\"k\"", Class::Key);
    expect("\"s\"", Class::String);
    expect("-1.5e3", Class::Number);
    expect("true", Class::Constant);
    expect("null", Class::Constant);
    expect(":", Class::Punctuation);
    expect("[", Class::Punctuation);
    expect(",", Class::Punctuation);
}

#[test]
fn a_string_is_one_piece_over_its_source_bytes() {
    let text = r#"["a\u0041\n\"q\"é"]"#;
    let p = json(text);
    let pieces: Vec<&str> = all_rows(&p, text)
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .flat_map(|r| r.pieces.iter())
        .filter(|piece| piece.class == Class::String)
        .map(|piece| &text[piece.range.clone()])
        .collect();
    assert_eq!(pieces, vec![r#""a\u0041\n\"q\"é""#]);
}

#[test]
fn a_leading_byte_order_mark_is_allowed_and_in_no_piece() {
    let text = "\u{feff}[1]";
    let p = json(text);
    for (_, rows) in all_rows(&p, text) {
        for row in rows {
            for piece in row.pieces {
                assert!(piece.range.start >= 3);
            }
        }
    }
    assert_eq!(shown(&p, text), vec!["0|[", "1|1", "0|]"]);
}

#[test]
fn the_longest_line_that_splits_is_reported() {
    let text = "{\"a\":1}\n";
    assert_eq!(json(text).longest_split_line(), 7);
    let text = "[\n  1,\n  [2, 3, 4]\n]";
    assert_eq!(json(text).longest_split_line(), "  [2, 3, 4]".len());
    let text = "{\n  \"a\": 1\n}";
    assert_eq!(json(text).longest_split_line(), 0);
}

#[test]
fn invalid_text_stops_at_the_first_offending_byte() {
    assert_eq!(stopped_at(""), 0);
    assert_eq!(stopped_at("   \n"), 4);
    assert_eq!(stopped_at("{\"a\": [1, 2"), 11);
    assert_eq!(stopped_at("{\"a\": [1, 2"), "{\"a\": [1, 2".len());
    assert_eq!(stopped_at("{\"a\": @}"), 6);
    assert_eq!(stopped_at("[1,2,]"), 5);
    assert_eq!(stopped_at("{\"a\":1,}"), 7);
    assert_eq!(stopped_at("1 2"), 2);
    assert_eq!(stopped_at("{} []"), 3);
    assert_eq!(stopped_at("[1 2]"), 3);
    assert_eq!(stopped_at("{\"a\" 1}"), 5);
    assert_eq!(stopped_at("{1:2}"), 1);
    assert_eq!(stopped_at("[01]"), 2);
    assert_eq!(stopped_at("[1.]"), 3);
    assert_eq!(stopped_at("[\"a\nb\"]"), 3);
    assert_eq!(stopped_at("[\"\\x\"]"), 3);
    assert_eq!(stopped_at("[\"\\ud800\"]"), 8);
    assert_eq!(stopped_at("[tru]"), 1);
    assert_eq!(stopped_at("\"abc"), 4);
    assert_eq!(stopped_at("[é]"), 1);
}

#[test]
fn a_stop_message_does_not_quote_the_text() {
    let e = plan("{\"a\": \u{1b}[31mX}", Kind::Json).unwrap_err();
    assert!(!e.message.contains('\u{1b}'));
    assert!(!e.message.contains('X'));
}

#[test]
fn a_hundred_thousand_nested_arrays_get_a_plan_without_overflowing_the_stack() {
    const N: usize = 100_000;
    let text = format!("{}{}", "[".repeat(N), "]".repeat(N));
    // A thread with a small stack: any recursion per level would overflow.
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let p = plan(&text, Kind::Json).unwrap();
            let range = lines(&text)[0].clone();
            let count = p.row_count(&text, 1, range.clone());
            let rows = p.rows(&text, 1, range);
            assert_eq!(count, 2 * N - 1);
            assert_eq!(rows.len(), count);
            assert_eq!(rows[0].depth, 0);
            assert_eq!(rows[N - 1].depth, N - 1);
            assert_eq!(rows[2 * N - 2].depth, 0);
        })
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn a_million_unclosed_brackets_stop_at_the_end() {
    let text = "[".repeat(1_000_000);
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || assert_eq!(plan(&text, Kind::Json).unwrap_err().offset, 1_000_000))
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn json_lines_format_good_lines_and_mark_a_broken_one() {
    let text = "{\"a\":1}\nnot json\n[2]\n\n  1 2\n";
    let p = plan(text, Kind::JsonLines).expect("json lines never fail");
    assert_eq!(p.kind(), Kind::JsonLines);
    let ls = lines(text);
    assert_eq!(ls.len(), 5);

    let l1 = p.rows(text, 1, ls[0].clone());
    assert_eq!(l1.len(), 3);
    assert!(l1.iter().all(|r| !r.broken));

    let l2 = p.rows(text, 2, ls[1].clone());
    assert_eq!(l2.len(), 1);
    assert!(l2[0].broken);
    assert_eq!(l2[0].pieces.len(), 1);
    assert_eq!(l2[0].pieces[0].class, Class::Plain);
    assert_eq!(l2[0].pieces[0].range, ls[1].clone());
    assert_eq!(l2[0].depth, 0);

    let l3 = p.rows(text, 3, ls[2].clone());
    assert_eq!(l3.len(), 3);
    assert_eq!(l3[1].depth, 1);

    let l4 = p.rows(text, 4, ls[3].clone());
    assert_eq!(l4.len(), 1);
    assert!(l4[0].pieces.is_empty());
    assert!(!l4[0].broken);

    let l5 = p.rows(text, 5, ls[4].clone());
    assert_eq!(l5.len(), 1);
    assert!(l5[0].broken);
    assert_eq!(l5[0].pieces[0].range, ls[4].clone());

    for (i, r) in ls.iter().enumerate() {
        assert_eq!(
            p.row_count(text, i + 1, r.clone()),
            p.rows(text, i + 1, r.clone()).len()
        );
    }
    assert_eq!(p.longest_split_line(), 7);
}

#[test]
fn every_json_lines_line_starts_at_depth_zero() {
    let text = "[1\n{\"a\":[2]}\n";
    let p = plan(text, Kind::JsonLines).unwrap();
    let ls = lines(text);
    assert!(p.rows(text, 1, ls[0].clone())[0].broken);
    let rows = p.rows(text, 2, ls[1].clone());
    assert_eq!(rows[0].depth, 0);
    assert!(!rows[0].broken);
}

// ---------------------------------------------------------------------
// Where the check stops, and what it says (data-check-mutants).
// ---------------------------------------------------------------------

#[test]
fn a_stop_where_a_key_or_the_end_of_the_object_may_come_says_so() {
    let at_open = plan("{1}", Kind::Json).unwrap_err();
    assert_eq!(at_open.offset, 1);
    assert!(at_open.message.contains('}'), "{}", at_open.message);

    let after_comma = plan(r#"{"a":1,1}"#, Kind::Json).unwrap_err();
    assert_eq!(after_comma.offset, 7);
    assert!(
        !after_comma.message.contains('}'),
        "{}",
        after_comma.message
    );
}

#[test]
fn every_kind_of_line_ending_is_white_space_that_starts_a_line_at_its_depth() {
    for eol in ["\n", "\r\n", "\r"] {
        let text = format!("[{eol}[{eol}1{eol}]{eol}]");
        assert_eq!(
            shown(&json(&text), &text),
            vec!["0|[", "1|[", "2|1", "1|]", "0|]"],
            "{text:?}"
        );
    }
    let text = "{\r\n\"a\":1}";
    assert_eq!(shown(&json(text), text), vec!["0|{", "1|\"a\": 1", "0|}"]);
}

// ---------------------------------------------------------------------
// Numbers.
// ---------------------------------------------------------------------

#[test]
fn an_exponent_may_have_a_sign_and_digits_after_it() {
    for text in [
        "[1e5]",
        "[1E5]",
        "[1e+5]",
        "[1e-5]",
        "[1E+05]",
        "[-0.5e-10]",
        "[0e0]",
        "[2.5E-3,7]",
    ] {
        json(text);
    }
}

#[test]
fn an_exponent_with_no_digits_stops_where_they_should_start() {
    assert_eq!(stopped_at("[1e]"), 3);
    assert_eq!(stopped_at("[1e+]"), 4);
    assert_eq!(stopped_at("[1E-]"), 4);
    assert_eq!(stopped_at("[1e"), 3);
}

// ---------------------------------------------------------------------
// Strings with \u escapes, and surrogate pairs.
// ---------------------------------------------------------------------

/// The text `["<inside>"]`.
fn in_array(inside: &str) -> String {
    format!("[\"{inside}\"]")
}

#[test]
fn unicode_escapes_in_either_case_and_surrogate_pairs_are_valid() {
    for inside in [
        r"\u0041\u00e9\u00E9\uffff\uFFFF\ue000\ud7ff\uD7FF\u0000",
        r"\ud83d\ude00",
        r"\uD83D\uDE00",
        r"\uDbFf\udFfF",
        r"\ud800\udc00",
        r"\udbff\udfff",
        r"a\ud83d\ude00b",
        r"\ud83d\ude00\ud83d\ude00",
        r"\ud83d\ude00\n\u0041",
    ] {
        let text = in_array(inside);
        json(&text);
    }
}

#[test]
fn a_high_surrogate_must_be_followed_by_a_low_one_as_an_escape() {
    // The check stops right after the high surrogate (offset 8).
    for inside in [
        r"\ud800",
        r"\ud800\n",
        r"\ud800u0041",
        r"\ud800x",
        r"\ud800\u0041",
        r"\ud800\ud800",
        r"\ud800\udbff",
        r"\ud800\ue000",
        r"\uDBFF\uE000",
    ] {
        assert_eq!(stopped_at(&in_array(inside)), 8, "{inside}");
    }
    assert_eq!(stopped_at(r#"["\ud800"#), 8);
    assert_eq!(stopped_at(r#"["\ud800\"#), 8);
}

#[test]
fn a_high_surrogate_cut_off_in_its_pair_stops_at_the_end_of_the_text() {
    assert_eq!(stopped_at(r#"["\ud800\u"#), 10);
    assert_eq!(stopped_at(r#"["\ud800\udc"#), 12);
}

#[test]
fn a_low_surrogate_alone_stops_at_its_backslash() {
    assert_eq!(stopped_at(&in_array(r"\udc00")), 2);
    assert_eq!(stopped_at(&in_array(r"\uDFFF")), 2);
    assert_eq!(stopped_at(&in_array(r"ab\udfff")), 4);
    // After a complete pair, a further low surrogate is alone.
    assert_eq!(stopped_at(&in_array(r"\ud83d\ude00\ude00")), 14);
}

#[test]
fn an_escape_with_a_bad_or_missing_hex_digit_stops_there() {
    assert_eq!(stopped_at(r#"["\u12g4"]"#), 6);
    assert_eq!(stopped_at(r#"["\u12"]"#), 6);
    assert_eq!(stopped_at(r#"["\uG000"]"#), 4);
    assert_eq!(stopped_at(r#"["\u12"#), 6);
    assert_eq!(stopped_at(r#"["\u"#), 4);
    assert_eq!(stopped_at(r#"["\"#), 3);
}

// ---------------------------------------------------------------------
// JSON Lines and a byte order mark.
// ---------------------------------------------------------------------

#[test]
fn in_json_lines_only_the_first_line_may_start_with_a_byte_order_mark() {
    let text = "\u{feff}{\"a\":1}\n\u{feff}{\"b\":2}\n";
    let p = plan(text, Kind::JsonLines).unwrap();
    let ls = lines(text);
    let first = p.rows(text, 1, ls[0].clone());
    assert_eq!(first.len(), 3);
    assert!(first.iter().all(|r| !r.broken));
    let second = p.rows(text, 2, ls[1].clone());
    assert_eq!(second.len(), 1);
    assert!(second[0].broken);
}

// ---------------------------------------------------------------------
// Ranges that are not a whole line.
// ---------------------------------------------------------------------

#[test]
fn a_range_that_cuts_a_character_in_two_is_one_row_without_pieces() {
    let text = "[\"é\"]";
    let p = json(text);
    // 3 is inside the é (bytes 2..4).
    for range in [3..5, 0..3, 3..3] {
        let rows = p.rows(text, 1, range.clone());
        assert_eq!(rows.len(), 1, "{range:?}");
        assert!(rows[0].pieces.is_empty(), "{range:?}");
        assert_eq!(p.row_count(text, 1, range), 1);
    }
}

#[test]
fn a_range_that_starts_inside_a_string_is_shown_piece_by_piece() {
    let text = "[\"a é@ b\"]";
    let p = json(text);
    // From after the opening quote to before the closing one.
    assert_eq!(p.row_count(text, 1, 2..9), 1);
    let rows = p.rows(text, 1, 2..9);
    assert_eq!(rows.len(), 1);
    let pieces: Vec<(&str, Class)> = rows[0]
        .pieces
        .iter()
        .map(|piece| (&text[piece.range.clone()], piece.class))
        .collect();
    assert_eq!(
        pieces,
        vec![
            ("a", Class::Plain),
            ("é", Class::Plain),
            ("@", Class::Plain),
            ("b", Class::Plain)
        ]
    );
}
