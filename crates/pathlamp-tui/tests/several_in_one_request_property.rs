//! N commands in one request give the answers, the screen and the
//! session's place of the same N in N requests (release 2,
//! reload-then-command): random commands of the session and of the view,
//! split into requests at random places, against one request each. The
//! file has changed before the first of them, so a `doc.reload`, or a
//! `doc.close` and `doc.open`, brings a new text.
//!
//! Left out, as they differ for other reasons than the view catching up:
//! what is made by a job and collected at a loop turn (highlighting,
//! implicit links: the document has no URL, and token colours are not in
//! `view.render`'s text), and `generation` and `documents` of
//! `session.info`.

mod one_request_common;

use one_request_common::*;
use proptest::prelude::*;
use serde_json::{Value, json};

fn session_command() -> impl Strategy<Value = Command> {
    let line = 1..110usize;
    prop_oneof![
        3 => Just(("doc.reload", json!({}))),
        1 => Just(("doc.close", json!({}))),
        3 => Just(("doc.open", json!({"path": path()}))),
        1 => Just(("doc.open", json!({"path": "$D/o.json"}))),
        3 => line.prop_map(goto),
        2 => Just(("nav.back", json!({}))),
        1 => Just(("nav.forward", json!({}))),
        1 => Just(("mark.set", json!({"name": "a"}))),
        1 => Just(("mark.jump", json!({"name": "a"}))),
        2 => Just(("search.start", json!({"pattern": "para"}))),
        1 => Just(("search.next", json!({}))),
        1 => Just(("search.accept", json!({}))),
        1 => Just(("search.abort", json!({}))),
        1 => Just(("search.filter_lines", json!({"pattern": "para 2"}))),
        1 => Just(("help.open", json!({}))),
        1 => Just(("pane.open", json!({"name": "history"}))),
        1 => Just(("pane.close", json!({"name": "history"}))),
    ]
}

fn view_command() -> impl Strategy<Value = Command> {
    let lines = prop_oneof![Just("line"), Just("half_page"), Just("page")];
    let step = prop_oneof![Just("next"), Just("prev")];
    let target = prop_oneof![Just("block"), Just("heading")];
    prop_oneof![
        2 => (1..110usize)
            .prop_map(|n| ("view.goto", json!({"target": "line", "value": n}))),
        1 => Just(("view.goto", json!({"target": "bottom"}))),
        1 => (0..=100usize)
            .prop_map(|n| ("view.goto", json!({"target": "percent", "value": n}))),
        2 => (target, step)
            .prop_map(|(t, d)| ("view.goto", json!({"target": t, "direction": d}))),
        3 => (lines, -3..4i32)
            .prop_map(|(u, n)| ("view.scroll", json!({"unit": u, "count": n}))),
        1 => (1..110usize, 1..30usize)
            .prop_map(|(l, c)| ("view.cursor", json!({"line": l, "col": c}))),
        1 => Just(("view.cursor", json!({}))),
        1 => Just(("view.info", json!({}))),
        1 => Just(("view.render", json!({}))),
        1 => (-8..9i32).prop_map(|n| ("view.hscroll", json!({"count": n}))),
        1 => Just(("view.wrap", json!({}))),
    ]
}

/// The commands, and for each whether a new request starts after it.
fn commands() -> impl Strategy<Value = Vec<(Command, bool)>> {
    let command = prop_oneof![session_command(), view_command()];
    prop::collection::vec((command, prop::bool::weighted(0.25)), 2..8)
}

fn requests(commands: &[(Command, bool)]) -> Vec<usize> {
    let mut sizes = vec![0];
    for (at, (_, ends)) in commands.iter().enumerate() {
        *sizes.last_mut().unwrap() += 1;
        if *ends && at + 1 < commands.len() {
            sizes.push(0);
        }
    }
    sizes
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn commands_split_into_requests_anywhere_give_the_same(commands in commands()) {
        let sizes = requests(&commands);
        let commands: Vec<Command> = commands.into_iter().map(|(command, _)| command).collect();
        let setup = reading();
        let new = changed();
        let documents = documents();
        let alone = outcome(&documents, &setup, Some(&new), &commands, &vec![1; commands.len()]);
        let together = outcome(&documents, &setup, Some(&new), &commands, &sizes);
        let said: Vec<String> = commands.iter().map(|(m, p)| format!("{m} {p}")).collect();
        let said = format!("requests of {sizes:?}: {said:#?}");
        prop_assert_eq!(&alone.0, &together.0, "answers, {}", said);
        for name in ["screen", "view", "cursor", "session", "marks"] {
            let (wanted, got): (&Value, &Value) = (&alone.1[name], &together.1[name]);
            prop_assert_eq!(wanted, got, "{}, {}", name, said);
        }
    }
}
