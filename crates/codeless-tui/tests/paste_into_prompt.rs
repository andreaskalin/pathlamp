//! A terminal paste on the virtual client (release 2,
//! paste-into-prompt): the paste event is made by `input::event` from
//! crossterm's `Event::Paste`, as the input thread makes it, and sent
//! to the loop. With a prompt open (`/`, `:`, the file finder `g f`)
//! it is inserted into the prompt, line breaks as spaces and control
//! characters removed, at most 64 KiB, the status line saying when it
//! was cut. With no prompt open it changes nothing.
//!
//! The viewer is 40 columns by 7 rows: the breadcrumbs bar, 5 rows of
//! document and the status line.

use std::path::PathBuf;
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::input::Input;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, PromptState, Size, Viewing, input};
use crossterm::event::Event as TermEvent;
use serde_json::{Value, json};

// The decoder keeps as much of a paste as a prompt takes.
const _: () = assert!(codeless_term::input::PASTE_LIMIT == codeless_text::PASTE_LIMIT);

const SIZE: Size = Size {
    width: 40,
    height: 7,
};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// Paragraphs 1 to 30; `mark here` replaces paragraph 8. No row of it
/// holds the word `cut`.
fn text() -> String {
    let mut text = String::new();
    for n in 1..=30 {
        match n {
            8 => text.push_str("mark here\n\n"),
            _ => text.push_str(&format!("paragraph {n}\n\n")),
        }
    }
    text
}

/// A viewer on a markdown document in a project of its own (a `.git`
/// directory, so the file finder has a root), and the bus's
/// `search.finished` events.
fn viewing() -> (EventLoop, Receiver, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-tui-paste-into-prompt-")
        .tempdir()
        .unwrap();
    let root: PathBuf = std::fs::canonicalize(tmp.path()).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("docs/command-api.md"), "# Commands\n").unwrap();
    let path = root.join("start.md");
    std::fs::write(&path, text()).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("search.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, finished, tmp)
}

type Receiver = mpsc::Receiver<Published>;

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

fn key(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

/// Pastes `text` as the terminal does: the event the input thread
/// makes of crossterm's paste, if it makes one, sent to the loop. The
/// next command's turns take it, in order.
fn paste(view: &mut EventLoop, text: &str) {
    if let Some(event) = input::event(TermEvent::Paste(text.to_owned())) {
        view.sender().send(event).unwrap();
    }
    // Every event sent before it is handled by the time this answers.
    ok(view, "view.info", json!({}));
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The last row of the screen, without the blank column the status
/// line starts with.
fn last_row(view: &mut EventLoop) -> String {
    screen(view).pop().unwrap().trim_start().to_owned()
}

fn prompt_text(view: &mut EventLoop) -> String {
    view.session_mut()
        .state_mut::<PromptState>()
        .unwrap()
        .text()
        .to_owned()
}

fn top(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["top"].as_u64().unwrap()
}

/// Turns the loop until a `search.finished` has been published, then
/// once more so that the client has taken it.
fn wait_finished(view: &mut EventLoop, finished: &Receiver) {
    while finished.try_recv().is_err() {
        view.turn().unwrap();
    }
    ok(view, "view.info", json!({}));
}

#[test]
fn a_paste_with_the_search_prompt_open_is_typed_into_it_and_searches() {
    let (mut view, _finished, _tmp) = viewing();
    key(&mut view, "/");
    assert_eq!(top(&mut view), 0);
    paste(&mut view, "mark here");
    assert_eq!(prompt_text(&mut view), "mark here");
    let last = last_row(&mut view);
    assert!(last.starts_with("/mark here"), "{last:?}");
    assert!(top(&mut view) > 0, "the search moved to `mark here`");
    key(&mut view, "enter");
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(info["cursor"], 15, "{info}");
    assert!(!last_row(&mut view).starts_with('/'));
}

#[test]
fn line_breaks_in_a_paste_become_spaces() {
    let (mut view, _finished, _tmp) = viewing();
    key(&mut view, "/");
    paste(&mut view, "one\r\ntwo\nthree\rfour");
    assert_eq!(prompt_text(&mut view), "one two three four");
    let last = last_row(&mut view);
    assert!(last.starts_with("/one two three four"), "{last:?}");
}

#[test]
fn control_characters_in_a_paste_are_not_inserted() {
    let (mut view, _finished, _tmp) = viewing();
    key(&mut view, "/");
    paste(&mut view, "mark\x1b[2J\x07\x00\u{9b}\u{202e} here");
    assert_eq!(prompt_text(&mut view), "mark[2J here");
    let rows = screen(&mut view);
    let last = rows.last().unwrap().trim_start();
    assert!(last.starts_with("/mark[2J here"), "{last:?}");
    assert!(
        !rows
            .iter()
            .any(|row| row.contains("^[") || row.contains('\u{fffd}')),
        "{rows:#?}"
    );
}

#[test]
fn a_paste_over_64_kib_inserts_the_first_64_kib_and_says_it_was_cut() {
    let (mut view, _finished, _tmp) = viewing();
    key(&mut view, "/");
    // 80 000 bytes of two-byte characters, after one byte: the 64 KiB
    // limit falls inside a character, which goes whole.
    paste(&mut view, &format!("a{}", "é".repeat(40_000)));
    let text = prompt_text(&mut view);
    assert_eq!(text.len(), 65_535);
    assert!(
        text == format!("a{}", "é".repeat(32_767)),
        "{} bytes",
        text.len()
    );
    let rows = screen(&mut view);
    assert!(rows.iter().any(|row| row.contains("cut")), "{rows:#?}");
}

#[test]
fn a_paste_of_64_kib_or_less_says_nothing_about_a_cut() {
    let (mut view, _finished, _tmp) = viewing();
    key(&mut view, "/");
    paste(&mut view, &"é".repeat(32_768));
    let text = prompt_text(&mut view);
    assert!(text == "é".repeat(32_768), "{} bytes", text.len());
    let rows = screen(&mut view);
    assert!(!rows.iter().any(|row| row.contains("cut")), "{rows:#?}");
}

#[test]
fn a_paste_with_no_prompt_open_changes_nothing() {
    let (mut view, _finished, _tmp) = viewing();
    let rows = screen(&mut view);
    let info = ok(&mut view, "view.info", json!({}));
    let history = ok(&mut view, "nav.history", json!({}));
    // Keys if typed: `G` to the bottom, `/` a search, `q` quits.
    paste(&mut view, "G/mark\nq");
    assert_eq!(screen(&mut view), rows);
    assert_eq!(ok(&mut view, "view.info", json!({})), info);
    assert_eq!(ok(&mut view, "nav.history", json!({})), history);
    assert_eq!(prompt_text(&mut view), "");
    // No prompt was opened by it.
    assert_eq!(
        dispatch(&mut view, "prompt.abort", json!({})).unwrap_err()["code"],
        1002
    );
}

#[test]
fn a_paste_into_the_command_prompt_is_run_by_enter() {
    let (mut view, _finished, _tmp) = viewing();
    key(&mut view, ":");
    paste(&mut view, "view.goto\ntarget=bottom");
    assert_eq!(prompt_text(&mut view), "view.goto target=bottom");
    let last = last_row(&mut view);
    assert!(last.starts_with(":view.goto target=bottom"), "{last:?}");
    assert_eq!(top(&mut view), 0);
    key(&mut view, "enter");
    assert!(top(&mut view) > 0, "the pasted command ran");
}

#[test]
fn a_paste_into_the_file_finder_narrows_its_list() {
    let (mut view, finished, _tmp) = viewing();
    key(&mut view, "g f");
    wait_finished(&mut view, &finished);
    paste(&mut view, "command\x1b");
    assert_eq!(prompt_text(&mut view), "command");
    let rows = screen(&mut view);
    let last = rows.last().unwrap().trim_start();
    assert!(last.starts_with(">command"), "{last:?}");
    assert!(
        rows.iter().any(|row| row.contains("docs/command-api.md")),
        "{rows:#?}"
    );
}

/// Release 2, paste-too-long-said: a paste the decoder cut (one longer
/// than 64 KiB), read from the terminal as the input thread reads it
/// and sent to the loop, inserts what the decoder kept and says it was
/// cut, though that is not over the prompt's own limit.
#[test]
fn a_paste_the_decoder_cut_inserts_what_it_kept_and_says_it_was_cut() {
    let (mut view, _finished, _tmp) = viewing();
    key(&mut view, "/");
    let kept = "é".repeat(32_768);
    assert_eq!(kept.len(), codeless_text::PASTE_LIMIT);
    let event = input::loop_event(Input::PasteCut(kept.clone())).expect("a cut paste is an event");
    view.sender().send(event).unwrap();
    ok(&mut view, "view.info", json!({}));
    let text = prompt_text(&mut view);
    assert!(text == kept, "{} bytes", text.len());
    let rows = screen(&mut view);
    assert!(rows.iter().any(|row| row.contains("cut")), "{rows:#?}");
}
