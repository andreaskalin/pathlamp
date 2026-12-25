//! What another client does to the view and the prompt while a key's command
//! waits for the search worker (keys-never-wait-for-a-search, release 2;
//! points 3 and 5 of its review): a move of the view wins as a jump does, and
//! an Enter that waits belongs to its prompt.

mod search_held_common;

use pathlamp_tui::Event;
use search_held_common::*;
use serde_json::{Value, json};

/// `/beta` accepted at line 2, then `n` and `j` held.
fn n_waits() -> Viewer {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    view.keys(&["n", "j"]);
    view.gate().wait_arrived(held + 1);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view
}

/// `/beta` typed and Enter, held.
fn enter_waits() -> Viewer {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.settle();
    view.close();
    view.type_keys("beta");
    view.keys(&["enter", "j"]);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view
}

fn line(method: &str, params: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string()
}

/// `method` wins over the `n` that waits: the cursor is on `line` for good.
fn wins_over_n(method: &str, params: Value, line: u64) {
    let mut view = n_waits();
    view.run(method, params);
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.line(), line);
    view.release();
    assert_eq!(view.line(), line, "neither `n` nor `j` ran");
}

#[test]
fn view_goto_wins_over_a_waiting_n() {
    wins_over_n("view.goto", json!({ "target": "line", "value": 7 }), 7);
}

#[test]
fn view_cursor_wins_over_a_waiting_n() {
    wins_over_n("view.cursor", json!({ "line": 6 }), 6);
}

#[test]
fn keys_fed_by_another_client_win_over_a_waiting_n() {
    wins_over_n("keys.feed", json!({ "keys": "j j j" }), 5);
}

#[test]
fn a_move_of_the_view_wins_over_a_waiting_enter() {
    let mut view = enter_waits();
    view.run("view.goto", json!({ "target": "line", "value": 7 }));
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert!(!view.prompt().starts_with('/'), "{:?}", view.prompt());
    view.release();
    assert_eq!(view.line(), 7);
}

#[test]
fn a_move_of_the_view_wins_while_the_view_waits_for_a_reload() {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.type_keys("beta");
    view.settle();
    view.close();
    view.reload(&format!("zz\n{TEXT}"));
    view.key("enter");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.run("view.goto", json!({ "target": "line", "value": 7 }));
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert!(!view.prompt().starts_with('/'), "{:?}", view.prompt());
}

/// What only looks, and what does not move the cursor, leaves the keys.
#[test]
fn a_command_that_moves_nothing_leaves_what_waits() {
    let mut view = n_waits();
    view.run("session.info", json!({}));
    view.run("view.redraw", json!({}));
    view.run("view.goto", json!({ "target": "line", "value": 2 }));
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.release();
    assert_eq!(view.line(), 4);
}

/// `/beta` and Enter wait while another client runs `commands`; then the
/// prompt shown starts with `shown`, and nothing was accepted.
fn ends_the_wait(commands: &[(&str, Value)], shown: &str) {
    let mut view = enter_waits();
    let history = view.history();
    for (method, params) in commands {
        view.run(method, params.clone());
    }
    let check = |view: &mut Viewer| {
        assert!(!view.shows("searching…"), "{:#?}", view.screen());
        assert_eq!(view.history(), history);
        assert_eq!(view.line(), 1);
        let prompt = view.prompt();
        match shown {
            "" => assert!(!prompt.starts_with(['/', ':']), "{prompt:?}"),
            _ => assert_eq!(prompt.trim_end(), shown),
        }
    };
    check(&mut view);
    view.release();
    check(&mut view);
}

#[test]
fn an_enter_ends_with_its_prompt_aborted_by_another_client() {
    ends_the_wait(&[("prompt.abort", json!({}))], "");
}

#[test]
fn an_enter_ends_with_its_search_aborted_by_another_client() {
    ends_the_wait(&[("search.abort", json!({}))], "");
}

#[test]
fn an_enter_does_not_accept_a_prompt_opened_since() {
    let open = |kind: &str| ("prompt.open", json!({ "kind": kind }));
    ends_the_wait(&[open("search")], "/");
    ends_the_wait(&[open("command")], ":");
    ends_the_wait(&[("prompt.abort", json!({})), open("command")], ":");
}

/// In one request, so that the loop sees the prompt open before and after.
#[test]
fn an_enter_does_not_accept_a_prompt_opened_in_one_request() {
    let mut view = enter_waits();
    let batch = format!(
        "[{},{}]",
        line("prompt.abort", json!({})),
        line("prompt.open", json!({ "kind": "command" }))
    );
    let (reply, answer) = std::sync::mpsc::channel();
    view.send(Event::Line { line: batch, reply });
    answer.recv_timeout(DEADLINE).unwrap();
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    view.release();
    assert_eq!(view.prompt().trim_end(), ":");
    assert_eq!(view.line(), 1);
}

/// The command prompt waits too, for the command in its line.
#[test]
fn a_waiting_command_line_ends_with_its_prompt() {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.key(":");
    view.type_keys("search.next");
    view.settle();
    view.close();
    view.key("enter");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.run("prompt.abort", json!({}));
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    view.release();
    assert_eq!(view.line(), 2);
    assert!(!view.shows("no prompt is open"), "{:#?}", view.screen());
}
