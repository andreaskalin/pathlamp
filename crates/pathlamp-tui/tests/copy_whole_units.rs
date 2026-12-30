//! What is written for one character of a value (a doubled quote in a CSV
//! field, an entity in markdown, a CR LF) is selected and copied whole by
//! `v` and `V`, whichever end of the selection is on it. The quotes around
//! a field, which are no character of it, are in or out as the rest has it.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::json;
use tempfile::TempDir;

/// A viewer on `text` saved as `name`, 40 by 14, its tables wrapped.
fn viewer(name: &str, text: &str) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(text, name, 40, 14);
    ok(&mut view, "view.wrap", json!({ "enabled": true }));
    (view, dir)
}

/// Puts the column cursor on the character written at `offset`, going there
/// from the top one character drawn after the other.
#[track_caller]
fn stand_on(view: &mut EventLoop, offset: usize) {
    ok(view, "view.column", json!({ "enabled": true }));
    let next = json!({ "target": "char", "direction": "next" });
    for _ in 0..400 {
        if ok(view, "view.cursor", json!({}))["offset"] == offset {
            return;
        }
        ok(view, "view.goto", next.clone());
    }
    panic!("no character at {offset}: {:#?}", screen(view));
}

/// Selects in `mode` from the character written at `from` to the one at
/// `to`, copies with `y`, and returns what the clipboard got.
#[track_caller]
fn yanked(view: &mut EventLoop, mode: &str, from: usize, to: usize) -> String {
    stand_on(view, from);
    ok(view, "sel.start", json!({ "mode": mode }));
    ok(view, "sel.extend", json!({ "to": { "offset": to } }));
    let before = copied().len();
    key(view, "y");
    let copied = copied();
    assert_eq!(copied.len(), before + 1, "{:#?}", screen(view));
    copied[before].clone()
}

/// Both ways over `text` from the first place of `first` to that of `last`
/// copy `expected`.
#[track_caller]
fn both_ways(name: &str, text: &str, mode: &str, (first, last): (&str, &str), expected: &str) {
    let (from, to) = (text.find(first).unwrap(), text.find(last).unwrap());
    for (from, to) in [(from, to), (to, from)] {
        let (mut view, _dir) = viewer(name, text);
        assert_eq!(yanked(&mut view, mode, from, to), expected, "{mode} {from}");
    }
}

const QUOTES: &str = "k,v\na,\"say \"\"hi\"\"\"\nz,last\n";

const TABLE: &str = "| k | v |\n|--|--|\n| a | x &lt; |\n| z | y |\n";

// Rows selected with `V`.

#[test]
fn rows_that_end_in_a_doubled_quote_are_marked_with_both() {
    let pair = ("a,", "\"\"\"\n");
    both_ways("t.csv", QUOTES, "line", pair, "a,\"say \"\"hi\"\"\"\n");
    let mut rows = 0;
    for count in 1..40 {
        let words = "y ".repeat(count);
        let text = format!("k,v\na,\"one\n{words}end\"\" tail\"\n");
        let (mut view, _dir) = viewer("t.csv", &text);
        // The pair ends a row of the screen when the tail is wrapped off it.
        if !screen(&mut view).iter().any(|row| row.ends_with("end\"")) {
            continue;
        }
        rows += 1;
        let at = text.find("\"\"").unwrap();
        stand_on(&mut view, at);
        ok(&mut view, "sel.start", json!({ "mode": "line" }));
        let got = selected(&mut view).expect("selected");
        assert!(got.ends_with("end\"\""), "{got:?}");
    }
    assert!(rows > 0, "no width had the pair at the end of a row");
}

#[test]
fn rows_that_end_in_an_entity_are_copied_with_all_of_it() {
    let text = "tail &amp;\n\nlast\n";
    both_ways("t.md", text, "line", ("tail", "&amp;"), "tail &amp;\n");
    both_ways("t.md", TABLE, "line", ("a |", "&lt;"), "| a | x &lt; |\n");
}

// A CR LF is one cluster, and one byte of a line break is all of it.

#[test]
fn a_quoted_line_break_at_the_end_of_a_selection_is_copied_whole() {
    for end in ["\n", "\r\n"] {
        let text = format!("k,v\na,\"one{end}two\"\nz,last\n");
        let upto = format!("a,\"one{end}");
        let brk = if end == "\n" { "\ntwo" } else { "\r\ntwo" };
        both_ways("t.csv", &text, "char", ("a,", brk), &upto);
        let row = format!("a,\"one{end}two\"\n");
        both_ways("t.csv", &text, "line", ("a,", "two"), &row);
    }
}

// Characters selected with `v`, and with the mouse.

#[test]
fn a_doubled_quote_at_the_end_of_a_selection_is_copied_whole() {
    let pair = ("a,", "\"\"\"\n");
    both_ways("t.csv", QUOTES, "char", pair, "a,\"say \"\"hi\"\"");
    // Of the pair alone, and of one that is not at the end of its row.
    both_ways("t.csv", QUOTES, "char", ("\"\"hi", "\"\"hi"), "\"\"");
    let text = "k,v,w\na,\"x\"\"\",tail\n";
    both_ways("t.csv", text, "char", ("x", "\"\"\""), "x\"\"");
}

#[test]
fn an_entity_at_the_end_of_a_selection_is_copied_whole() {
    let text = "tail &amp;\n\nlast\n";
    both_ways("t.md", text, "char", ("tail", "&amp;"), "tail &amp;");
    both_ways("t.md", text, "char", ("&amp;", "&amp;"), "&amp;");
    both_ways("t.md", TABLE, "char", ("a |", "&lt;"), "a | x &lt;");
}

/// A viewer on the record view of [`QUOTES`]'s row, and the ends of its
/// value.
fn record() -> (EventLoop, TempDir, usize, usize) {
    let (mut view, dir) = viewer("t.csv", QUOTES);
    ok(&mut view, "view.cursor", json!({ "line": 2 }));
    ok(&mut view, "view.record", json!({ "enabled": true }));
    let from = QUOTES.find("say").unwrap();
    let to = QUOTES.find("\"\"\"").unwrap();
    (view, dir, from, to)
}

#[test]
fn the_record_view_copies_a_doubled_quote_whole() {
    for mode in ["char", "line"] {
        for back in [false, true] {
            let (mut view, _dir, from, to) = record();
            let (from, to) = if back { (to, from) } else { (from, to) };
            let got = yanked(&mut view, mode, from, to);
            // By rows the record's line of the file is taken whole.
            let expected = match mode {
                "line" => "a,\"say \"\"hi\"\"\"\n",
                _ => "say \"\"hi\"\"",
            };
            assert_eq!(got, expected, "{mode} {back}");
        }
    }
}

#[test]
fn a_drag_of_the_mouse_to_a_doubled_quote_takes_both() {
    for back in [false, true] {
        let (mut view, _dir) = viewer("t.csv", QUOTES);
        let start = cell_of(&mut view, "say", 0);
        let quote = cell_of(&mut view, "hi\"", 2);
        let (from, to) = if back { (quote, start) } else { (start, quote) };
        drag(&mut view, from, to);
        let got = selected(&mut view);
        assert_eq!(got.as_deref(), Some("say \"\"hi\"\""), "{back}");
    }
}

/// What a CSV field or a markdown line is written with, a character or a
/// word each.
const CSV_ATOMS: [&str; 7] = ["word", " ", "\"\"", "&amp;", "\n", "\r\n", "x"];
const MARKDOWN_ATOMS: [&str; 6] = ["word", " ", "&amp;", "&lt;", "\n", "x"];

/// The text of `atoms` between `head` and `tail`, and the offsets at which
/// no character of it is cut. In a CSV field an entity is five of them.
fn written(head: &str, atoms: &[&str], tail: &str, markdown: bool) -> (String, Vec<usize>) {
    let mut text = head.to_owned();
    let mut borders: Vec<usize> = (0..=head.len()).collect();
    for atom in atoms {
        if *atom == "word" || (*atom == "&amp;" && !markdown) {
            borders.extend((1..atom.len()).map(|i| text.len() + i));
        }
        text.push_str(atom);
        borders.push(text.len());
    }
    let end = text.len();
    text.push_str(tail);
    borders.extend(end..=text.len());
    (text, borders)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn what_is_copied_by_rows_is_source_cut_between_characters(
        markdown in any::<bool>(),
        picks in prop::collection::vec(any::<prop::sample::Index>(), 1..40),
        ends in (any::<prop::sample::Index>(), any::<prop::sample::Index>()),
        width in 14u16..40,
    ) {
        let (name, head, tail, atoms) = match markdown {
            true => ("t.md", "start ", " end\n", &MARKDOWN_ATOMS[..]),
            false => ("t.csv", "k,v\na,\"start ", " end\"\nz,last\n", &CSV_ATOMS[..]),
        };
        let atoms: Vec<&str> = picks.iter().map(|pick| *pick.get(atoms)).collect();
        let (text, borders) = written(head, &atoms, tail, markdown);
        let (mut view, _dir) = selecting(&text, name, width, 60);
        ok(&mut view, "view.wrap", json!({ "enabled": true }));
        let past = ok(&mut view, "view.cursor", json!({ "index": 10_000 }));
        let rows = number(&past["index"]) + 1;
        let (from, to) = (ends.0.index(rows), ends.1.index(rows));
        ok(&mut view, "view.cursor", json!({ "index": from }));
        ok(&mut view, "sel.start", json!({ "mode": "line" }));
        ok(&mut view, "view.cursor", json!({ "index": to }));
        if let Some((start, end)) = sel_range(&mut view) {
            prop_assert!(borders.contains(&start), "start {start} of {text:?}");
            prop_assert!(borders.contains(&end), "end {end} of {text:?}");
            let got = selected(&mut view).unwrap();
            prop_assert_eq!(got.replace('\r', ""), text[start..end].replace('\r', ""));
        }
    }
}

fn number(value: &serde_json::Value) -> usize {
    usize::try_from(value.as_u64().unwrap()).unwrap()
}
