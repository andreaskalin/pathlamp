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
