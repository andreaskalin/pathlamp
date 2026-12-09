//! `sel.yank` on the virtual client, and the sanitised text of `sel.get`.
//!
//! `clip.copy` lives in the `codeless` binary crate, so these sessions
//! register a stand-in under the same name that records the `text` it is
//! given (and refuses above the real cap with 1003 `clip.too_large`).
//! What was handed to `clip.copy` is what that stand-in recorded. The
//! black-box tests of `crates/codeless/tests/yank.rs` observe it with the
//! real `clip.copy` and a `command:` policy.
//!
//! What may leave a document for a clipboard is what `doc.text` returns
//! for the range: the expectations here are `doc.text`'s own output.

use std::cell::RefCell;
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The cap of one `clip.copy`, as the real command has it.
const CAP: usize = 74_994;
const UNKNOWN_METHOD: i64 = -32601;

thread_local! {
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
    #[serde(default)]
    #[allow(dead_code)]
    truncate: bool,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
    truncated: bool,
}

/// A stand-in for the `clip.copy` of the `codeless` crate.
fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| {
            if params.text.len() > CAP {
                return Err(Error::not_permitted(
                    "clip.too_large",
                    "the text is more than one copy takes",
                ));
            }
            COPIED.with(|copied| copied.borrow_mut().push(params.text.clone()));
            Ok(Sent {
                bytes: params.text.len(),
                truncated: false,
            })
        },
    )
}

fn copied() -> Vec<String> {
    COPIED.with(|copied| copied.borrow().clone())
}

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
        .prefix("codeless-tui-yank-")
        .tempdir()
        .unwrap()
}

fn viewing_at(path: &std::path::Path, width: u16) -> EventLoop {
    COPIED.with(|copied| copied.borrow_mut().clear());
    let session = Session::with_extensions(&[codeless_tui::register, stand_in_clip_copy]);
    let size = Size { width, height: 12 };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn viewing_named(text: &str, name: &str) -> (EventLoop, tempfile::TempDir) {
    viewing_named_in(text, name, 60)
}

/// A viewer wide enough for the status line to hold a message beside the
/// long temporary path.
fn viewing_wide(text: &str, name: &str) -> (EventLoop, tempfile::TempDir) {
    viewing_named_in(text, name, 200)
}

fn viewing_named_in(text: &str, name: &str, width: u16) -> (EventLoop, tempfile::TempDir) {
    let tmp = dir();
    let path = tmp.path().join(name);
    std::fs::write(&path, text).unwrap();
    (viewing_at(&path, width), tmp)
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

fn set(view: &mut EventLoop, start: usize, end: usize) {
    ok(
        view,
        "sel.set",
        json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
    );
}

fn yank(view: &mut EventLoop, target: &str) -> Result<Value, Value> {
    dispatch(view, "sel.yank", json!({"target": target}))
}

fn sel_text(view: &mut EventLoop) -> String {
    ok(view, "sel.get", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn path_of(view: &mut EventLoop) -> String {
    ok(view, "session.info", json!({}))["location"]["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// What `doc.text` returns for the byte range of the open document.
fn doc_text(view: &mut EventLoop, start: usize, end: usize) -> String {
    let path = path_of(view);
    ok(
        view,
        "doc.text",
        json!({"path": path, "range": {"start": {"offset": start}, "end": {"offset": end}}}),
    )["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The offsets `sel.get` reports.
fn offsets(view: &mut EventLoop) -> (usize, usize) {
    let got = ok(view, "sel.get", json!({}));
    (
        usize::try_from(got["range"]["start"]["offset"].as_u64().unwrap()).unwrap(),
        usize::try_from(got["range"]["end"]["offset"].as_u64().unwrap()).unwrap(),
    )
}

fn status(view: &mut EventLoop) -> String {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines.last().unwrap().clone()
}

/// The first character a clipboard must not receive: a C0 control other
/// than tab and line feed (a carriage return only as part of a CRLF), DEL,
/// a C1 control, a bidi embedding, override or isolate.
fn forbidden(text: &str) -> Option<char> {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().find_map(|(i, &c)| {
        let bad = match c {
            '\t' | '\n' => false,
            '\r' => chars.get(i + 1) != Some(&'\n'),
            '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' => true,
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => true,
            _ => false,
        };
        bad.then_some(c)
    })
}

fn assert_clean(text: &str, what: &str) {
    assert_eq!(forbidden(text), None, "{what}: {text:?}");
}

fn assert_one_line(text: &str, what: &str) {
    assert!(
        !text.contains('\n') && !text.contains('\r'),
        "{what} must be one line: {text:?}"
    );
}

/// Either the yank was refused with an error of its own, or what it
/// handed over satisfies `check`. An unknown method is neither.
fn refused_or(result: Result<Value, Value>, check: impl FnOnce(&[String])) {
    match result {
        Err(error) => {
            assert_ne!(error["code"], UNKNOWN_METHOD, "sel.yank is not a command");
            assert!(copied().is_empty(), "a refused yank copied {:?}", copied());
        }
        Ok(_) => check(&copied()),
    }
}

const WORDS: &str = "alpha beta gamma delta\n\nsecond line here\n\nthird é日本 end\n";

// Acceptance criterion 1: the selection.

#[test]
fn yanking_the_selection_hands_clip_copy_exactly_the_three_selected_words() {
    let (mut view, _tmp) = viewing(WORDS);
    set(&mut view, 0, 16);
    assert_eq!(sel_text(&mut view), "alpha beta gamma");
    yank(&mut view, "selection").unwrap();
    assert_eq!(copied(), ["alpha beta gamma"]);
}

#[test]
fn sel_yank_returns_the_bytes_sent_as_clip_copy_reports_them() {
    let (mut view, _tmp) = viewing(WORDS);
    set(&mut view, 0, 16);
    let sent = yank(&mut view, "selection").unwrap();
    assert_eq!(sent, json!({"bytes": 16, "truncated": false}));
}

#[test]
fn a_multi_line_selection_keeps_its_line_ends_and_tabs_exactly() {
    let text = "one\ttwo\nthree\r\nfour\n";
    let (mut view, _tmp) = viewing_named(text, "doc.txt");
    set(&mut view, 0, text.len());
    yank(&mut view, "selection").unwrap();
    assert_eq!(copied(), [text]);
}

// Acceptance criterion 2: the line.

const CODE: &str = "Plain line here.\n\n```rust\nfn main() {}\nlet x = 1;\n```\n";

fn numbered(text: &str, name: &str) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = viewing_named(text, name);
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.line_numbers"}),
    );
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.code_line_numbers"}),
    );
    (view, tmp)
}

#[test]
fn yanking_the_line_of_a_numbered_code_block_hands_over_the_code_with_no_numbers_or_frame() {
    let (mut view, _tmp) = numbered(CODE, "code.md");
    ok(&mut view, "view.cursor", json!({"line": 5}));
    let lines: Vec<String> =
        serde_json::from_value(ok(&mut view, "view.render", json!({}))["lines"].clone()).unwrap();
    let row = lines.iter().find(|r| r.contains("let x = 1;")).unwrap();
    assert!(
        row.find("let x = 1;").unwrap() > 0 && row.chars().any(|c| c.is_ascii_digit()),
        "the fixture must draw a number in the gutter: {row:?}"
    );
    yank(&mut view, "line").unwrap();
    assert_eq!(copied(), ["let x = 1;"]);
}

#[test]
fn yanking_a_plain_line_with_line_numbers_on_hands_over_its_text_and_no_selection_is_needed() {
    let (mut view, _tmp) = numbered(CODE, "code.md");
    ok(&mut view, "view.cursor", json!({"line": 1}));
    assert_eq!(
        dispatch(&mut view, "sel.get", json!({})).unwrap_err()["code"],
        1002
    );
    yank(&mut view, "line").unwrap();
    assert_eq!(copied(), ["Plain line here."]);
}

#[test]
fn shift_y_yanks_the_cursor_line_in_the_vi_profile() {
    let (mut view, _tmp) = viewing(WORDS);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    let fed = key(&mut view, "Y");
    assert_eq!(fed["dispatched"][0]["command"], "sel.yank target=line");
    assert_eq!(copied(), ["second line here"]);
}

// Acceptance criterion 3: the link.

/// A directory with `start.md` holding `text`, `a.md`, and `src.rs`;
/// the viewer is on `start.md`.
fn linking(text: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = dir();
    std::fs::write(tmp.path().join("a.md"), "# a\n").unwrap();
    std::fs::write(tmp.path().join("src.rs"), "a\nb\nc d\n").unwrap();
    let start = tmp.path().join("start.md");
    std::fs::write(&start, text).unwrap();
    (viewing_at(&start, 60), tmp)
}

fn focus_first_link(view: &mut EventLoop) {
    ok(
        view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
}

#[test]
fn yanking_a_focused_file_link_hands_over_the_path_nav_resolves_not_the_display_text() {
    let (mut view, _tmp) = linking("[the display words](a.md)\n");
    focus_first_link(&mut view);
    yank(&mut view, "link").unwrap();
    let handed = copied();
    assert_eq!(handed.len(), 1, "{handed:?}");
    let followed = ok(&mut view, "view.follow", json!({}));
    let path = followed["location"]["path"].as_str().unwrap();
    assert_eq!(handed[0], path);
    assert!(handed[0].ends_with("a.md") && !handed[0].contains("display"));
}

#[test]
fn a_link_that_carries_a_line_is_handed_over_as_path_colon_line() {
    let (mut view, _tmp) = linking("[the code](src.rs:3)\n");
    focus_first_link(&mut view);
    yank(&mut view, "link").unwrap();
    let handed = copied();
    assert_eq!(handed.len(), 1, "{handed:?}");
    let followed = ok(&mut view, "view.follow", json!({}));
    let path = followed["location"]["path"].as_str().unwrap();
    assert_eq!(followed["location"]["pos"]["line"], 3);
    assert_eq!(handed[0], format!("{path}:3"));
}

#[test]
fn a_link_with_no_line_is_handed_over_as_the_path_alone() {
    let (mut view, _tmp) = linking("[a](a.md)\n");
    focus_first_link(&mut view);
    yank(&mut view, "link").unwrap();
    assert!(!copied()[0].ends_with(":1"), "{:?}", copied());
}

#[test]
fn yanking_an_external_link_hands_over_the_url_itself() {
    let (mut view, _tmp) = linking("[the site](https://example.org/x?a=1)\n");
    focus_first_link(&mut view);
    yank(&mut view, "link").unwrap();
    assert_eq!(copied(), ["https://example.org/x?a=1"]);
}

#[test]
fn yanking_a_link_with_none_focused_is_1002_and_copies_nothing() {
    let (mut view, _tmp) = linking("[a](a.md)\n");
    let error = yank(&mut view, "link").unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
    assert!(copied().is_empty());
}

// Acceptance criterion 4: the location.

#[test]
fn yanking_the_location_hands_over_path_colon_line_of_the_document_and_cursor() {
    let (mut view, _tmp) = viewing(WORDS);
    let path = path_of(&mut view);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    yank(&mut view, "location").unwrap();
    assert_eq!(copied(), [format!("{path}:3")]);
}

#[test]
fn g_y_yanks_the_location_in_the_vi_profile() {
    let (mut view, _tmp) = viewing(WORDS);
    let path = path_of(&mut view);
    ok(&mut view, "view.cursor", json!({"line": 5}));
    let fed = key(&mut view, "g y");
    assert_eq!(fed["dispatched"][0]["command"], "sel.yank target=location");
    assert_eq!(copied(), [format!("{path}:5")]);
}

// Acceptance criterion 5: no selection.

#[test]
fn yanking_the_selection_with_none_is_1002_and_copies_nothing() {
    let (mut view, _tmp) = viewing(WORDS);
    let error = yank(&mut view, "selection").unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
    assert!(
        copied().is_empty(),
        "not even an empty string: {:?}",
        copied()
    );
}

// Acceptance criterion 7: the selection ends.

#[test]
fn after_yanking_the_selection_none_is_active() {
    let (mut view, _tmp) = viewing(WORDS);
    set(&mut view, 0, 16);
    yank(&mut view, "selection").unwrap();
    assert_eq!(
        dispatch(&mut view, "sel.get", json!({})).unwrap_err()["code"],
        1002
    );
}

#[test]
fn after_shift_v_and_y_the_select_context_is_gone_and_j_moves_without_a_selection() {
    let (mut view, _tmp) = viewing(WORDS);
    key(&mut view, "V");
    key(&mut view, "j");
    let wanted = sel_text(&mut view);
    let fed = key(&mut view, "y");
    assert_eq!(fed["dispatched"][0]["command"], "sel.yank target=selection");
    assert_eq!(copied(), [wanted]);
    let before = ok(&mut view, "view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap();
    key(&mut view, "j");
    let after = ok(&mut view, "view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap();
    assert!(after > before, "j moves the cursor: {before} -> {after}");
    assert_eq!(
        dispatch(&mut view, "sel.get", json!({})).unwrap_err()["code"],
        1002
    );
}

#[test]
fn a_line_yank_leaves_an_active_selection_as_it_is() {
    let (mut view, _tmp) = viewing(WORDS);
    set(&mut view, 0, 16);
    yank(&mut view, "line").unwrap();
    assert_eq!(sel_text(&mut view), "alpha beta gamma");
}

// The message line.

#[test]
fn a_yank_says_how_many_bytes_were_copied_in_the_message_line() {
    let line = "a".repeat(123);
    let (mut view, _tmp) = viewing_wide(&format!("{line}\n"), "doc.txt");
    set(&mut view, 0, 123);
    assert!(!status(&mut view).contains("copied"));
    key(&mut view, "y");
    assert_eq!(copied(), [line]);
    assert!(status(&mut view).contains("123"), "{:?}", status(&mut view));
}

// The size cap.

#[test]
fn a_selection_above_the_cap_is_clip_copys_refusal_unchanged_and_stays_active() {
    let big = "a".repeat(CAP + 6);
    let (mut view, _tmp) = viewing_named(&format!("{big}\n"), "big.txt");
    set(&mut view, 0, CAP + 6);
    let error = yank(&mut view, "selection").unwrap_err();
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "clip.too_large");
    assert!(copied().is_empty());
    assert_eq!(
        offsets(&mut view),
        (0, CAP + 6),
        "nothing was copied: the selection stays"
    );
}

#[test]
fn the_message_line_shows_the_refusal_of_a_yank_that_is_too_large() {
    let big = "a".repeat(CAP + 6);
    let (mut view, _tmp) = viewing_wide(&format!("{big}\n"), "big.txt");
    set(&mut view, 0, CAP + 6);
    let fed = key(&mut view, "y");
    assert_eq!(fed["dispatched"][0]["command"], "sel.yank target=selection");
    let message = "the text is more than one copy takes";
    assert!(
        status(&mut view).contains(message),
        "{:?}",
        status(&mut view)
    );
    offsets(&mut view);
}

// Acceptance criterion 6: sanitising.

/// ESC, BEL, a C1 control, DEL and a bidi override, a tab and three kinds
/// of line end, on lines of their own.
const HOSTILE: &str = "red \u{1b}[31mbold\u{7} c1\u{9b}x del\u{7f} bidi\u{202e}end\tafter\nsecond\r\nthird \u{2066}iso\n";

#[test]
fn sel_get_returns_what_doc_text_returns_for_the_range() {
    let (mut view, _tmp) = viewing_named(HOSTILE, "hostile.txt");
    set(&mut view, 0, HOSTILE.len());
    let (start, end) = offsets(&mut view);
    let text = sel_text(&mut view);
    assert_eq!(text, doc_text(&mut view, start, end));
    assert_clean(&text, "sel.get");
    assert!(text.contains('\t') && text.contains("\r\n"), "{text:?}");
}

#[test]
fn sel_get_of_part_of_the_hostile_line_is_sanitised_too() {
    let (mut view, _tmp) = viewing_named(HOSTILE, "hostile.txt");
    let from = HOSTILE.find('\u{1b}').unwrap();
    let to = HOSTILE.find("end").unwrap();
    set(&mut view, from, to);
    let (start, end) = offsets(&mut view);
    let text = sel_text(&mut view);
    assert_eq!(text, doc_text(&mut view, start, end));
    assert_clean(&text, "sel.get");
}

#[test]
fn yanking_a_hostile_selection_hands_over_doc_texts_text() {
    let (mut view, _tmp) = viewing_named(HOSTILE, "hostile.txt");
    set(&mut view, 0, HOSTILE.len());
    let (start, end) = offsets(&mut view);
    let wanted = doc_text(&mut view, start, end);
    yank(&mut view, "selection").unwrap();
    assert_eq!(copied(), std::slice::from_ref(&wanted));
    assert_clean(&wanted, "doc.text");
    assert_eq!(forbidden(&copied()[0]), None);
}

#[test]
fn yanking_a_hostile_line_hands_over_doc_texts_text_of_that_line() {
    let (mut view, _tmp) = viewing_named(HOSTILE, "hostile.txt");
    ok(&mut view, "view.cursor", json!({"line": 1}));
    yank(&mut view, "line").unwrap();
    let first = HOSTILE.find('\n').unwrap();
    let wanted = doc_text(&mut view, 0, first);
    assert_eq!(copied(), [wanted]);
    assert_clean(&copied()[0], "target=line");
}

#[test]
fn a_hostile_link_target_is_refused_or_handed_over_clean_and_on_one_line() {
    let hostile = "https://example.org/\u{1b}[31m\u{7}\u{9b}\u{7f}\u{202e}\u{2066}end";
    let (mut view, _tmp) = linking(&format!("[x](<{hostile}>)\n"));
    let _ = dispatch(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    refused_or(yank(&mut view, "link"), |handed| {
        assert_eq!(handed.len(), 1);
        assert_clean(&handed[0], "target=link");
        assert_one_line(&handed[0], "target=link");
    });
}

#[test]
fn a_control_character_in_a_link_to_a_file_is_not_handed_over() {
    let (mut view, _tmp) = linking("[x](<a\u{1b}[31m\u{7}b\u{202e}.md>)\n");
    let _ = dispatch(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    refused_or(yank(&mut view, "link"), |handed| {
        assert_eq!(handed.len(), 1);
        assert_clean(&handed[0], "target=link");
        assert_one_line(&handed[0], "target=link");
    });
}

#[test]
fn a_file_name_with_controls_and_a_newline_is_not_handed_over_by_the_location() {
    let name = "we\u{1b}[31mird\u{7}\nna\u{202e}me\u{9b}.txt";
    let (mut view, _tmp) = viewing_named("one\ntwo\n", name);
    refused_or(yank(&mut view, "location"), |handed| {
        assert_eq!(handed.len(), 1);
        assert_clean(&handed[0], "target=location");
        assert_one_line(&handed[0], "target=location");
        assert!(handed[0].ends_with(":1"), "{:?}", handed[0]);
    });
}

#[test]
fn every_target_hands_over_clean_text_from_a_document_with_a_hostile_name() {
    let name = "x\u{1b}y\u{7}\u{9b}\u{7f}\u{202e}z.txt";
    let (mut view, _tmp) = viewing_named(HOSTILE, name);
    ok(&mut view, "view.cursor", json!({"line": 1}));
    set(&mut view, 0, HOSTILE.len());
    for target in ["selection", "line", "location"] {
        COPIED.with(|c| c.borrow_mut().clear());
        refused_or(yank(&mut view, target), |handed| {
            assert_eq!(handed.len(), 1);
            assert_clean(&handed[0], target);
            if target == "location" {
                assert_one_line(&handed[0], target);
            }
        });
        if dispatch(&mut view, "sel.get", json!({})).is_err() {
            set(&mut view, 0, HOSTILE.len());
        }
    }
}

// Tag characters (U+E0000-U+E007F) are invisible and must not be copied.

/// The yank was refused as 1003 `sel.unsafe_text`, the message names the
/// code point and not the character, and nothing was copied.
fn assert_refused_naming(result: Result<Value, Value>, code_point: &str, hidden: char) {
    let error = result.expect_err("a yank of a tag character must be refused");
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "sel.unsafe_text", "{error}");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains(code_point), "{message:?}");
    assert!(!message.contains(hidden), "{message:?}");
    assert!(copied().is_empty(), "a refused yank copied {:?}", copied());
}

#[test]
fn a_link_target_holding_a_tag_character_is_refused_naming_its_code_point() {
    let (mut view, _tmp) = linking("[x](https://example.org/a\u{e0041}b)\n");
    focus_first_link(&mut view);
    assert_refused_naming(yank(&mut view, "link"), "U+E0041", '\u{e0041}');
}

#[test]
fn a_location_with_a_tag_character_in_the_file_name_is_refused() {
    let (mut view, _tmp) = viewing_named("one\ntwo\n", "na\u{e0041}me.txt");
    assert_refused_naming(yank(&mut view, "location"), "U+E0041", '\u{e0041}');
}

#[test]
fn a_multi_line_selection_with_tab_lf_crlf_and_a_bidi_mark_still_copies() {
    let text = "one\ttwo\nthree\r\nfour \u{200e} five\n";
    let (mut view, _tmp) = viewing_named(text, "marks.txt");
    set(&mut view, 0, text.len());
    yank(&mut view, "selection").unwrap();
    assert_eq!(copied(), [text]);
}

// Key bindings: the emacs profile.

#[test]
fn in_the_emacs_profile_alt_w_yanks_the_selection_and_shift_y_the_line() {
    let (mut view, _tmp) = viewing(WORDS);
    ok(&mut view, "keys.profile", json!({"name": "emacs"}));
    set(&mut view, 0, 16);
    let fed = key(&mut view, "alt-w");
    assert_eq!(fed["dispatched"][0]["command"], "sel.yank target=selection");
    assert_eq!(copied(), ["alpha beta gamma"]);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    key(&mut view, "Y");
    assert_eq!(copied()[1], "second line here");
}

// Property: what `sel.get` and `sel.yank` hand over is `doc.text`'s.

fn piece() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "a",
        "bc",
        "é",
        "日",
        " ",
        "\n",
        "\r\n",
        "\t",
        "\u{1b}[31m",
        "\u{1b}",
        "\u{7}",
        "\u{8}",
        "\u{9b}",
        "\u{85}",
        "\u{7f}",
        "\u{202e}",
        "\u{202a}",
        "\u{2066}",
        "\u{2069}",
        "e\u{301}",
    ])
}

fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(piece(), 1..30).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn sel_get_and_sel_yank_equal_doc_text_of_the_range_and_hold_no_forbidden_character(
        doc in text(),
        a in 0usize..200,
        b in 0usize..200,
    ) {
        let (a, b) = (a % (doc.len() + 1), b % (doc.len() + 1));
        prop_assume!(a != b);
        let (mut view, _tmp) = viewing_named(&doc, "doc.txt");
        set(&mut view, a, b);
        let (start, end) = offsets(&mut view);
        let got = sel_text(&mut view);
        let wanted = doc_text(&mut view, start, end);
        prop_assert_eq!(&got, &wanted);
        prop_assert_eq!(forbidden(&got), None, "{:?}", got);
        yank(&mut view, "selection").unwrap();
        prop_assert_eq!(copied(), vec![wanted]);
    }
}
