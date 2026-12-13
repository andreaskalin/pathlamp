//! `sel.start`, `sel.extend`, `sel.set`, `sel.get` and `sel.clear` on the
//! virtual client: a selection is a range of the document's source text,
//! made with the cursor's motions or set directly, and what `sel.get`
//! returns is the source slice of the range, whatever the view draws
//! around it.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn dir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("pathlamp-tui-selection-")
        .tempdir()
        .unwrap()
}

fn viewing_named(text: &str, name: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = dir();
    let path = tmp.path().join(name);
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

fn viewing(text: &str) -> (EventLoop, tempfile::TempDir) {
    viewing_named(text, "doc.md")
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn key(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

fn start(view: &mut EventLoop, mode: &str) {
    ok(view, "sel.start", json!({"mode": mode}));
}

fn extend(view: &mut EventLoop, offset: usize) -> Value {
    ok(view, "sel.extend", json!({"to": {"offset": offset}}))
}

fn set(view: &mut EventLoop, start: usize, end: usize) {
    ok(
        view,
        "sel.set",
        json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
    );
}

fn text(view: &mut EventLoop) -> String {
    ok(view, "sel.get", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn offsets(view: &mut EventLoop) -> (u64, u64) {
    let got = ok(view, "sel.get", json!({}));
    (
        got["range"]["start"]["offset"].as_u64().unwrap(),
        got["range"]["end"]["offset"].as_u64().unwrap(),
    )
}

const WORDS: &str = "alpha beta gamma delta\n\nsecond line here\n\nthird é日本 end\n";

fn at(needle: &str) -> usize {
    WORDS.find(needle).unwrap()
}

#[test]
fn a_char_selection_extended_to_the_third_word_returns_those_words_range_and_text() {
    let (mut view, _tmp) = viewing(WORDS);
    start(&mut view, "char");
    // The last character of `gamma`: the selection includes it.
    let last = at("gamma") + 4;
    let range = extend(&mut view, last);
    let got = ok(&mut view, "sel.get", json!({}));
    assert_eq!(got["text"], "alpha beta gamma");
    assert_eq!(
        got["range"],
        json!({
            "start": {"offset": 0, "line": 1, "col": 1},
            "end": {"offset": 16, "line": 1, "col": 17},
        })
    );
    assert_eq!(
        range["range"], got["range"],
        "`sel.extend` returns the range"
    );
}

#[test]
fn a_selection_made_against_the_reading_direction_is_the_same_text() {
    let (mut view, _tmp) = viewing(WORDS);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    start(&mut view, "char");
    extend(&mut view, at("beta"));
    assert_eq!(
        text(&mut view),
        "beta gamma delta\n\ns",
        "from the anchor's character back to the free end"
    );
}

#[test]
fn a_motion_moves_the_free_end_to_the_start_of_the_cursor_line() {
    let (mut view, _tmp) = viewing(WORDS);
    start(&mut view, "char");
    assert_eq!(text(&mut view), "a", "the anchor's own character");
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 2}),
    );
    assert_eq!(text(&mut view), "alpha beta gamma delta\n\ns");
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -2}),
    );
    assert_eq!(text(&mut view), "a");
}

#[test]
fn a_line_selection_extended_into_the_middle_of_the_next_line_has_both_lines_whole() {
    let (mut view, _tmp) = viewing(WORDS);
    start(&mut view, "line");
    extend(&mut view, at("line here") + 2);
    assert_eq!(
        text(&mut view),
        "alpha beta gamma delta\n\nsecond line here\n"
    );
    // The same by the cursor's motion alone: a whole line, not a part.
    let (mut other, _tmp) = viewing(WORDS);
    start(&mut other, "line");
    ok(
        &mut other,
        "view.scroll",
        json!({"unit": "line", "count": 2}),
    );
    assert_eq!(
        text(&mut other),
        "alpha beta gamma delta\n\nsecond line here\n"
    );
}

#[test]
fn a_line_selection_of_the_last_line_has_no_terminator_it_does_not_have() {
    let (mut view, _tmp) = viewing("one\n\ntwo");
    ok(&mut view, "view.cursor", json!({"line": 3}));
    start(&mut view, "line");
    assert_eq!(text(&mut view), "two");
}

#[test]
fn starting_the_other_mode_keeps_the_anchor_and_the_free_end() {
    let (mut view, _tmp) = viewing(WORDS);
    start(&mut view, "char");
    extend(&mut view, at("gamma"));
    assert_eq!(text(&mut view), "alpha beta g");
    start(&mut view, "line");
    assert_eq!(text(&mut view), "alpha beta gamma delta\n");
    start(&mut view, "char");
    assert_eq!(text(&mut view), "alpha beta g");
}

#[test]
fn sel_set_makes_sel_get_return_exactly_that_range_without_a_start() {
    let (mut view, _tmp) = viewing(WORDS);
    set(&mut view, at("beta"), at("beta") + 10);
    assert_eq!(text(&mut view), "beta gamma");
    assert_eq!(offsets(&mut view), (6, 16));
    // The same range by line and column.
    ok(
        &mut view,
        "sel.set",
        json!({"range": {"start": {"line": 3, "col": 8}, "end": {"line": 3, "col": 12}}}),
    );
    assert_eq!(text(&mut view), "line");
}

#[test]
fn sel_set_takes_the_ends_in_either_order_and_rejects_an_empty_range() {
    let (mut view, _tmp) = viewing(WORDS);
    set(&mut view, 16, 6);
    assert_eq!(text(&mut view), "beta gamma");
    let error = dispatch(
        &mut view,
        "sel.set",
        json!({"range": {"start": {"offset": 5}, "end": {"offset": 5}}}),
    )
    .unwrap_err();
    assert_eq!(error["code"], -32602, "{error}");
    assert_eq!(error["data"]["kind"], "sel.empty_range", "{error}");
    assert_eq!(
        text(&mut view),
        "beta gamma",
        "a failed set changes nothing"
    );
    let error = dispatch(
        &mut view,
        "sel.set",
        json!({"range": {"start": {"offset": 0}, "end": {"offset": 9999}}}),
    )
    .unwrap_err();
    assert_eq!(error["data"]["kind"], "sel.bad_position", "{error}");
}

#[test]
fn sel_clear_after_sel_start_makes_sel_get_error_1002_nothing_selected() {
    let (mut view, _tmp) = viewing(WORDS);
    let error = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
    assert_eq!(error["data"]["kind"], "sel.none", "{error}");
    start(&mut view, "char");
    ok(&mut view, "sel.clear", json!({}));
    let error = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
    assert_eq!(error["data"]["kind"], "sel.none", "{error}");
    let error = dispatch(&mut view, "sel.extend", json!({"to": {"offset": 3}})).unwrap_err();
    assert_eq!(error["data"]["kind"], "sel.none", "{error}");
    // Clearing nothing is not an error.
    ok(&mut view, "sel.clear", json!({}));
}

#[test]
fn a_range_never_splits_a_character_or_a_cluster() {
    let doc = "x é日本 y\n👨\u{200d}👩\u{200d}👧 e\u{301}z\n";
    let (mut view, _tmp) = viewing_named(doc, "chars.txt");
    let e = doc.find('é').unwrap();
    // Inside the two bytes of `é`: the whole character.
    set(&mut view, e + 1, e + 1 + 1);
    assert_eq!(text(&mut view), "é");
    // Into the middle of a wide character's three bytes.
    let wide = doc.find('日').unwrap();
    set(&mut view, wide + 2, wide + 4);
    assert_eq!(text(&mut view), "日本");
    // A cluster is one character.
    let family = doc.find('👨').unwrap();
    set(&mut view, family + 4, family + 5);
    assert_eq!(text(&mut view), "👨\u{200d}👩\u{200d}👧");
    let combining = doc.find("e\u{301}").unwrap();
    set(&mut view, combining + 1, combining + 2);
    assert_eq!(text(&mut view), "e\u{301}");
    // The character under the free end is included, wide or not.
    ok(&mut view, "sel.clear", json!({}));
    ok(&mut view, "view.cursor", json!({"line": 1}));
    start(&mut view, "char");
    extend(&mut view, wide);
    assert_eq!(text(&mut view), "x é日");
    extend(&mut view, family + 8);
    assert_eq!(text(&mut view), "x é日本 y\n👨\u{200d}👩\u{200d}👧");
}

#[test]
fn the_text_is_the_source_slice_not_the_rendered_text() {
    let doc = "plain **bold** and `code` and [a link](https://example.com)\n";
    let (mut view, _tmp) = viewing(doc);
    let from = doc.find("**bold").unwrap();
    set(&mut view, from, from + "**bold** and `code`".len());
    assert_eq!(text(&mut view), "**bold** and `code`");
    let from = doc.find("[a link]").unwrap();
    set(&mut view, from, doc.len() - 1);
    assert_eq!(text(&mut view), "[a link](https://example.com)");
}

#[test]
fn a_selection_over_a_numbered_code_block_has_no_gutter_and_no_frame_in_its_text() {
    let doc = "before\n\n```\nl1\nl2\nl3\n```\n\nafter\n";
    let (mut view, _tmp) = viewing(doc);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.code_line_numbers"}),
    );
    let rows = ok(&mut view, "view.render", json!({}));
    assert!(
        rows["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r.as_str().unwrap().starts_with("│ 2 l2")),
        "the fixture shows its gutter: {rows}"
    );
    set(
        &mut view,
        doc.find("before").unwrap(),
        doc.find("after").unwrap(),
    );
    let got = text(&mut view);
    assert_eq!(got, "before\n\n```\nl1\nl2\nl3\n```\n\n");
    for shown in ["│", "┌", "└", " 1 ", " 2 "] {
        assert!(!got.contains(shown), "{shown} in {got:?}");
    }
    set(
        &mut view,
        doc.find("l1").unwrap(),
        doc.find("l3").unwrap() + 2,
    );
    assert_eq!(text(&mut view), "l1\nl2\nl3");
}

#[test]
fn shift_v_then_motions_gives_the_selection_the_dispatches_give() {
    let (mut keyed, _tmp) = viewing(WORDS);
    let fed = key(&mut keyed, "V");
    assert_eq!(fed["dispatched"][0]["command"], "sel.start mode=line");
    key(&mut keyed, "j");
    key(&mut keyed, "j");
    // `V` enters the cursor mode, where `j` is the row below (P48).
    let (mut dispatched, _tmp) = viewing(WORDS);
    start(&mut dispatched, "line");
    for _ in 0..2 {
        ok(
            &mut dispatched,
            "view.goto",
            json!({"target": "row", "direction": "next"}),
        );
    }
    assert_eq!(
        ok(&mut keyed, "view.cursor", json!({})),
        ok(&mut dispatched, "view.cursor", json!({}))
    );
    assert_eq!(
        ok(&mut keyed, "sel.get", json!({})),
        ok(&mut dispatched, "sel.get", json!({}))
    );
    assert_eq!(
        text(&mut keyed),
        "alpha beta gamma delta\n\nsecond line here\n"
    );
    // `v` is the cursor mode's entry (`cursor_mode_keys.rs`): it starts
    // no selection.
    let (mut entered, _tmp) = viewing(WORDS);
    let fed = key(&mut entered, "v");
    assert_eq!(fed["dispatched"][0]["command"], "view.column enabled=true");
    assert_eq!(
        dispatch(&mut entered, "sel.get", json!({})).unwrap_err()["code"],
        1002
    );
    // A count is the motions' own.
    let (mut lines, _tmp) = viewing(WORDS);
    key(&mut lines, "V");
    key(&mut lines, "2 j");
    assert_eq!(
        text(&mut lines),
        "alpha beta gamma delta\n\nsecond line here\n"
    );
}

#[test]
fn y_is_bound_only_while_a_selection_is_active_and_esc_ends_it() {
    let (mut view, _tmp) = viewing(WORDS);
    let fed = key(&mut view, "y");
    assert_eq!(
        fed["dispatched"],
        json!([]),
        "nothing selected, nothing bound"
    );
    // A selection outside the cursor mode, as the mouse makes it: `V`
    // enters the mode, which has its own keys (P48).
    let range = json!({"start": {"offset": 0}, "end": {"offset": 3}});
    ok(&mut view, "sel.set", json!({ "range": range }));
    let fed = key(&mut view, "y");
    assert_eq!(fed["dispatched"][0]["command"], "sel.yank target=selection");
    let fed = key(&mut view, "esc");
    assert_eq!(fed["dispatched"][0]["command"], "sel.clear");
    let error = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002);
    let fed = key(&mut view, "y");
    assert_eq!(
        fed["dispatched"],
        json!([]),
        "the context left with the selection"
    );
}

#[test]
fn a_jump_to_another_document_ends_the_selection_and_a_jump_within_it_does_not() {
    let tmp = dir();
    let other = tmp.path().join("other.md");
    std::fs::write(&other, "elsewhere\n").unwrap();
    let (mut view, _tmp) = viewing(WORDS);
    start(&mut view, "char");
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    ok(&mut view, "view.goto", json!({"target": "top"}));
    assert_eq!(text(&mut view), "a", "motions keep it");
    ok(
        &mut view,
        "doc.open",
        json!({"path": other.to_str().unwrap()}),
    );
    let error = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "sel.none", "{error}");
}

#[test]
fn a_new_revision_of_the_document_ends_the_selection() {
    let (mut view, _tmp) = viewing(WORDS);
    ok(&mut view, "help.open", json!({}));
    start(&mut view, "char");
    assert_eq!(text(&mut view).chars().count(), 1);
    ok(&mut view, "help.open", json!({"columns": 2}));
    let error = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "sel.none", "{error}");
}

#[test]
fn the_selection_commands_need_a_client_and_a_document() {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    let error = session
        .dispatch("sel.start", json!({"mode": "char"}))
        .unwrap_err();
    assert_eq!(serde_json::to_value(error).unwrap()["code"], 1006);
    let (mut empty, _tmp) = viewing(WORDS);
    ok(&mut empty, "doc.close", json!({}));
    let error = dispatch(&mut empty, "sel.start", json!({"mode": "char"})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
    assert_eq!(error["data"]["kind"], "sel.no_document", "{error}");
}

/// The first `rows` document rows: each cell `S` when drawn reversed,
/// `.` otherwise.
fn masks(view: &mut EventLoop, rows: usize) -> Vec<String> {
    (0..rows)
        .map(|y| {
            (0..40u16)
                .map(|x| {
                    let style = view
                        .front_end()
                        .style_at(x, u16::try_from(y + 1).unwrap())
                        .unwrap();
                    if style.reverse { 'S' } else { '.' }
                })
                .collect()
        })
        .collect()
}

fn mask(from: usize, to: usize) -> String {
    (0..40)
        .map(|x| if (from..to).contains(&x) { 'S' } else { '.' })
        .collect()
}

#[test]
fn the_selected_cells_are_drawn_in_the_selection_style_and_no_others() {
    let (mut view, _tmp) = viewing(WORDS);
    assert!(masks(&mut view, 5).iter().all(|row| !row.contains('S')));
    set(&mut view, at("beta"), at("beta") + 10);
    let shown = masks(&mut view, 5);
    assert_eq!(shown[0], mask(6, 16));
    assert!(shown[1..].iter().all(|row| !row.contains('S')), "{shown:?}");
    ok(&mut view, "sel.clear", json!({}));
    assert!(masks(&mut view, 5).iter().all(|row| !row.contains('S')));
}

#[test]
fn a_wide_character_is_selected_in_both_cells_and_markup_in_none() {
    let (mut view, _tmp) = viewing(WORDS);
    // `third é日本 end`: the cells of `é日本`.
    set(&mut view, at("é"), at(" end"));
    assert_eq!(masks(&mut view, 5)[4], mask(6, 11));
    let (mut markup, _tmp) = viewing("a **bold** b\n");
    set(&mut markup, 2, 10);
    assert_eq!(masks(&mut markup, 1)[0], mask(2, 6));
}

#[test]
fn a_line_selection_marks_whole_lines() {
    let (mut view, _tmp) = viewing(WORDS);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    start(&mut view, "line");
    let shown = masks(&mut view, 5);
    assert_eq!(shown[2], mask(0, 16));
    assert!(
        !shown[0].contains('S') && !shown[4].contains('S'),
        "{shown:?}"
    );
}

#[test]
fn a_wrapped_paragraph_is_marked_in_each_row_it_covers() {
    let doc = "aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll\n";
    let (mut view, _tmp) = viewing(doc);
    set(
        &mut view,
        doc.find("dddd").unwrap(),
        doc.find("jjjj").unwrap() + 2,
    );
    let shown = masks(&mut view, 2);
    let rendered = ok(&mut view, "view.render", json!({}));
    let lines: Vec<&str> = rendered["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect();
    let picked: Vec<String> = (0..2)
        .map(|y| {
            lines[y + 1]
                .chars()
                .zip(shown[y].chars())
                .filter(|(_, m)| *m == 'S')
                .map(|(c, _)| c)
                .collect()
        })
        .collect();
    assert_eq!(
        picked.join("").replace(' ', ""),
        "ddddeeeeffffgggghhhhiiiijj"
    );
    assert!(picked[0].len() > 1 && picked[1].len() > 1, "{picked:?}");
}

#[test]
fn the_marks_follow_a_line_scrolled_sideways_and_skip_a_gutter_and_a_frame() {
    let long = format!("{}XYZ{}", "a".repeat(30), "b".repeat(30));
    let doc = format!("```\n{long}\n```\n");
    let (mut view, _tmp) = viewing(&doc);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.code_line_numbers"}),
    );
    let from = doc.find("XYZ").unwrap();
    set(&mut view, from, from + 3);
    ok(&mut view, "view.hscroll", json!({"offset": 20}));
    let rows = ok(&mut view, "view.render", json!({}));
    let lines: Vec<String> = rows["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_owned())
        .collect();
    let row = lines.iter().position(|l| l.contains("XYZ")).unwrap();
    let shown = masks(&mut view, 4);
    let marked: String = lines[row]
        .chars()
        .zip(shown[row - 1].chars())
        .filter(|(_, m)| *m == 'S')
        .map(|(c, _)| c)
        .collect();
    assert_eq!(marked, "XYZ", "{lines:?} {shown:?}");
    for (y, mask) in shown.iter().enumerate() {
        if y != row - 1 {
            assert!(!mask.contains('S'), "row {y}: {mask}");
        }
    }
}

#[test]
fn a_position_by_line_and_column_reaches_the_end_of_its_line_and_no_further() {
    let (mut view, _tmp) = viewing(WORDS);
    let set = |view: &mut EventLoop, line: usize, col: usize| {
        dispatch(
            view,
            "sel.set",
            json!({"range": {"start": {"line": 3, "col": 1}, "end": {"line": line, "col": col}}}),
        )
    };
    set(&mut view, 3, 17).unwrap();
    assert_eq!(text(&mut view), "second line here");
    // The line's terminator is its last character: one column more.
    set(&mut view, 3, 18).unwrap();
    assert_eq!(text(&mut view), "second line here\n");
    let error = set(&mut view, 3, 19).unwrap_err();
    assert_eq!(error["data"]["kind"], "sel.bad_position", "{error}");
    // The text ends with a line end, so there is an empty sixth line
    // and no seventh.
    set(&mut view, 6, 1).unwrap();
    let error = set(&mut view, 7, 1).unwrap_err();
    assert_eq!(error["data"]["kind"], "sel.bad_position", "{error}");
}
