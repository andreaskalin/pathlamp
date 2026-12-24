//! A reload while a search is typed (reload-while-typing, release 2),
//! where the acceptance tests do not look: what else happened while the
//! prompt was open, other documents, and searches that are not typed.
//!
//! The reference is the viewer of the acceptance tests: the one that had
//! the new text first, and then the same done in the same order.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use column_motions_common::place;
use mouse_select_common::{key, ok, selecting};
use pathlamp_tui::{Event, EventLoop};
use reload_while_typing_common::*;
use serde_json::{Value, json};

/// What is done while the prompt is open.
#[derive(Clone, Debug)]
enum Step {
    Key(&'static str),
    Run(&'static str, Value),
}
use Step::{Key, Run};

fn numbers(on: bool) -> Step {
    Run(
        "config.set",
        json!({ "name": "view.line_numbers", "value": on }),
    )
}

fn width(width: u16) -> Step {
    Run("view.resize", json!({ "width": width, "height": HEIGHT }))
}

fn take(view: &mut EventLoop, steps: &[Step]) {
    for step in steps {
        match step {
            Key(chord) => key(view, chord),
            Run(method, params) => drop(ok(view, method, params.clone())),
        }
    }
}

/// `steps` with the prompt open, then the reload: what the reader sees
/// before it and after it.
fn over_reload(steps: &[Step], new: &str) -> (Seen, Seen) {
    let (mut view, _dir) = viewer(true);
    key(&mut view, "/");
    take(&mut view, steps);
    let before = seen_now(&mut view);
    reload(&mut view, new);
    (before, seen_now(&mut view))
}

/// What is seen when the viewer had `new` before the same `steps`.
fn had_first(steps: &[Step], new: &str) -> Seen {
    let (mut view, _dir) = viewer(true);
    reload(&mut view, new);
    key(&mut view, "/");
    take(&mut view, steps);
    seen_now(&mut view)
}

/// A new layout is no motion: the reload after it is one while typing.
#[test]
fn a_new_layout_while_typing_changes_nothing_for_the_reload_after_it() {
    for layout in [numbers(true), width(24)] {
        for pattern in [["z", "e", "b"], ["5", "backspace", "5"]] {
            let typed = pattern.map(Key);
            let steps = [&typed[..], std::slice::from_ref(&layout)].concat();
            for how in [Reload::Same, Reload::Nearer] {
                let new = how.text(ZEBRA);
                let (before, after) = over_reload(&steps, &new);
                assert_eq!(after, had_first(&steps, &new), "{steps:?} {how:?}");
                if matches!(how, Reload::Same) {
                    assert_eq!(after, before, "{steps:?}");
                }
            }
        }
    }
}

/// The same without a reload: the change marks of a reload are such a new
/// layout, a moment after it.
#[test]
fn a_new_layout_while_typing_keeps_the_cursor_on_its_text() {
    for layout in [numbers(true), width(24)] {
        for pattern in [["z", "e", "b"], ["5", "backspace", "5"]] {
            let typed = pattern.map(Key);
            let (mut view, _dir) = viewer(true);
            key(&mut view, "/");
            take(&mut view, &typed);
            let before = seen_now(&mut view);
            take(&mut view, std::slice::from_ref(&layout));
            let after = seen_now(&mut view);
            let offset = |seen: &Seen| seen.at["offset"].clone();
            assert_eq!(offset(&after), offset(&before), "{typed:?} {layout:?}");
        }
    }
}

fn wheel(count: i32) -> Step {
    Run("view.scroll", json!({ "unit": "line", "count": count }))
}

fn insert(text: &str) -> Step {
    Run("prompt.edit", json!({ "action": "insert", "text": text }))
}

/// The commands in one request, which the view catches up with once.
fn together(view: &mut EventLoop, steps: &[Step]) {
    let request: Vec<Value> = (0..)
        .zip(steps)
        .map(|(id, step)| {
            let Run(method, params) = step else {
                panic!("{step:?} is no command");
            };
            json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
        })
        .collect();
    let (reply, answer) = std::sync::mpsc::channel();
    let line = json!(request).to_string();
    view.sender().send(Event::Line { line, reply }).unwrap();
    view.turn().unwrap();
    let answered = answer.try_recv().unwrap();
    assert!(!answered.contains("\"error\""), "{steps:?}: {answered}");
}

/// The file written with `text`, and the step that reads it.
fn rewritten(view: &mut EventLoop, text: &str) -> Step {
    let info = ok(view, "doc.info", json!({}));
    std::fs::write(info["path"].as_str().unwrap(), text).unwrap();
    Run("doc.reload", json!({ "path": info["path"] }))
}

#[test]
fn a_view_scrolled_while_typing_stays_where_the_reader_put_it() {
    for pattern in ["zebra", "5", "qqq", ""] {
        for count in [1, -1, 4, 9, -9] {
            let typed = insert(pattern);
            let (mut view, _dir) = viewer(true);
            key(&mut view, "/");
            take(&mut view, &[typed, wheel(count)]);
            let before = seen_now(&mut view);
            let (mut once, _other) = viewer(true);
            key(&mut once, "/");
            take(&mut once, &[insert(pattern)]);
            reload(&mut view, &text(0));
            assert_eq!(seen_now(&mut view), before, "/{pattern} {count}");
            reload(&mut view, &text(3));
            let after = seen_now(&mut view);
            assert_eq!(after.rows, before.rows, "/{pattern} {count}");
            assert_eq!(after.cells, before.cells, "/{pattern} {count}");
            let read = rewritten(&mut once, &text(0));
            together(&mut once, &[wheel(count), read]);
            assert_eq!(seen_now(&mut once), before, "/{pattern} {count}, together");
        }
    }
}

/// Also one that takes away the row the cursor was on: the match is far
/// above, so the cursor is on the last row.
#[test]
fn a_lower_screen_while_typing_is_no_motion_either() {
    let lower = Run("view.resize", json!({ "width": WIDTH, "height": 7 }));
    // The rows of the document above the message of the reload.
    let rows = 5;
    for how in ["", "L1 near"] {
        let (mut view, _dir) = viewer(true);
        place(&mut view, 40, 3);
        take(&mut view, &looking(true, "L1"));
        take(&mut view, std::slice::from_ref(&lower));
        let before = seen(&mut view, rows);
        reload(&mut view, &text(0).replace("plain 37", how));
        let after = seen(&mut view, rows);
        if how.is_empty() {
            assert_eq!(after, before);
        }
        let shown = after.rows.iter().any(|row| row == "L1 near");
        assert_eq!(shown, !how.is_empty(), "{after:?}");
    }
}

/// A lower screen takes the cursor along, and one as high as before does
/// not bring it back; nor does a reload that changes a line on the screen,
/// or a second one.
#[test]
fn a_screen_lower_for_a_while_is_no_motion_either() {
    let height = |rows: u16| Run("view.resize", json!({ "width": WIDTH, "height": rows }));
    let changed = text(0).replace("L1 aaaa", "L1 aa");
    let again = changed.replace("L1 aa", "L1 a");
    for pattern in ["qqq", "L3"] {
        for heights in [vec![7], vec![7, HEIGHT], vec![6, 9], vec![9, 6, 14]] {
            let resized = heights.iter().copied().map(height);
            let steps: Vec<Step> = std::iter::once(insert(pattern)).chain(resized).collect();
            let (mut view, _dir) = viewer(true);
            key(&mut view, "/");
            take(&mut view, &steps);
            for new in [&changed, &again] {
                reload(&mut view, new);
                let wanted = had_first(&steps, new);
                let after = seen_now(&mut view);
                let place = |seen: &Seen| (seen.at.clone(), seen.top);
                assert_eq!(place(&after), place(&wanted), "/{pattern} {heights:?}");
            }
        }
    }
}

/// A match that a lower screen has hidden is not gone to by a reload that
/// changes a line on the screen: the reader sees what they saw.
#[test]
fn a_match_hidden_by_a_lower_screen_stays_hidden_over_a_reload() {
    let lower = Run("view.resize", json!({ "width": WIDTH, "height": 7 }));
    let (mut view, _dir) = viewer(true);
    key(&mut view, "/");
    take(&mut view, &[insert(PLAIN), lower]);
    let rows = 5;
    let before = seen(&mut view, rows);
    let hidden = !before.rows.iter().any(|row| row.contains(PLAIN));
    assert!(hidden, "the fixture: {before:?}");
    reload(&mut view, &text(0).replace("L1 aaaa", "L1 aa"));
    let after = seen(&mut view, rows);
    let place = |seen: &Seen| (seen.at["line"].clone(), seen.at["col"].clone(), seen.top);
    assert_eq!(place(&after), place(&before));
}

#[test]
fn several_reloads_are_as_the_last_alone() {
    let texts = [
        text(3),
        Reload::Gone.text(ZEBRA),
        Reload::Nearer.text(ZEBRA),
        text(1),
        text(0),
    ];
    for pattern in ["zebra", "plain 5", "qqq", ""] {
        let steps = [insert(pattern)];
        let (mut view, _dir) = viewer(true);
        key(&mut view, "/");
        take(&mut view, &steps);
        for new in &texts {
            reload(&mut view, new);
            assert_eq!(seen_now(&mut view), had_first(&steps, new), "/{pattern}");
        }
        let began = over_reload(&[], &text(0)).0;
        key(&mut view, "esc");
        assert_eq!(seen_now(&mut view), began, "/{pattern}");
    }
}

#[test]
fn a_reload_and_a_typed_character_in_one_request_are_as_in_two() {
    for how in [Reload::Same, Reload::Above, Reload::Gone, Reload::Nearer] {
        for (first, last, pattern) in [("zeb", "ra", ZEBRA), ("plain ", "5", PLAIN)] {
            let new = how.text(pattern);
            let whole = had_first(&[insert(first), insert(last)], &new);
            for reload_first in [true, false] {
                let (mut view, _dir) = viewer(true);
                key(&mut view, "/");
                take(&mut view, &[insert(first)]);
                let read = rewritten(&mut view, &new);
                let mut steps = vec![read, insert(last)];
                if !reload_first {
                    steps.reverse();
                }
                together(&mut view, &steps);
                assert_eq!(
                    seen_now(&mut view),
                    whole,
                    "{how:?} {first}+{last} {reload_first}"
                );
            }
        }
    }
}

/// The next character after the same text was read again goes on from the
/// screen shown, as it does without a reload, also when the reader had
/// scrolled: the text stays put when the match is on it. (After another text
/// it goes on from where the search began, `search_return_place.rs`.)
#[test]
fn a_character_typed_after_the_same_text_is_read_goes_on_from_the_screen_shown() {
    for scrolled in [None, Some(wheel(2)), Some(wheel(-2)), Some(wheel(9))] {
        let typed = [insert("plain 3")];
        let before: Vec<Step> = typed.into_iter().chain(scrolled).collect();
        let (mut view, _dir) = viewer(true);
        key(&mut view, "/");
        take(&mut view, &before);
        for _ in 0..2 {
            reload(&mut view, &text(0));
        }
        take(&mut view, &[Key("4")]);
        let steps = [&before[..], &[Key("4")]].concat();
        assert_eq!(seen_now(&mut view), had_first(&steps, &text(0)));
        key(&mut view, "esc");
        let began = had_first(&[], &text(0));
        assert_eq!(seen_now(&mut view), began);
    }
}

/// A column the reader chose while typing is the one the next match is gone
/// to with, as without a reload.
#[test]
fn a_column_chosen_while_typing_is_kept_over_the_reload() {
    let chosen = Run("view.cursor", json!({ "line": 32, "col": 3 }));
    let steps = [insert("plain 3"), chosen, Key("4")];
    let (mut view, _dir) = viewer(true);
    key(&mut view, "/");
    take(&mut view, &steps[..2]);
    reload(&mut view, &text(0));
    take(&mut view, &steps[2..]);
    assert_eq!(seen_now(&mut view), had_first(&steps, &text(0)));
}

/// The prompt opened with the cursor mode off, which a command turned on
/// while the search was typed: Escape goes to where the search began.
#[test]
fn escape_after_the_cursor_mode_was_turned_on_and_a_reload_is_at_the_start() {
    let (mut view, _dir) = viewer(true);
    ok(&mut view, "view.column", json!({ "enabled": false }));
    ok(&mut view, "view.cursor", json!({ "line": 30 }));
    key(&mut view, "/");
    take(&mut view, &[insert("plain 3")]);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    take(&mut view, &[insert("4")]);
    let chosen = Run("view.cursor", json!({ "line": 2, "col": 40 }));
    take(&mut view, &[chosen]);
    reload(&mut view, &text(0));
    key(&mut view, "esc");
    let at = seen_now(&mut view).at;
    assert_eq!((&at["line"], &at["col"]), (&json!(30), &json!(1)));
}

/// A jump while the prompt is open leaves the place the search began at,
/// and typing goes on from there all the same: after a reload Escape is at
/// that start, not where the view stood.
#[test]
fn escape_after_a_jump_while_typing_and_a_reload_is_at_the_start() {
    let (mut view, _dir) = viewer(true);
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
    key(&mut view, "/");
    take(
        &mut view,
        &[
            insert("zeb"),
            Run("nav.goto", json!({ "path": path, "line": 30 })),
            Run("view.column", json!({ "enabled": true })),
            insert("ra"),
        ],
    );
    reload(&mut view, &text(3));
    key(&mut view, "esc");
    let session = ok(&mut view, "session.info", json!({}));
    let at = seen_now(&mut view).at;
    assert_eq!(at["offset"], session["location"]["pos"]["offset"], "{at}");
    assert_eq!(at["line"], json!(START.0 + 3), "{at}");
}

/// A jump after the reload in the same request, as `user.follow` makes, is
/// shown, also one that leaves the history as long as it was: the entry
/// left is at the place of the one before it.
#[test]
fn a_reload_and_a_jump_in_one_request_while_typing_show_the_jump() {
    let (mut view, _dir) = viewer(true);
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
    let goto = |line: u32| Run("nav.goto", json!({ "path": path, "line": line }));
    take(&mut view, &[goto(3), goto(10)]);
    place(&mut view, 3, 1);
    key(&mut view, "/");
    take(&mut view, &[insert("qqq")]);
    let read = rewritten(&mut view, &text(1));
    together(&mut view, &[read, goto(20)]);
    assert_eq!(seen_now(&mut view).at["line"], json!(20));
}

/// The prompt open with `pattern` typed, looking backward.
fn looking(back: bool, pattern: &str) -> [Step; 2] {
    let direction = if back { "backward" } else { "forward" };
    let open = json!({ "kind": "search", "direction": direction });
    [Run("prompt.open", open), insert(pattern)]
}

/// A match above the cursor, found backward or past the end.
#[test]
fn a_search_backward_and_one_past_the_end_go_on_in_the_new_text() {
    let edits: [(&str, &str); 5] = [
        ("", ""),
        ("L1", "L9"),
        ("L2", "L1"),
        ("plain 45", "L1"),
        ("L1 aaaa", "x\ny\nL1 aaaa"),
    ];
    for back in [false, true] {
        for pattern in ["L1", "L2", "plain 4"] {
            for (from, to) in edits {
                let steps = looking(back, pattern);
                let new = text(0).replacen(from, to, 1);
                let (_, after) = over_reload(&steps, &new);
                assert_eq!(
                    after,
                    had_first(&steps, &new),
                    "{back} {pattern} {from}>{to}"
                );
            }
        }
    }
}

/// The line the search began at is changed or gone.
#[test]
fn a_search_goes_on_from_where_its_changed_line_is_found() {
    let line = text(0).split_inclusive('\n').nth(2).unwrap().to_owned();
    for to in [
        "",
        "L3 aaaa\n",
        "other\n",
        "L3 aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii zebra jjjj kkkk\n",
    ] {
        for pattern in ["zebra", "plain 5", "qqq", ""] {
            let new = text(0).replace(&line, to);
            let steps = [insert(pattern)];
            let (before, after) = over_reload(&steps, &new);
            // The match typed is the same and on the screen: nothing moves
            // (typed-place-after-resize), though typed in the new text the
            // line would leave the cursor in another column.
            // So with a new match on the line too: the search began behind it.
            let stays = pattern == "zebra";
            if stays {
                let screen = |seen: Seen| (seen.rows, seen.cells);
                assert_eq!(screen(after), screen(before), "/{pattern} {to:?}");
            } else {
                assert_eq!(after, had_first(&steps, &new), "/{pattern} {to:?}");
            }
        }
    }
}

/// A search by command with no prompt is at its match, and so is the
/// cursor: it stays on the text.
#[test]
fn a_search_by_command_without_a_prompt_stays_on_the_text_it_found() {
    for how in [Reload::Same, Reload::Above, Reload::Nearer] {
        let (mut view, _dir) = viewer(true);
        ok(&mut view, "search.start", json!({ "pattern": "zebra" }));
        let before = seen_now(&mut view);
        reload(&mut view, &how.text(ZEBRA));
        let after = seen_now(&mut view);
        assert_eq!(
            (after.rows, after.cells),
            (before.rows, before.cells),
            "{how:?}"
        );
    }
}

/// The gate a formatting job waits at before it makes its plan, open or
/// not.
type Gate = Arc<(Mutex<bool>, Condvar)>;

fn set(gate: &Gate, open: bool) {
    *gate.0.lock().unwrap() = open;
    gate.1.notify_all();
}

/// Turns the loop until the plan is made and the rows are shown, or the
/// text is as written for good.
fn wait_formatted(view: &mut EventLoop) {
    let waiting = Instant::now();
    while ok(view, "view.info", json!({}))["format"]["reason"] == json!("pending") {
        assert!(waiting.elapsed() < Duration::from_secs(60), "no plan");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A JSON file of one line, whose plan a job makes; `extra` records come
/// before the first.
fn minified(extra: usize) -> String {
    let record = |tag: &str, n: usize| {
        let words = "some words ".repeat(12);
        format!("{{\"id\":\"{tag}{n}\",\"text\":\"{words}\"}}")
    };
    let records: Vec<String> = (0..extra)
        .map(|n| record("new", n))
        .chain((0..2000).map(|n| record("r", n)))
        .collect();
    format!("[{}]\n", records.join(","))
}

/// A viewer of [`minified`] shown formatted, the cursor in the record
/// `r900`, and the gate of its jobs, which is open.
fn formatted() -> (EventLoop, tempfile::TempDir, Gate) {
    let text = minified(0);
    assert!(text.len() > 256 * 1024, "the file needs a job");
    let (mut view, dir) = selecting(&text, "big.json", WIDTH, HEIGHT);
    let gate = Gate::new((Mutex::new(true), Condvar::new()));
    let held = Arc::clone(&gate);
    view.session_mut().hold_formatting(move || {
        let open = held.0.lock().unwrap();
        drop(held.1.wait_while(open, |open| !*open).unwrap());
    });
    let cap = json!({ "name": "format.max_line", "value": 16_000_000 });
    ok(&mut view, "config.set", cap);
    ok(&mut view, "view.format", json!({ "enabled": true }));
    wait_formatted(&mut view);
    place(&mut view, 1, text.find("r900").unwrap() + 1);
    (view, dir, gate)
}

/// The plan of formatted JSON is made again after the reload, by a job:
/// in between the text is shown as written, where the same match is on
/// another screen.
#[test]
fn formatted_json_is_shown_as_if_typed_in_the_new_plan() {
    for pattern in ["r900", "r902", "qqq"] {
        for (extra, changed) in [(0, ""), (2, ""), (0, "match"), (0, "invalid")] {
            let mut new = minified(extra);
            match changed {
                "match" => new = new.replace("r901", "s901").replace("r902", "r901"),
                "invalid" => new.push_str("and more\n"),
                _ => {}
            }
            let (mut first, _a, _) = formatted();
            reload(&mut first, &new);
            wait_formatted(&mut first);
            take(&mut first, &looking(false, pattern));
            let (mut view, _b, gate) = formatted();
            take(&mut view, &looking(false, pattern));
            let before = seen_now(&mut view);
            set(&gate, false);
            reload(&mut view, &new);
            set(&gate, true);
            wait_formatted(&mut view);
            let after = seen_now(&mut view);
            assert_eq!(after, seen_now(&mut first), "/{pattern} {extra} {changed}");
            if (extra, changed) == (0, "") {
                assert_eq!(after, before, "/{pattern}");
            }
        }
    }
}

/// A reload that makes the JSON invalid shows it as written, and one that
/// makes it valid shows it formatted: the line is the same, its rows are
/// not.
#[test]
fn json_that_stops_or_starts_being_valid_is_shown_as_if_typed_in_its_rows() {
    let records: Vec<String> = (10..50)
        .map(|n| format!("{{\"id\":{n},\"text\":\"{}\"}}", "some words ".repeat(6)))
        .collect();
    let valid = format!("[{}]\n", records.join(","));
    let invalid = format!("{valid}and more\n");
    for (old, new) in [(&valid, &invalid), (&invalid, &valid)] {
        for pattern in ["\"id\":3", "\"id\":21", "qqq"] {
            let began = |text: &str| {
                let (mut view, dir) = selecting(text, "a.json", WIDTH, HEIGHT);
                place(&mut view, 1, old.find("\"id\":20").unwrap() + 1);
                (view, dir)
            };
            let (mut first, _a) = began(old);
            reload(&mut first, new);
            take(&mut first, &looking(false, pattern));
            let (mut view, _b) = began(old);
            take(&mut view, &looking(false, pattern));
            reload(&mut view, new);
            assert_eq!(seen_now(&mut view), seen_now(&mut first), "/{pattern}");
        }
    }
}
