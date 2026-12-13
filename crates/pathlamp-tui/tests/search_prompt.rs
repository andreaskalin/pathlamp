//! The search prompt on the virtual client: `prompt.open kind=search`
//! and the `find` and `filter` kinds in a pane, by command and by key.
//!
//! The viewer is 40 columns by 7 rows: the breadcrumbs bar, 5 rows of
//! document and the status line.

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

/// Paragraphs 1 to 30, source line `2n - 1` for paragraph `n`; `mark
/// here` replaces paragraph 8 and `markless here` paragraph 20.
fn text() -> String {
    let mut text = String::new();
    for n in 1..=30 {
        match n {
            8 => text.push_str("mark here\n\n"),
            20 => text.push_str("markless here\n\n"),
            _ => text.push_str(&format!("paragraph {n}\n\n")),
        }
    }
    text
}

fn viewing_text(text: &str, name: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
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

fn viewing() -> (EventLoop, tempfile::TempDir) {
    viewing_text(&text(), "start.md")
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

fn insert(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    );
}

fn top(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["top"].as_u64().unwrap()
}

fn history_len(view: &mut EventLoop) -> usize {
    ok(view, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .len()
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The last row of the screen, without the blank column the status
/// line starts with.
fn last_row(view: &mut EventLoop) -> String {
    screen(view).pop().unwrap().trim_start().to_owned()
}

#[test]
fn each_typed_character_updates_the_search_and_moves_the_view_to_the_first_match() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "prompt.open",
        json!({"kind": "search", "direction": "forward"}),
    );
    assert_eq!(top(&mut view), 0);
    insert(&mut view, "m");
    let on_prefix = top(&mut view);
    assert!(on_prefix > 0, "the prefix `m` already matches `mark here`");
    for c in ["a", "r", "k"] {
        insert(&mut view, c);
    }
    assert_eq!(top(&mut view), on_prefix, "`mark` is still the first match");
    insert(&mut view, "l");
    assert!(
        top(&mut view) > on_prefix,
        "`markl` only matches `markless`"
    );
    assert!(screen(&mut view).iter().any(|row| row.contains("markless")));
    ok(&mut view, "prompt.edit", json!({"action": "delete_char"}));
    assert_eq!(top(&mut view), on_prefix, "back to the first `mark`");
}

#[test]
fn a_pattern_that_matches_nothing_leaves_the_view_where_the_search_started() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "prompt.open",
        json!({"kind": "search", "direction": "forward"}),
    );
    insert(&mut view, "m");
    assert!(top(&mut view) > 0);
    insert(&mut view, "z");
    assert_eq!(top(&mut view), 0);
}

#[test]
fn a_backward_search_starts_from_the_cursor_and_looks_back() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    ok(
        &mut view,
        "prompt.open",
        json!({"kind": "search", "direction": "backward"}),
    );
    insert(&mut view, "mark");
    assert!(screen(&mut view).iter().any(|row| row.contains("markless")));
    let last = last_row(&mut view);
    assert!(last.starts_with('?'), "{last:?}");
}

#[test]
fn enter_leaves_the_document_at_the_match_and_pushes_a_history_entry() {
    let (mut view, _tmp) = viewing();
    let before = history_len(&mut view);
    key(&mut view, "/");
    for c in ["m", "a", "r", "k", "l"] {
        key(&mut view, c);
    }
    key(&mut view, "enter");
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(info["cursor"], 39, "{info}");
    assert_eq!(history_len(&mut view), before + 1);
    // The prompt is closed.
    assert_eq!(
        dispatch(&mut view, "prompt.accept", json!({})).unwrap_err()["code"],
        1002
    );
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(ok(&mut view, "view.info", json!({}))["cursor"], 1);
}

#[test]
fn enter_with_no_match_keeps_the_prompt_open() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "/");
    key(&mut view, "z");
    key(&mut view, "enter");
    assert!(last_row(&mut view).starts_with('/'));
    key(&mut view, "esc");
    assert_eq!(top(&mut view), 0);
}

#[test]
fn esc_restores_the_location_and_view_from_before_the_search() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 6, "unit": "line"}),
    );
    let before = ok(&mut view, "view.info", json!({}));
    let history = history_len(&mut view);
    key(&mut view, "/");
    for c in ["m", "a", "r", "k", "l"] {
        key(&mut view, c);
    }
    assert_ne!(ok(&mut view, "view.info", json!({})), before);
    key(&mut view, "esc");
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
    assert_eq!(history_len(&mut view), history);
    assert!(!last_row(&mut view).starts_with('/'));
}

#[test]
fn an_accepted_search_is_in_the_prompts_history() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "/");
    insert(&mut view, "mark");
    key(&mut view, "enter");
    key(&mut view, "/");
    ok(&mut view, "prompt.edit", json!({"action": "history"}));
    let line = ok(&mut view, "prompt.edit", json!({"action": "move_char"}));
    assert_eq!(line["text"], "mark");
}

#[test]
fn n_after_a_completed_search_steps_to_the_next_match_without_the_prompt() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "/");
    insert(&mut view, "mark");
    key(&mut view, "enter");
    let first = ok(&mut view, "view.info", json!({}))["cursor"].clone();
    let fed = key(&mut view, "n");
    assert!(!fed.to_string().contains("prompt.open"), "{fed}");
    let second = ok(&mut view, "view.info", json!({}))["cursor"].clone();
    assert_ne!(first, second);
    assert_eq!(second, 39);
    assert_eq!(
        dispatch(&mut view, "prompt.abort", json!({})).unwrap_err()["code"],
        1002
    );
    key(&mut view, "N");
    assert_eq!(ok(&mut view, "view.info", json!({}))["cursor"], first);
}
/// Rows of document between the breadcrumbs bar and the status line.
const DOC: usize = 5;

/// Each document cell marked `R` when drawn reversed, `_` when
/// underlined, and `.` otherwise, before the row's text.
fn style_rows(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    (0..DOC)
        .map(|y| {
            let marks: String = (0..40u16)
                .map(|x| {
                    let style = view
                        .front_end()
                        .style_at(x, u16::try_from(y + 1).unwrap())
                        .unwrap();
                    if style.reverse {
                        'R'
                    } else if style.underline != pathlamp_theme::Underline::None {
                        '_'
                    } else {
                        '.'
                    }
                })
                .collect();
            format!("{marks}|{}", rows[y + 1])
        })
        .collect()
}

#[test]
fn view_render_highlights_every_match_in_the_visible_range() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "/");
    insert(&mut view, "para");
    key(&mut view, "enter");
    let rows = style_rows(&mut view);
    // The matches of the visible source lines, from `search.matches`.
    let shown: Vec<usize> = screen(&mut view)[1..=DOC]
        .iter()
        .filter_map(|row| row.strip_prefix("paragraph ")?.trim().parse().ok())
        .collect();
    let (first, last) = (shown[0], *shown.last().unwrap());
    let matches = ok(
        &mut view,
        "search.matches",
        json!({"range": {"start": {"line": 2 * first - 1}, "end": {"line": 2 * last}}}),
    );
    let count = matches["matches"].as_array().unwrap().len();
    assert_eq!(count, shown.len());
    let reversed: usize = rows
        .iter()
        .map(|row| row.split('|').next().unwrap().matches('R').count())
        .sum();
    assert_eq!(reversed, 4 * count, "{rows:#?}");
    insta::assert_snapshot!(rows.join("\n"));
}

#[test]
fn the_highlight_goes_with_an_abort_and_stays_after_an_accept() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "/");
    insert(&mut view, "para");
    let marked = |view: &mut EventLoop| {
        style_rows(view)
            .iter()
            .any(|row| row.split('|').next().unwrap().contains('R'))
    };
    assert!(marked(&mut view));
    key(&mut view, "esc");
    assert!(!marked(&mut view));
    key(&mut view, "/");
    insert(&mut view, "para");
    key(&mut view, "enter");
    assert!(marked(&mut view));
    ok(&mut view, "search.clear", json!({}));
    assert!(!marked(&mut view));
}
const DOC_WITH_HEADINGS: &str = "\
# Plan

intro

## Risks

risk text

## Schedule

dates

## RISK log

log text
";

fn headings() -> (EventLoop, tempfile::TempDir) {
    viewing_text(DOC_WITH_HEADINGS, "plan.md")
}

#[test]
fn slash_opens_the_find_prompt_in_a_pane_and_the_search_prompt_in_the_document() {
    let (mut view, _tmp) = headings();
    let fed = key(&mut view, "/");
    assert!(fed.to_string().contains("kind=search"), "{fed}");
    key(&mut view, "esc");
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    let fed = key(&mut view, "/");
    assert!(fed.to_string().contains("kind=find"), "{fed}");
    assert!(last_row(&mut view).starts_with('/'));
    key(&mut view, "esc");
    let fed = key(&mut view, "f");
    assert!(fed.to_string().contains("kind=filter"), "{fed}");
}

#[test]
fn the_find_prompt_moves_the_pane_to_the_entry_on_enter() {
    let (mut view, _tmp) = headings();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    let before = ok(&mut view, "view.info", json!({}))["cursor"].clone();
    key(&mut view, "/");
    insert(&mut view, "sched");
    key(&mut view, "enter");
    let after = ok(&mut view, "view.info", json!({}))["cursor"].clone();
    assert_ne!(before, after);
    assert_eq!(after, 9);
    // Closed.
    assert_eq!(
        dispatch(&mut view, "prompt.abort", json!({})).unwrap_err()["code"],
        1002
    );
}

#[test]
fn the_find_prompt_with_no_entry_found_keeps_the_prompt_open() {
    let (mut view, _tmp) = headings();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    key(&mut view, "/");
    insert(&mut view, "nothing like it");
    let error = dispatch(&mut view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002);
    ok(&mut view, "prompt.abort", json!({}));
}

#[test]
fn the_filter_prompt_narrows_the_pane_as_you_type_and_abort_clears_it() {
    let (mut view, _tmp) = headings();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    let whole = screen(&mut view);
    key(&mut view, "f");
    insert(&mut view, "risk");
    let narrowed = screen(&mut view);
    assert_ne!(narrowed, whole);
    assert!(!narrowed.iter().any(|row| row.contains("Schedule")));
    key(&mut view, "esc");
    assert!(screen(&mut view).iter().any(|row| row.contains("Schedule")));
}

#[test]
fn the_filter_prompt_keeps_the_filter_on_enter() {
    let (mut view, _tmp) = headings();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    key(&mut view, "f");
    insert(&mut view, "risk");
    key(&mut view, "enter");
    let shown = screen(&mut view);
    assert!(!shown.iter().any(|row| row.contains("Schedule")));
    assert!(shown.iter().any(|row| row.contains("RISK log")));
}

#[test]
fn find_and_filter_need_a_focused_pane() {
    let (mut view, _tmp) = headings();
    for kind in ["find", "filter"] {
        let error = dispatch(&mut view, "prompt.open", json!({"kind": kind})).unwrap_err();
        assert_eq!(error["code"], 1002, "{kind}");
    }
}

#[test]
fn with_line_numbers_the_highlight_covers_the_match_beside_the_gutter() {
    let (mut view, _tmp) = viewing_text("alpha\nbeta needle\ngamma\n", "plain.txt");
    ok(
        &mut view,
        "config.toggle",
        json!({"name": "view.line_numbers"}),
    );
    key(&mut view, "/");
    insert(&mut view, "needle");
    key(&mut view, "enter");
    let row = style_rows(&mut view)
        .into_iter()
        .find(|row| row.contains("needle"))
        .unwrap();
    let (marks, text) = row.split_once('|').unwrap();
    let start = text.find("needle").unwrap();
    let expected: String = (0..marks.len())
        .map(|x| {
            if (start..start + 6).contains(&x) {
                'R'
            } else {
                '.'
            }
        })
        .collect();
    assert_eq!(marks, expected, "{text:?}");
    assert!(text.starts_with("2 "), "{text:?}");
}

#[test]
fn the_prompt_keeps_the_keys_when_the_focus_changes_under_it() {
    let (mut view, _tmp) = headings();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    key(&mut view, "f");
    ok(&mut view, "pane.close", json!({"name": "toc"}));
    key(&mut view, "r");
    assert!(
        last_row(&mut view).ends_with("&r"),
        "{:?}",
        last_row(&mut view)
    );
    key(&mut view, "esc");
    assert!(!last_row(&mut view).starts_with('&'));
    // The keys are the document's again.
    // The first two steps down walk the cursor to the scroll margin.
    key(&mut view, "down");
    key(&mut view, "down");
    let before = top(&mut view);
    key(&mut view, "down");
    assert_ne!(top(&mut view), before);
}

#[test]
fn opening_the_command_prompt_does_not_clear_a_kept_filter() {
    let (mut view, _tmp) = headings();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    key(&mut view, "f");
    insert(&mut view, "risk");
    key(&mut view, "enter");
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    ok(&mut view, "prompt.abort", json!({}));
    let shown = screen(&mut view);
    assert!(
        !shown.iter().any(|row| row.contains("Schedule")),
        "{shown:?}"
    );
}

#[test]
fn reopening_a_search_the_same_way_keeps_the_session_and_its_origin() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "/");
    insert(&mut view, "mark");
    assert!(top(&mut view) > 0);
    ok(&mut view, "prompt.open", json!({"kind": "search"}));
    assert_eq!(top(&mut view), 0, "back at the start, nothing typed");
    assert_eq!(last_row(&mut view), "/");
    insert(&mut view, "mark");
    assert!(top(&mut view) > 0);
    key(&mut view, "esc");
    assert_eq!(top(&mut view), 0);
    assert_eq!(ok(&mut view, "view.info", json!({}))["cursor"], 1);
}

#[test]
fn reopening_a_search_the_other_way_looks_the_other_way() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "prompt.open",
        json!({"kind": "search", "direction": "forward"}),
    );
    ok(
        &mut view,
        "prompt.open",
        json!({"kind": "search", "direction": "backward"}),
    );
    assert!(last_row(&mut view).starts_with('?'));
    insert(&mut view, "mark");
    assert!(screen(&mut view).iter().any(|row| row.contains("markless")));
}

#[test]
fn a_search_opened_over_the_command_prompt_runs() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    ok(&mut view, "prompt.open", json!({"kind": "search"}));
    insert(&mut view, "mark");
    assert!(top(&mut view) > 0);
    ok(&mut view, "prompt.abort", json!({}));
    assert_eq!(top(&mut view), 0);
}

#[test]
fn a_search_opened_over_a_filter_starts_its_own_session() {
    let (mut view, _tmp) = headings();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    ok(&mut view, "prompt.open", json!({"kind": "filter"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    ok(&mut view, "prompt.open", json!({"kind": "search"}));
    insert(&mut view, "log");
    key(&mut view, "enter");
    assert_eq!(ok(&mut view, "view.info", json!({}))["cursor"], 13);
}

#[test]
fn an_edit_that_leaves_the_line_as_it_was_does_not_search_again() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "/");
    insert(&mut view, "mark");
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    let before = ok(&mut view, "view.info", json!({}));
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "move_char", "direction": "back"}),
    );
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
}

#[test]
fn accepting_an_empty_search_ends_it_where_it_started() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "/");
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    key(&mut view, "enter");
    assert_eq!(top(&mut view), 0);
    assert_eq!(
        dispatch(&mut view, "search.abort", json!({})).unwrap_err()["code"],
        1002,
        "no session is left"
    );
}

#[test]
fn accepting_an_empty_find_leaves_a_search_session_alone() {
    let (mut view, _tmp) = headings();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    ok(&mut view, "search.start", json!({"pattern": "risk"}));
    ok(&mut view, "prompt.open", json!({"kind": "find"}));
    key(&mut view, "enter");
    ok(&mut view, "search.abort", json!({}));
}
