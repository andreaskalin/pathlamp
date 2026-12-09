//! The motions of the column cursor over random documents: after any
//! sequence of the seven targets of `view.goto` (`char`, `word`,
//! `word_end`, `line_start`, `line_end`, `find`, `till`) mixed with
//! `view.cursor`, `view.column` and line motions, the cursor is on the
//! start of a unit drawn on its line, exactly the cells of that unit
//! are reversed, `char next` followed by `char prev` returns to the unit
//! the cursor left (when the first moved it), `line_start`,
//! `line_end`, `find` and `till` keep the source line, and with the
//! column off every one of the seven is error 1002 `view.no_column`.
//!
//! Every block of a generated document is one source line, as in
//! `column_cursor_property.rs`.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::mouse::source_offset;
use codeless_tui::{EventLoop, Viewing};
use column_motions_common::is_no_column;
use mouse_select_common::*;
use proptest::prelude::*;
use serde_json::{Value, json};
use unicode_segmentation::UnicodeSegmentation;

fn word() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "alpha",
        "beta",
        "é",
        "日本",
        "e\u{301}x",
        "ab",
        "x",
        "gamma",
        "日",
        "z9",
        "**b**",
        "a.b",
        "=>",
        "_x_",
    ])
}

fn words() -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 1..5).prop_map(|w| w.join(" "))
}

fn block() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => words(),
        1 => words().prop_map(|w| format!("# {w}")),
        2 => prop::collection::vec(words(), 1..4)
            .prop_map(|items| items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n")),
        2 => prop::collection::vec((word(), word(), word()), 1..4).prop_map(|rows| {
            let mut table = String::from("| head a | head b | head c |\n|---|---|---|");
            for (a, b, c) in rows {
                table.push_str(&format!("\n| {a} | {b} | {c} |"));
            }
            table
        }),
        2 => prop::collection::vec((0usize..2, words()), 1..4).prop_map(|lines| {
            let code: Vec<String> = lines
                .iter()
                .map(|(indent, w)| format!("{}{w}", " ".repeat(*indent * 2)))
                .collect();
            format!("```text\n{}\n```", code.join("\n"))
        }),
        1 => Just("***".to_string()),
    ]
}

fn document() -> impl Strategy<Value = String> {
    prop::collection::vec(block(), 1..6).prop_map(|blocks| blocks.join("\n\n") + "\n")
}

#[derive(Debug, Clone)]
enum Op {
    Place(usize, usize),
    Line(usize),
    Column(Option<bool>),
    Scroll(&'static str, i64),
    Goto(usize),
    Char(&'static str, i64),
    Word(&'static str, i64),
    WordEnd(&'static str, i64),
    LineStart,
    LineEnd,
    Find(&'static str, char, &'static str, i64),
}

fn dir() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["next", "prev"])
}

fn op() -> impl Strategy<Value = Op> {
    let count = prop::sample::select(vec![1i64, 1, 1, 2, 3, 7]);
    let found = prop::sample::select(vec!['a', 'b', 'e', 'x', '日', 'é', ' ', 'h', 'z', '9', '_']);
    prop_oneof![
        3 => (1usize..24, 1usize..50).prop_map(|(line, col)| Op::Place(line, col)),
        1 => (1usize..24).prop_map(Op::Line),
        1 => prop::option::of(any::<bool>()).prop_map(Op::Column),
        2 => (prop::sample::select(vec!["line", "line", "half_page", "page"]), prop::sample::select(vec![-3i64, -1, 1, 1, 2]))
            .prop_map(|(unit, count)| Op::Scroll(unit, count)),
        1 => (1usize..24).prop_map(Op::Goto),
        4 => (dir(), count.clone()).prop_map(|(d, c)| Op::Char(d, c)),
        3 => (dir(), count.clone()).prop_map(|(d, c)| Op::Word(d, c)),
        3 => (dir(), count.clone()).prop_map(|(d, c)| Op::WordEnd(d, c)),
        2 => Just(Op::LineStart),
        2 => Just(Op::LineEnd),
        4 => (prop::sample::select(vec!["find", "till"]), found, dir(), count)
            .prop_map(|(t, ch, d, c)| Op::Find(t, ch, d, c)),
    ]
}

fn field(got: &Value, key: &str) -> usize {
    let found = got[key].as_u64();
    usize::try_from(found.unwrap_or_else(|| panic!("`{key}` is missing from {got}"))).unwrap()
}

fn line_start(text: &str, line: usize) -> usize {
    text.split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum()
}

fn line_end(text: &str, line: usize) -> usize {
    let start = line_start(text, line);
    text[start..].find('\n').map_or(text.len(), |i| start + i)
}

/// Where the cursor stands: `(line, col, offset, index)`.
fn stand(view: &mut EventLoop) -> (usize, usize, usize, usize) {
    let got = ok(view, "view.cursor", json!({}));
    (
        field(&got, "line"),
        field(&got, "col"),
        field(&got, "offset"),
        field(&got, "index"),
    )
}

/// The cursor is on the start of a drawn unit of its line, and the
/// cells of that unit are the ones reversed.
fn on_a_unit(
    view: &mut EventLoop,
    doc: &str,
    width: u16,
    height: u16,
) -> Result<(), TestCaseError> {
    let got = ok(view, "view.cursor", json!({}));
    let lit = highlight(view, width, height);
    let line = field(&got, "line");
    let col = field(&got, "col");
    let offset = field(&got, "offset");
    prop_assert!(doc.is_char_boundary(offset));
    let (start, end) = (line_start(doc, line), line_end(doc, line));
    prop_assert!(
        start <= offset && offset <= end,
        "offset {} outside line {} {}..{}",
        offset,
        line,
        start,
        end
    );
    prop_assert!(
        offset == start || offset < end,
        "past the end of the text: {:?}",
        got
    );
    prop_assert_eq!(
        col,
        doc[start..offset].chars().count() + 1,
        "{:?} in {:?}",
        got,
        doc
    );
    let on_a_boundary = doc[start..end]
        .grapheme_indices(true)
        .any(|(i, _)| start + i == offset)
        || offset == start;
    prop_assert!(
        on_a_boundary,
        "offset {} splits a character in {:?}",
        offset,
        doc
    );

    let index = field(&got, "index");
    let first = top(view) as usize;
    prop_assert!(
        index >= first,
        "the cursor {} is above the top {}",
        index,
        first
    );
    let row = index - first + 2;
    prop_assert!(
        row < usize::from(height),
        "the cursor {} is below the screen (top {})",
        index,
        first
    );
    let row = row as u16;
    let text = &screen(view)[usize::from(row) - 1];
    if text.chars().count() + 2 >= usize::from(width) {
        return Ok(()); // scrolled sideways: part of the row is not on screen
    }
    let shown: Vec<(u16, u16)> = (1..=width)
        .filter(|&x| source_offset(view.view_mut(), x, row) == Some(offset))
        .map(|x| (x, row))
        .collect();
    // A thematic break is drawn as a row of `─` and nothing else.
    let rule = !text.trim().is_empty() && text.trim().chars().all(|c| c == '─');
    if text.starts_with('┌') || text.starts_with('└') || rule {
        prop_assert_eq!(
            lit,
            vec![],
            "a frame row or a rule has no column: {:?}",
            text
        );
    } else if text.is_empty() {
        // A blank row, an empty line or a spacer: one cell is the cursor (P48, P53).
        prop_assert_eq!(lit, vec![(1, row)], "an empty line, {:?}", got);
    } else {
        prop_assert_eq!(&lit, &shown, "row {:?}, {:?}", text, got);
        prop_assert!(
            !lit.is_empty() || offset == start,
            "drawn text, but no reversed cell: {:?} {:?}",
            text,
            got
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn the_motions_leave_the_cursor_on_a_drawn_unit_and_char_goes_and_comes_back(
        doc in document(),
        width in prop::sample::select(vec![40u16, 60, 80]),
        numbers in any::<bool>(),
        ops in prop::collection::vec(op(), 1..14),
    ) {
        let height = 16;
        let (mut view, _tmp) = selecting(&doc, "doc.md", width, height);
        if numbers {
            toggle(&mut view, "view.code_line_numbers");
        }
        let mut on = false;
        for op in &ops {
            let mut motion: Option<Value> = None;
            match op {
                Op::Place(line, col) => {
                    ok(&mut view, "view.cursor", json!({"line": line, "col": col}));
                    on = true;
                }
                Op::Line(line) => {
                    ok(&mut view, "view.cursor", json!({"line": line}));
                }
                Op::Column(enabled) => {
                    let got = match enabled {
                        Some(e) => ok(&mut view, "view.column", json!({"enabled": e})),
                        None => ok(&mut view, "view.column", json!({})),
                    };
                    on = enabled.unwrap_or(!on);
                    prop_assert_eq!(&got["enabled"], &json!(on));
                }
                Op::Scroll(unit, count) => {
                    ok(&mut view, "view.scroll", json!({"unit": unit, "count": count}));
                }
                Op::Goto(line) => {
                    ok(&mut view, "view.goto", json!({"target": "line", "value": line}));
                }
                Op::Char(d, c) => {
                    motion = Some(json!({"target": "char", "direction": d, "count": c}));
                }
                Op::Word(d, c) => {
                    motion = Some(json!({"target": "word", "direction": d, "count": c}));
                }
                Op::WordEnd(d, c) => {
                    motion = Some(json!({"target": "word_end", "direction": d, "count": c}));
                }
                Op::LineStart => motion = Some(json!({"target": "line_start"})),
                Op::LineEnd => motion = Some(json!({"target": "line_end"})),
                Op::Find(t, ch, d, c) => {
                    motion = Some(json!({"target": t, "value": ch.to_string(), "direction": d, "count": c}));
                }
            }
            if let Some(params) = motion {
                if !on {
                    let error = dispatch(&mut view, "view.goto", params.clone());
                    let error = error.expect_err("a motion with the column off");
                    prop_assert!(is_no_column(&error), "{} gave {}", params, error);
                    continue;
                }
                let before = stand(&mut view);
                // On a character: an empty line shows the cursor too (P48),
                // as does a spacer (P53), and `char` does not come back
                // to them.
                let lit = highlight(&view, width, height);
                let blank = lit
                    .first()
                    .is_some_and(|&(_, y)| screen(&mut view)[usize::from(y) - 1].is_empty());
                let drawn = !lit.is_empty() && !blank && !doc[before.2..].starts_with('\n');
                ok(&mut view, "view.goto", params.clone());
                let after = stand(&mut view);
                let target = params["target"].as_str().unwrap();
                let forward = params["direction"] == "next";
                match target {
                    "line_start" => prop_assert!(after.2 <= before.2 && after.0 == before.0, "{:?} {:?}", before, after),
                    "line_end" => prop_assert!(after.2 >= before.2 && after.0 == before.0, "{:?} {:?}", before, after),
                    "find" | "till" => {
                        prop_assert_eq!(after.0, before.0, "{} left the source line", params);
                        if forward {
                            prop_assert!(after.2 >= before.2, "{} went back: {:?} {:?}", params, before, after);
                        } else {
                            prop_assert!(after.2 <= before.2, "{} went forward: {:?} {:?}", params, before, after);
                        }
                        if target == "find" && after.2 != before.2 {
                            let ch = params["value"].as_str().unwrap();
                            prop_assert!(doc[after.2..].starts_with(ch), "{} is not on its character: {:?}", params, after);
                        }
                    }
                    "char" | "word" | "word_end" => {
                        if forward {
                            prop_assert!(after.2 >= before.2, "{} went back: {:?} {:?}", params, before, after);
                        } else {
                            prop_assert!(after.2 <= before.2, "{} went forward: {:?} {:?}", params, before, after);
                        }
                    }
                    _ => unreachable!(),
                }
                if target == "char" && params["count"] == 1 && drawn && after.2 != before.2 {
                    let back = json!({
                        "target": "char",
                        "direction": if forward { "prev" } else { "next" },
                    });
                    ok(&mut view, "view.goto", back);
                    let again = stand(&mut view);
                    prop_assert_eq!(again.2, before.2, "{} and back from {:?} via {:?}", params, before, after);
                }
            }
            if on {
                on_a_unit(&mut view, &doc, width, height)?;
            } else {
                let got = ok(&mut view, "view.cursor", json!({}));
                prop_assert!(got.get("col").is_none_or(Value::is_null), "{} after {:?}", got, op);
                prop_assert_eq!(highlight(&view, width, height), vec![], "nothing is drawn with the column off after {:?}", op);
            }
        }
    }
}
