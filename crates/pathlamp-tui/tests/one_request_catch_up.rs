//! The view skips the catch-up between two commands of one request when
//! nothing happened that it has to see (release 2, reload-then-command).
//! Here is one case for each thing it has to see, against the same
//! commands one request each; and the events a request publishes are
//! those the separate requests publish.

mod one_request_common;

use one_request_common::*;
use pathlamp_core::Session;
use serde_json::json;

/// What the commands left, as commands of the same request see it.
fn seen() -> Vec<Command> {
    vec![
        ("view.render", json!({})),
        ("view.cursor", json!({})),
        ("keys.feed", json!({"keys": "j"})),
        ("session.info", json!({})),
        ("view.render", json!({})),
    ]
}

fn assert_seen(setup: &[Command], cases: Vec<Vec<Command>>) {
    let cases = cases.into_iter().map(|case| [case, seen()].concat());
    assert_all_as_one_by_one(setup, None, cases);
}

#[test]
fn an_option_set_is_seen() {
    let toggle = |name: &str| vec![("config.toggle", json!({ "name": name }))];
    let data = [("doc.open", json!({"path": "$D/o.json"}))];
    assert_seen(&data, vec![toggle("view.line_numbers")]);
    let code = [goto(text().lines().count() - 1)];
    assert_seen(&code, vec![toggle("view.code_line_numbers")]);
}

/// The help's key sheet has as many columns as fit beside the pane.
#[test]
fn a_new_width_is_seen() {
    let setup = [
        ("help.open", json!({})),
        ("pane.open", json!({"name": "toc"})),
        ("pane.focus", json!({"name": "document"})),
    ];
    let narrower = ("pane.resize", json!({"name": "toc", "width": 3}));
    assert_seen(&setup, vec![vec![narrower]]);
}

/// A document closed that is not the current one moves nothing, but takes
/// its entries out of the history the pane lists.
#[test]
fn an_event_that_moves_nothing_is_seen() {
    let setup = [
        ("help.open", json!({})),
        ("nav.back", json!({})),
        ("pane.open", json!({"name": "history"})),
    ];
    let close = ("doc.close", json!({"path": "help:keys"}));
    assert_seen(&setup, vec![vec![close]]);
}

#[test]
fn following_is_seen() {
    let start = ("user.follow", json!({"state": "start"}));
    assert_seen(&reading(), vec![vec![start]]);
}

/// A selection made in the document is not one of the record shown.
#[test]
fn a_selection_of_another_record_is_seen() {
    let table = "| a | b |\n|---|---|\n| one | two |\n| three | four |\n";
    let commands = [
        ("doc.reload", json!({})),
        ("view.goto", json!({"target": "line", "value": 3})),
        ("view.column", json!({})),
        ("sel.start", json!({})),
        ("view.record", json!({})),
        ("view.record_step", json!({"count": 1})),
        ("sel.get", json!({})),
    ];
    let cases = [commands.to_vec(), [commands.to_vec(), seen()].concat()];
    assert_all_as_one_by_one(&[], Some(table), cases);
}

#[test]
fn a_pane_that_takes_columns_or_the_focus_is_seen() {
    let pane = |method: &'static str, name: &str| (method, json!({ "name": name }));
    assert_seen(
        &[goto(40), ("help.open", json!({}))],
        vec![
            vec![pane("pane.open", "toc")],
            vec![pane("pane.open", "toc"), pane("pane.focus", "document")],
        ],
    );
    assert_seen(
        &reading(),
        vec![vec![pane("pane.open", "toc"), ("view.column", json!({}))]],
    );
}

/// The cursor mode turned on in the command prompt ends when the next
/// command runs, though that one changes nothing.
#[test]
fn a_prompt_opened_and_a_mode_turned_on_in_it_are_seen() {
    let prompt = ("prompt.open", json!({"kind": "command"}));
    assert_seen(
        &reading(),
        vec![
            vec![prompt.clone()],
            vec![prompt.clone(), ("view.column", json!({}))],
            vec![("view.column", json!({})), prompt],
        ],
    );
}

#[test]
fn a_selection_and_pending_keys_are_seen() {
    assert_seen(
        &reading(),
        vec![
            vec![("sel.start", json!({}))],
            vec![("view.column", json!({})), ("sel.start", json!({}))],
            vec![("keys.feed", json!({"keys": "g"}))],
        ],
    );
}

/// The next key is the hint's, and the question's.
#[test]
fn link_hints_and_a_question_are_seen() {
    let links = "See [web](https://example.com/x)\n\nand [more](https://example.com/y)\n";
    let ask = json!({"name": "nav.external_open", "value": "ask"});
    let next = json!({"target": "link", "direction": "next"});
    let setup = [("config.set", ask)];
    let read = ("doc.reload", json!({}));
    let cases = [
        vec![read.clone(), ("hints.show", json!({}))],
        vec![read, ("view.goto", next), ("view.follow", json!({}))],
    ];
    let cases = cases.map(|case| [case, seen()].concat());
    assert_all_as_one_by_one(&setup, Some(links), cases);
}

/// The column cursor starts on the first search mark of its line: of the
/// lines shown now, and of the search there is now.
#[test]
fn the_search_marks_are_those_of_the_place_the_cursor_mode_starts_at() {
    let column = ("view.column", json!({}));
    let search = ("search.start", json!({"pattern": "words"}));
    let accept = ("search.accept", json!({}));
    assert_seen(
        &reading(),
        vec![
            vec![
                search.clone(),
                accept.clone(),
                scroll_page(),
                column.clone(),
            ],
            vec![search.clone(), ("search.clear", json!({})), column],
            vec![
                search,
                accept,
                ("keys.feed", json!({"keys": "space v"})),
                ("view.cursor", json!({})),
            ],
        ],
    );
}

/// The same within one call, where a key ran the search's motion.
#[test]
fn a_cursor_mode_key_after_a_motion_key_starts_on_the_match_shown() {
    let mut viewer = Viewer::new(&documents(), &text());
    let search = [
        ("search.start", json!({"pattern": "words"})),
        ("search.accept", json!({})),
        ("keys.feed", json!({"keys": "space v"})),
        ("view.column", json!({"enabled": true})),
    ];
    viewer.run(&reading(), &[1; 2]);
    let answers = viewer.run(&search, &[1; 4]);
    assert_eq!(answers[3]["result"]["col"], 10, "{answers:#?}");
}

/// The breadcrumbs are those of the line the view moved to, also when a
/// script then tells the session another.
#[test]
fn a_line_a_script_tells_the_session_leaves_the_breadcrumbs() {
    let told = ("nav.update", json!({"line": 5, "top_line": 3}));
    assert_seen(&[], vec![vec![scroll_page(), scroll_page(), told]]);
}

#[test]
fn a_request_publishes_the_events_of_its_commands_one_by_one() {
    let commands = [
        ("doc.reload", json!({})),
        goto(30),
        ("doc.close", json!({})),
        ("doc.open", json!({"path": path()})),
        ("doc.open", json!({"path": "$D/o.json"})),
        ("nav.back", json!({})),
        ("help.open", json!({})),
        ("nav.back", json!({})),
    ];
    let documents = documents();
    let events = |requests: &[usize]| {
        let session = Session::with_extensions(&[pathlamp_tui::register]);
        let published = session.registry().bus().subscribe("*");
        let mut viewer = Viewer::with(&documents, &text(), session);
        viewer.write(&changed());
        published.try_iter().for_each(drop);
        viewer.run(&commands, requests);
        // Those of jobs come when their threads are done.
        let of_commands = ["doc.opened", "doc.closed", "doc.reloaded"];
        published
            .try_iter()
            .filter(|event| of_commands.contains(&event.name.as_str()))
            .map(|event| (event.name, event.data["path"].clone()))
            .collect::<Vec<_>>()
    };
    let together = events(&[commands.len()]);
    assert!(together.len() >= 4, "{together:?}");
    assert_eq!(together, events(&[1; 8]));
}
