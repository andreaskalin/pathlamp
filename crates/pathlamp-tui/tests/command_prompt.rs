//! The command prompt on the virtual client: `prompt.open`,
//! `prompt.accept` and `prompt.abort`, by command and by key.
//!
//! The viewer is 40 columns by 7 rows: the breadcrumbs bar, 5 rows of
//! document and the status line.

use std::path::PathBuf;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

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

/// A directory with `start.md` holding `text`, and `a.md` and `b.md`;
/// returns the path of `start.md`.
fn files(text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-prompt-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    for name in ["a", "b"] {
        std::fs::write(dir.join(format!("{name}.md")), long(name)).unwrap();
    }
    let start = dir.join("start.md");
    std::fs::write(&start, text).unwrap();
    (tmp, start)
}

/// A document of 30 paragraphs under the heading `name`.
fn long(name: &str) -> String {
    let mut text = format!("# {name}\n\n");
    for n in 1..=30 {
        text.push_str(&format!("{name} paragraph {n}\n\n"));
    }
    text
}

/// `start.md`, which links to `a.md`, with the first document of the
/// history behind it once the link is followed.
fn viewing() -> (EventLoop, tempfile::TempDir) {
    let mut text = String::from("[a](a.md)\n\n");
    for n in 1..=30 {
        text.push_str(&format!("paragraph {n}\n\n"));
    }
    let (tmp, path) = files(&text);
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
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

fn current(view: &mut EventLoop) -> String {
    let info = ok(view, "doc.info", json!({}));
    let path = info["path"].as_str().unwrap();
    path.rsplit('/').next().unwrap().to_owned()
}

fn insert(view: &mut EventLoop, text: &str) -> Value {
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    )
}

fn key(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({"keys": keys}));
}

/// The rows of the screen, without the blank column each of the
/// status line's rows starts with.
fn screen(view: &mut EventLoop) -> Vec<String> {
    let lines = ok(view, "view.render", json!({}))["lines"].clone();
    let rows: Vec<String> = serde_json::from_value(lines).unwrap();
    rows.iter().map(|row| row.trim_start().to_owned()).collect()
}

/// The viewer after following the link, so `nav.back` has somewhere to go.
fn followed() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = viewing();
    ok(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(current(&mut view), "a.md");
    (view, tmp)
}

#[test]
fn accepting_a_typed_command_runs_it() {
    let (mut view, _tmp) = followed();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    insert(&mut view, "nav.back");
    ok(&mut view, "prompt.accept", json!({}));
    assert_eq!(current(&mut view), "start.md");
}

#[test]
fn an_unknown_method_is_a_message_and_the_prompt_stays_open_with_its_text() {
    let (mut view, _tmp) = followed();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    insert(&mut view, "no.such");
    let error = dispatch(&mut view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["code"], -32601);
    // Still open: the line goes on from where it was.
    let line = insert(&mut view, "x");
    assert_eq!(line["text"], "no.suchx");
    assert_eq!(current(&mut view), "a.md");
}

#[test]
fn a_parse_error_keeps_the_prompt_open_with_its_text() {
    let (mut view, _tmp) = followed();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    insert(&mut view, "nav.back count=\"");
    assert!(dispatch(&mut view, "prompt.accept", json!({})).is_err());
    let line = insert(&mut view, "x");
    assert_eq!(line["text"], "nav.back count=\"x");
    assert_eq!(current(&mut view), "a.md");
}

#[test]
fn accepting_closes_the_prompt() {
    let (mut view, _tmp) = followed();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    insert(&mut view, "view.info");
    ok(&mut view, "prompt.accept", json!({}));
    assert!(dispatch(&mut view, "prompt.accept", json!({})).is_err());
}

#[test]
fn accepting_when_no_prompt_is_open_is_nothing_to_do() {
    let (mut view, _tmp) = viewing();
    let error = dispatch(&mut view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002);
    let error = dispatch(&mut view, "prompt.abort", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002);
}

#[test]
fn abort_restores_the_view_recorded_when_the_prompt_opened() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 6, "unit": "line"}),
    );
    let before = ok(&mut view, "view.info", json!({}));
    assert!(before["top"].as_u64().unwrap() > 0);
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 9, "unit": "line"}),
    );
    assert_ne!(ok(&mut view, "view.info", json!({})), before);
    ok(&mut view, "prompt.abort", json!({}));
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
}

#[test]
fn abort_restores_the_location_when_the_document_changed() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 4, "unit": "line"}),
    );
    let before = ok(&mut view, "view.info", json!({}));
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    let b = view_dir(&mut view).join("b.md");
    ok(&mut view, "nav.goto", json!({ "path": b }));
    assert_eq!(current(&mut view), "b.md");
    ok(&mut view, "prompt.abort", json!({}));
    assert_eq!(current(&mut view), "start.md");
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
}

/// The directory of the current document.
fn view_dir(view: &mut EventLoop) -> PathBuf {
    let info = ok(view, "doc.info", json!({}));
    PathBuf::from(info["path"].as_str().unwrap())
        .parent()
        .unwrap()
        .to_owned()
}

/// The last row of the screen.
fn last_row(view: &mut EventLoop) -> String {
    screen(view).pop().unwrap()
}

#[test]
fn the_keys_give_the_outcome_of_the_commands() {
    let (mut view, _tmp) = followed();
    key(&mut view, ":");
    key(&mut view, "n a v . b a c k");
    assert_eq!(last_row(&mut view), ":nav.back");
    key(&mut view, "enter");
    assert_eq!(current(&mut view), "start.md");
    assert!(!last_row(&mut view).starts_with(':'));
}

#[test]
fn the_prompt_is_drawn_with_its_line_on_the_last_row() {
    let (mut view, _tmp) = viewing();
    key(&mut view, ":");
    assert_eq!(last_row(&mut view), ":");
    key(&mut view, "v i e w space");
    assert_eq!(last_row(&mut view), ":view");
}

#[test]
fn enter_on_an_unknown_method_shows_the_message_and_keeps_the_line() {
    let (mut view, _tmp) = followed();
    key(&mut view, ":");
    key(&mut view, "n o . s u c h");
    key(&mut view, "enter");
    let screen = screen(&mut view);
    assert_eq!(screen.last().unwrap(), ":no.such");
    assert!(
        screen.iter().any(|row| row.contains("no.such")
            && row != screen.last().unwrap()
            && row.contains("unknown command")),
        "{screen:?}"
    );
    assert_eq!(current(&mut view), "a.md");
    // The prompt still takes keys: the line is edited and run.
    key(&mut view, "ctrl-u");
    key(&mut view, "n a v . b a c k");
    key(&mut view, "enter");
    assert_eq!(current(&mut view), "start.md");
}

#[test]
fn esc_closes_the_prompt_without_running_anything() {
    let (mut view, _tmp) = followed();
    let before = ok(&mut view, "doc.info", json!({}));
    key(&mut view, ":");
    key(&mut view, "n a v . b a c k");
    key(&mut view, "esc");
    assert_eq!(ok(&mut view, "doc.info", json!({})), before);
    assert!(!last_row(&mut view).starts_with(':'));
    // Keys are the document's again.
    // The first two steps down walk the cursor to the scroll margin.
    key(&mut view, "down");
    key(&mut view, "down");
    let top = ok(&mut view, "view.info", json!({}))["top"].clone();
    key(&mut view, "down");
    assert_ne!(ok(&mut view, "view.info", json!({}))["top"], top);
}

#[test]
fn esc_puts_the_view_back_after_the_document_was_scrolled() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 5, "unit": "line"}),
    );
    let before = ok(&mut view, "view.info", json!({}));
    key(&mut view, ":");
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 8, "unit": "line"}),
    );
    key(&mut view, "esc");
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
}

#[test]
fn tab_completes_the_common_prefix_and_lists_the_candidates() {
    let (mut view, _tmp) = viewing();
    key(&mut view, ":");
    key(&mut view, "n a v . f");
    key(&mut view, "tab");
    let screen = screen(&mut view);
    assert_eq!(screen.last().unwrap(), ":nav.fo");
    let listed = screen.join("\n");
    assert!(listed.contains("nav.follow"), "{listed}");
    assert!(listed.contains("nav.forward"), "{listed}");
}

#[test]
fn tab_completes_a_value_after_the_equals_sign() {
    let (mut view, _tmp) = viewing();
    key(&mut view, ":");
    key(&mut view, "v i e w . g o t o space t a r g e t = t o");
    key(&mut view, "tab");
    assert_eq!(last_row(&mut view), ":view.goto target=top");
}

#[test]
fn tab_with_one_candidate_inserts_it_and_lists_nothing() {
    let (mut view, _tmp) = viewing();
    key(&mut view, ":");
    key(&mut view, "n a v . b a c");
    key(&mut view, "tab");
    let screen = screen(&mut view);
    assert_eq!(screen.last().unwrap(), ":nav.back");
    assert!(!screen.iter().any(|row| row.contains("nav.breadcrumbs")));
    assert_eq!(
        screen.iter().filter(|row| row.contains("nav.back")).count(),
        1,
        "only the line holds it, not a candidate row: {screen:?}"
    );
}

#[test]
fn the_candidates_are_in_columns_of_one_width_on_the_row_above_the_line() {
    let (mut view, _tmp) = viewing();
    key(&mut view, ":");
    key(&mut view, "n a v . f");
    key(&mut view, "tab");
    let screen = screen(&mut view);
    let rows = screen.len();
    assert_eq!(screen[rows - 2], "nav.follow   nav.forward");
    assert_eq!(screen[rows - 1], ":nav.fo");
}

#[test]
fn the_cursor_in_the_middle_of_the_line_does_not_repeat_the_character_under_it() {
    let (mut view, _tmp) = viewing();
    key(&mut view, ":");
    key(&mut view, "a b c");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "move_char", "direction": "back"}),
    );
    assert_eq!(last_row(&mut view), ":abc");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "move_char", "direction": "back"}),
    );
    assert_eq!(last_row(&mut view), ":abc");
}

#[test]
fn a_line_longer_than_the_screen_leaves_the_last_column_blank() {
    let (mut view, _tmp) = viewing();
    key(&mut view, ":");
    insert(&mut view, &"x".repeat(60));
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "move_line", "direction": "back"}),
    );
    let rows = ok(&mut view, "view.render", json!({}))["lines"].clone();
    let rows: Vec<String> = serde_json::from_value(rows).unwrap();
    let last = rows.last().unwrap();
    // A blank column, the `:`, and the line up to column 38.
    assert_eq!(last.chars().count(), 39, "{last:?}");
    assert!(last.ends_with('x'), "{last:?}");
}

#[test]
fn opening_the_prompt_again_keeps_the_view_recorded_by_the_first_open() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    let before = ok(&mut view, "view.info", json!({}));
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 6, "unit": "line"}),
    );
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    ok(&mut view, "prompt.abort", json!({}));
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
}

#[test]
fn opening_the_prompt_after_a_closed_search_prompt_leaves_the_search_alone() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "prompt.open", json!({"kind": "search"}));
    insert(&mut view, "paragraph 9");
    ok(&mut view, "prompt.accept", json!({}));
    let found = ok(&mut view, "view.info", json!({}));
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    ok(&mut view, "prompt.abort", json!({}));
    assert_eq!(ok(&mut view, "view.info", json!({})), found);
}

#[test]
fn typing_again_clears_the_candidate_list() {
    let (mut view, _tmp) = viewing();
    key(&mut view, ":");
    key(&mut view, "n a v . f");
    key(&mut view, "tab");
    key(&mut view, "o");
    assert!(
        !screen(&mut view)
            .iter()
            .any(|row| row.contains("nav.follow"))
    );
}

#[test]
fn an_accepted_line_can_be_recalled_with_up() {
    let (mut view, _tmp) = followed();
    key(&mut view, ":");
    key(&mut view, "n a v . b a c k");
    key(&mut view, "enter");
    key(&mut view, ":");
    key(&mut view, "up");
    assert_eq!(last_row(&mut view), ":nav.back");
}

#[test]
fn the_colon_prompt_is_bound_in_every_profile() {
    for profile in ["vi", "emacs", "less"] {
        let (mut view, _tmp) = viewing();
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        key(&mut view, ":");
        key(&mut view, "x");
        assert_eq!(last_row(&mut view), ":x", "{profile}");
        key(&mut view, "esc");
        assert!(!last_row(&mut view).starts_with(':'), "{profile}");
    }
}

#[test]
fn alt_x_opens_the_prompt_in_the_emacs_profile() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "keys.profile", json!({ "name": "emacs" }));
    key(&mut view, "alt-x");
    assert_eq!(last_row(&mut view), ":");
}

/// Runs `line` at the `:` prompt.
fn run_at_colon(view: &mut EventLoop, line: &str) {
    ok(view, "prompt.open", json!({"kind": "command"}));
    insert(view, line);
    ok(view, "prompt.accept", json!({}));
}

/// The line that Up gives in the prompt that is open now.
fn up(view: &mut EventLoop) -> String {
    let line = ok(view, "prompt.edit", json!({"action": "history"}));
    line["text"].as_str().unwrap().to_owned()
}

/// Runs `view.info` and then `line`, which opens another prompt, both at
/// `:`, and holds the history of the two prompts against each other.
fn line_opening_a_prompt_is_the_newest_of_the_colon_prompt(view: &mut EventLoop, line: &str) {
    run_at_colon(view, "view.info");
    run_at_colon(view, line);
    assert_eq!(up(view), "", "{line}: in the history of the prompt opened");
    ok(view, "prompt.abort", json!({}));
    ok(view, "prompt.open", json!({"kind": "command"}));
    assert_eq!(up(view), line, "the newest of `:`");
    assert_eq!(up(view), "view.info", "the one before it");
}

#[test]
fn a_line_that_opens_the_file_finder_is_in_the_history_of_the_colon_prompt() {
    let (mut view, _tmp) = viewing();
    line_opening_a_prompt_is_the_newest_of_the_colon_prompt(&mut view, "prompt.open kind=files");
}

#[test]
fn a_line_that_opens_the_heading_finder_is_in_the_history_of_the_colon_prompt() {
    let (mut view, _tmp) = followed();
    line_opening_a_prompt_is_the_newest_of_the_colon_prompt(&mut view, "prompt.open kind=headings");
}

#[test]
fn a_line_that_opens_the_search_prompt_is_in_the_history_of_the_colon_prompt() {
    let (mut view, _tmp) = viewing();
    line_opening_a_prompt_is_the_newest_of_the_colon_prompt(&mut view, "prompt.open kind=search");
}

#[test]
fn a_line_that_opens_the_lines_prompt_is_in_the_history_of_the_colon_prompt() {
    let (mut view, _tmp) = viewing();
    line_opening_a_prompt_is_the_newest_of_the_colon_prompt(&mut view, "prompt.open kind=lines");
}

#[test]
fn a_line_that_opens_the_project_prompt_is_in_the_history_of_the_colon_prompt() {
    let (mut view, _tmp) = viewing();
    line_opening_a_prompt_is_the_newest_of_the_colon_prompt(&mut view, "prompt.open kind=project");
}

#[test]
fn a_line_that_opens_the_filter_of_a_pane_is_in_the_history_of_the_colon_prompt() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "pane.open", json!({"name": "history"}));
    line_opening_a_prompt_is_the_newest_of_the_colon_prompt(&mut view, "prompt.open kind=filter");
}

#[test]
fn a_line_that_opens_the_find_of_a_pane_is_in_the_history_of_the_colon_prompt() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "pane.open", json!({"name": "history"}));
    line_opening_a_prompt_is_the_newest_of_the_colon_prompt(&mut view, "prompt.open kind=find");
}

#[test]
fn a_line_that_opens_the_colon_prompt_again_is_in_its_history() {
    let (mut view, _tmp) = viewing();
    run_at_colon(&mut view, "view.info");
    run_at_colon(&mut view, "prompt.open kind=command");
    assert_eq!(up(&mut view), "prompt.open kind=command");
    assert_eq!(up(&mut view), "view.info");
}

#[test]
fn a_refused_line_is_in_no_history() {
    // Not parsed, no such command, and prompts that do not open.
    for line in [
        "view.info count=\"",
        "no.such",
        "prompt.open kind=find",
        "prompt.open kind=search path=x",
    ] {
        let (mut view, _tmp) = viewing();
        run_at_colon(&mut view, "view.info");
        ok(&mut view, "prompt.open", json!({"kind": "command"}));
        insert(&mut view, line);
        assert!(
            dispatch(&mut view, "prompt.accept", json!({})).is_err(),
            "{line}"
        );
        // In the prompt left open, Up goes past the line refused.
        assert_eq!(up(&mut view), "view.info", "{line}");
        ok(&mut view, "prompt.abort", json!({}));
        ok(&mut view, "prompt.open", json!({"kind": "command"}));
        assert_eq!(up(&mut view), "view.info", "{line}");
        assert_eq!(up(&mut view), "view.info", "{line}: the only one");
    }
}
