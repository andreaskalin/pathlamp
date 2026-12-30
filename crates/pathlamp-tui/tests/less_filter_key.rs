//! `&` of the less profile, by keys on the virtual client: it asks for a
//! pattern, and Enter shows the lines of the file that match it.
//!
//! The viewer is 40 columns by 7 rows: the breadcrumbs bar, 5 rows of
//! document and the status line.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The lines that start with `b` are 3, 6 and 9. No line holds the text
/// `^b`.
const TEXT: &str =
    "alpha\nrhubarb\nbravo\ncharlie\ndelta\nbeta\necho\nfoxtrot\nbanana\ngolf\nhotel\n";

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

/// A viewer on [`TEXT`] with the less profile.
fn viewing() -> (EventLoop, TempDir) {
    viewing_as("lines.txt")
}

/// [`viewing`] with the text in a file called `name`.
fn viewing_as(name: &str) -> (EventLoop, TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-less-filter-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join(name);
    std::fs::write(&path, TEXT).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(&mut view, "keys.profile", json!({"name": "less"}));
    (view, tmp)
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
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

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The last row of the screen, without the blank column the status
/// line starts with.
fn last_row(view: &mut EventLoop) -> String {
    screen(view).pop().unwrap().trim().to_owned()
}

/// Presses `&` and asserts that it opened a prompt led by `&`.
fn ampersand(view: &mut EventLoop) {
    let fed = key(view, "&");
    assert_eq!(
        last_row(view),
        "&",
        "`&` opens the filter prompt, but gave {fed}"
    );
}

/// The path of the current document and the line the reader is at.
fn at(view: &mut EventLoop) -> (String, u64) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

/// What a reader can tell has changed: the document, the line at the
/// top, the history and the screen.
fn state(view: &mut EventLoop) -> (Value, Value, Value, Vec<String>) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    let top = ok(view, "view.info", json!({}))["top"].clone();
    let history = ok(view, "nav.history", json!({}))["entries"].clone();
    let mut rows = screen(view);
    // The status line may hold a message.
    rows.pop();
    (location["path"].clone(), top, history, rows)
}

/// The text of the current document, which is a list of results.
fn listed(view: &mut EventLoop) -> Vec<String> {
    let (path, _) = at(view);
    assert!(path.starts_with("results:"), "no list of results: {path}");
    let text = ok(view, "doc.text", json!({}));
    text["text"]
        .as_str()
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn ampersand_opens_the_filter_prompt_with_an_ampersand_before_its_line() {
    let (mut view, _tmp) = viewing();
    ampersand(&mut view);
    key(&mut view, "c h a");
    assert_eq!(last_row(&mut view), "&cha");
}

#[test]
fn a_pattern_and_enter_show_the_lines_that_match() {
    let (mut view, _tmp) = viewing();
    ampersand(&mut view);
    key(&mut view, "h a r enter");
    assert_eq!(listed(&mut view), ["charlie"]);
    let rows = screen(&mut view);
    assert!(rows.iter().any(|row| row.contains("charlie")), "{rows:?}");
    assert!(!rows.iter().any(|row| row.contains("delta")), "{rows:?}");
}

#[test]
fn the_pattern_is_a_regular_expression() {
    let (mut view, _tmp) = viewing();
    ampersand(&mut view);
    key(&mut view, "^ b enter");
    assert_eq!(listed(&mut view), ["bravo", "beta", "banana"]);
}

#[test]
fn a_pattern_that_is_not_valid_is_said_and_leaves_the_document() {
    let (mut view, _tmp) = viewing();
    let before = state(&mut view);
    ampersand(&mut view);
    key(&mut view, "(");
    let fed = key(&mut view, "enter");
    let rows = screen(&mut view);
    // The last line of what the engine says of the pattern names the fault.
    assert!(
        rows.iter().any(|row| row.contains("unclosed group")),
        "no message of the fault: {fed} {rows:?}"
    );
    assert_eq!(at(&mut view).0, before.0.as_str().unwrap());
    key(&mut view, "esc");
    assert_eq!(state(&mut view), before);
}

#[test]
fn escape_leaves_the_document_as_it_was() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "j j");
    let before = state(&mut view);
    ampersand(&mut view);
    key(&mut view, "^ b esc");
    assert_ne!(last_row(&mut view), "&^b", "the prompt is closed");
    assert_eq!(state(&mut view), before);
}

#[test]
fn enter_on_an_empty_line_with_no_filter_closes_the_prompt_and_leaves_the_document() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "j j");
    let before = state(&mut view);
    ampersand(&mut view);
    let fed = key(&mut view, "enter");
    assert!(fed["dispatched"][0]["error"].is_null(), "{fed}");
    assert_ne!(last_row(&mut view), "&", "the prompt is closed");
    assert_eq!(state(&mut view), before);
}

/// `&` and the keys of `pattern`, then Enter.
fn filter(view: &mut EventLoop, pattern: &str) {
    ampersand(view);
    if !pattern.is_empty() {
        key(view, pattern);
    }
    key(view, "enter");
}

/// The source line of the cursor.
fn cursor_line(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["line"].as_u64().unwrap()
}

/// Asserts that the whole of `file` is shown, at `line` of it.
fn assert_unfiltered(view: &mut EventLoop, file: &str, line: u64) {
    assert_eq!(at(view).0, file);
    assert_eq!(cursor_line(view), line);
    let text = TEXT
        .lines()
        .nth(usize::try_from(line).unwrap() - 1)
        .unwrap();
    let rows = screen(view);
    assert!(rows.iter().any(|row| row.contains(text)), "{rows:?}");
    // A line that no filter here kept: its neighbour in the file.
    let near = TEXT.lines().nth(usize::try_from(line).unwrap()).unwrap();
    assert!(rows.iter().any(|row| row.contains(near)), "{rows:?}");
}

#[test]
fn an_empty_line_on_a_filtered_list_shows_the_file_at_the_line_of_the_cursor() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "^ b");
    key(&mut view, "j");
    filter(&mut view, "");
    assert_unfiltered(&mut view, &file, 6);
    assert_ne!(last_row(&mut view), "&", "the prompt is closed");
}

#[test]
fn back_from_the_unfiltered_file_is_the_list_at_the_same_line() {
    let (mut view, _tmp) = viewing();
    filter(&mut view, "^ b");
    key(&mut view, "j");
    filter(&mut view, "");
    key(&mut view, "left");
    assert_eq!(listed(&mut view), ["bravo", "beta", "banana"]);
    assert_eq!(cursor_line(&mut view), 2);
}

/// An empty line of the file is an entry with no text, and a link all the
/// same.
#[test]
fn an_empty_entry_leads_to_its_line_too() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    std::fs::write(&file, "one\n\ntwo\n\nthree\n").unwrap();
    ok(&mut view, "doc.reload", json!({"path": file}));
    filter(&mut view, "^ $");
    key(&mut view, "j");
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, file);
    assert_eq!(cursor_line(&mut view), 4);
}

#[test]
fn an_empty_line_takes_off_two_and_three_filters_at_once() {
    for patterns in [&["a", "b"][..], &["a", "b", "t a"]] {
        let (mut view, _tmp) = viewing();
        let (file, _) = at(&mut view);
        for pattern in patterns {
            filter(&mut view, pattern);
        }
        if patterns.len() == 2 {
            assert_eq!(listed(&mut view), ["rhubarb", "bravo", "beta", "banana"]);
            key(&mut view, "j j");
        } else {
            assert_eq!(listed(&mut view), ["beta"]);
        }
        filter(&mut view, "");
        assert_unfiltered(&mut view, &file, 6);
    }
}

#[test]
fn an_entry_of_a_filtered_filtered_list_opens_the_file_at_its_line() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "a");
    filter(&mut view, "^ b");
    assert_eq!(listed(&mut view), ["bravo", "beta", "banana"]);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(at(&mut view), (file, 9));
}

#[test]
fn an_empty_line_on_a_list_with_no_match_shows_the_file() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "a");
    filter(&mut view, "z z z");
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, file);
}

#[test]
fn a_file_closed_meanwhile_is_opened_again() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "^ b");
    key(&mut view, "j");
    ok(&mut view, "doc.close", json!({"path": file}));
    filter(&mut view, "");
    assert_unfiltered(&mut view, &file, 6);
}

#[test]
fn a_file_cut_short_meanwhile_is_shown_all_the_same() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "^ b");
    key(&mut view, "j j");
    std::fs::write(&file, "alpha\nrhubarb\n").unwrap();
    ok(&mut view, "doc.reload", json!({"path": file}));
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, file);
}

#[test]
fn with_a_pane_focused_an_empty_line_shows_the_file_too() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "^ b");
    key(&mut view, "j");
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, file);
    assert_eq!(cursor_line(&mut view), 6);
}

#[test]
fn with_a_pane_focused_beside_a_file_an_empty_line_changes_nothing() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "j j");
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    let before = state(&mut view);
    let panes = ok(&mut view, "pane.list", json!({}));
    assert_eq!(panes["focus"], "dir");
    filter(&mut view, "");
    assert_eq!(state(&mut view), before);
    assert_eq!(ok(&mut view, "pane.list", json!({})), panes);
}

#[test]
fn escape_on_a_filtered_list_leaves_it() {
    let (mut view, _tmp) = viewing();
    filter(&mut view, "^ b");
    key(&mut view, "j");
    let before = state(&mut view);
    ampersand(&mut view);
    key(&mut view, "esc");
    assert_eq!(state(&mut view), before);
}

#[test]
fn the_filter_prompt_recalls_the_pattern_of_the_last_time() {
    let (mut view, _tmp) = viewing();
    ampersand(&mut view);
    key(&mut view, "^ b enter");
    ampersand(&mut view);
    key(&mut view, "up");
    assert_eq!(last_row(&mut view), "&^b");
}

#[test]
fn an_entry_of_the_list_opens_the_file_at_its_line() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    ampersand(&mut view);
    key(&mut view, "^ b enter");
    ok(&mut view, "view.cursor", json!({"line": 2}));
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(at(&mut view), (file, 6));
}

#[test]
fn enter_in_a_document_still_goes_a_line_down_and_j_does_in_a_list() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    key(&mut view, "enter");
    assert!(last_row(&mut view).contains(" 2/11 "), "a line down");
    assert_eq!(at(&mut view).0, file);
    ampersand(&mut view);
    key(&mut view, "a enter j");
    assert!(at(&mut view).0.starts_with("results:"));
}

/// The pane's own list is filtered by `f`, not by this prompt.
#[test]
fn with_a_pane_focused_the_lines_of_the_document_are_filtered() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    ampersand(&mut view);
    key(&mut view, "^ b enter");
    assert_eq!(listed(&mut view), ["bravo", "beta", "banana"]);
}

/// Filters the lines that start with `b`, goes to the second entry, lets
/// `between` happen and takes the filter off.
fn unfilter_at_beta(view: &mut EventLoop, between: impl FnOnce(&mut EventLoop)) -> Value {
    filter(view, "^ b");
    key(view, "j");
    between(view);
    ampersand(view);
    key(view, "enter")
}

/// `nav.follow` refuses some names that `nav.goto` reads.
#[test]
fn a_text_file_with_a_name_that_is_not_followed_keeps_its_line() {
    let (mut view, _tmp) = viewing_as("table.dat");
    let (file, _) = at(&mut view);
    unfilter_at_beta(&mut view, |_| {});
    assert_unfiltered(&mut view, &file, 6);
}

/// Following it answers that it is an image and goes nowhere.
#[test]
fn a_text_file_with_the_name_of_an_image_is_shown_at_its_line() {
    let (mut view, _tmp) = viewing_as("notes.png");
    let (file, _) = at(&mut view);
    unfilter_at_beta(&mut view, |_| {});
    assert_unfiltered(&mut view, &file, 6);
}

#[test]
fn a_file_deleted_while_it_is_open_is_shown_at_its_line() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    unfilter_at_beta(&mut view, |_| std::fs::remove_file(&file).unwrap());
    assert_unfiltered(&mut view, &file, 6);
}

/// The line of the file that the entry at the cursor of a list is, by
/// its link, and the number of that link's column.
fn line_of_entry(view: &mut EventLoop) -> u64 {
    let entry = cursor_line(view);
    let links = ok(view, "doc.links", json!({}));
    let at = usize::try_from(entry).unwrap() - 1;
    let target = links["links"][at]["target"].as_str().unwrap().to_owned();
    target.rsplit(':').nth(1).unwrap().parse().unwrap()
}

#[test]
fn a_filtered_help_is_shown_again_at_the_line_of_the_entry() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "help.open", json!({}));
    let (help, _) = at(&mut view);
    filter(&mut view, "s e a r c h");
    key(&mut view, "j j");
    let line = line_of_entry(&mut view);
    assert!(line > 1);
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, help);
    assert_eq!(cursor_line(&mut view), line);
}

/// Runs `git` with `args` in `dir`, with no configuration but its own.
fn git(dir: &std::path::Path, args: &[&str]) {
    let ran = std::process::Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {ran:?}");
}

#[test]
fn a_filtered_diff_is_shown_again_at_the_line_of_the_entry() {
    let (mut view, tmp) = viewing();
    let (file, _) = at(&mut view);
    git(tmp.path(), &["init", "-q"]);
    git(tmp.path(), &["add", "lines.txt"]);
    git(tmp.path(), &["commit", "-qm", "text"]);
    std::fs::write(&file, TEXT.replace("beta", "bete")).unwrap();
    let job = ok(&mut view, "git.diff", json!({}))["job"].clone();
    let give_up = Instant::now() + Duration::from_secs(60);
    while ok(&mut view, "job.status", json!({"job": job}))["state"] == "running" {
        assert!(Instant::now() < give_up, "git.diff did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    let (diff, _) = at(&mut view);
    assert_ne!(diff, file);
    filter(&mut view, "b e t");
    key(&mut view, "j");
    let line = line_of_entry(&mut view);
    assert!(line > 1);
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, diff);
    assert_eq!(cursor_line(&mut view), line);
}

/// A named pipe in the file's place is not opened: nobody typed its
/// path now. No writer comes, so whoever reads it waits for ever; the
/// case runs in a thread with a time limit.
#[cfg(unix)]
#[test]
fn a_named_pipe_in_the_files_place_is_refused_and_the_prompt_stays() {
    let (done, ran) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut view, _tmp) = viewing();
        let (file, _) = at(&mut view);
        let fed = unfilter_at_beta(&mut view, |view| {
            ok(view, "doc.close", json!({"path": file}));
            std::fs::remove_file(&file).unwrap();
            let made = std::process::Command::new("mkfifo").arg(&file).status();
            assert!(made.unwrap().success());
        });
        let list = at(&mut view).0;
        done.send((fed, last_row(&mut view), list)).unwrap();
    });
    let (fed, row, list) = ran
        .recv_timeout(Duration::from_secs(60))
        .expect("the pipe was read, or the case failed");
    let kind = &fed["dispatched"][0]["error"]["data"]["kind"];
    assert_eq!(kind, "doc.unreadable", "{fed}");
    assert!(list.starts_with("results:filter_lines:"), "{list}");
    assert!(row.contains("pipe") || row.starts_with('&'), "{row}");
}
