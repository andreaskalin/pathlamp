//! History through the dispatcher: `nav.goto`, `nav.back`, `nav.forward`
//! and `nav.update`, on real files from `fixtures/`, and `doc.open`
//! seeding the history.

use pathlamp_command::code;
use pathlamp_core::Session;
use proptest::prelude::*;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

const A: &str = "markdown/prompt.md";
const B: &str = "markdown/idea-review.md";
const C: &str = "markdown/blocks.md";

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, name: &str) {
    call(session, "doc.open", json!({"path": fixture(name)}));
}

fn goto(session: &mut Session, name: &str, line: usize) -> Value {
    call(
        session,
        "nav.goto",
        json!({"path": fixture(name), "line": line}),
    )
}

fn place(location: &Value) -> (String, u64) {
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

fn at(name: &str, line: u64) -> (String, u64) {
    (fixture(name), line)
}

fn session_location(session: &mut Session) -> Value {
    call(session, "session.info", json!({}))["location"].clone()
}

fn generation(session: &mut Session) -> u64 {
    session.generation()
}

fn error(session: &mut Session, method: &str, params: Value) -> (i32, String) {
    let e = session.dispatch(method, params).unwrap_err();
    (e.code(), e.kind().to_owned())
}

#[test]
fn goto_moves_the_session_and_leaves_where_it_came_from_in_the_history() {
    let mut session = Session::new();
    open(&mut session, A);
    let before = generation(&mut session);
    let reached = goto(&mut session, B, 40);
    assert_eq!(place(&reached), at(B, 40));
    assert_eq!(reached["pos"]["col"], 1);
    assert_eq!(place(&session_location(&mut session)), at(B, 40));
    assert_eq!(session.current_document().unwrap().path, fixture(B));
    assert!(generation(&mut session) > before);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(A, 1));
}

#[test]
fn back_returns_and_forward_returns_to_where_goto_reached() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(A, 1));
    assert_eq!(place(&session_location(&mut session)), at(A, 1));
    assert_eq!(session.current_document().unwrap().path, fixture(A));
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(place(&forward), at(B, 40));
    assert_eq!(session.current_document().unwrap().path, fixture(B));
}

#[test]
fn back_and_forward_raise_the_generation() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    let g = generation(&mut session);
    call(&mut session, "nav.back", json!({}));
    assert!(generation(&mut session) > g);
    let g = generation(&mut session);
    call(&mut session, "nav.forward", json!({}));
    assert!(generation(&mut session) > g);
}

#[test]
fn back_restores_the_cursor_and_view_last_reported() {
    let mut session = Session::new();
    open(&mut session, A);
    call(
        &mut session,
        "nav.update",
        json!({"line": 30, "top_line": 25}),
    );
    goto(&mut session, B, 40);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(A, 30));
    assert_eq!(back["view"]["top_line"], 25);
    assert_eq!(back["view"]["hscroll"], 0);
    assert_eq!(session_location(&mut session), back);
}

#[test]
fn update_stores_the_position_and_view_without_a_history_entry_or_generation() {
    let mut session = Session::new();
    open(&mut session, A);
    let g = generation(&mut session);
    let result = call(
        &mut session,
        "nav.update",
        json!({"line": 12, "col": 3, "top_line": 10, "hscroll": 4}),
    );
    assert_eq!(result, json!({}));
    assert_eq!(generation(&mut session), g);
    let location = session_location(&mut session);
    assert_eq!(place(&location), at(A, 12));
    assert_eq!(location["pos"]["col"], 3);
    assert_eq!(location["view"], json!({"top_line": 10, "hscroll": 4}));
    // The only entry is still the seeded one: nothing to go back to.
    assert_eq!(
        error(&mut session, "nav.back", json!({})),
        (code::NOTHING_TO_DO, "nav.no_history".into())
    );
}

#[test]
fn update_by_offset_resolves_line_and_column() {
    let mut session = Session::new();
    open(&mut session, A);
    let line_two = std::fs::read_to_string(fixture(A))
        .unwrap()
        .find('\n')
        .unwrap()
        + 1;
    call(&mut session, "nav.update", json!({"offset": line_two}));
    let location = session_location(&mut session);
    assert_eq!(location["pos"]["line"], 2);
    assert_eq!(location["pos"]["offset"], line_two);
}

#[test]
fn update_keeps_what_it_is_not_given() {
    let mut session = Session::new();
    open(&mut session, A);
    call(
        &mut session,
        "nav.update",
        json!({"line": 9, "top_line": 5}),
    );
    call(&mut session, "nav.update", json!({"hscroll": 2}));
    let location = session_location(&mut session);
    assert_eq!(place(&location), at(A, 9));
    assert_eq!(location["view"], json!({"top_line": 5, "hscroll": 2}));
    call(&mut session, "nav.update", json!({"line": 11}));
    let location = session_location(&mut session);
    assert_eq!(place(&location), at(A, 11));
    assert_eq!(location["view"], json!({"top_line": 5, "hscroll": 2}));
}

#[test]
fn update_with_no_document_open_is_1001() {
    let mut session = Session::new();
    assert_eq!(
        error(&mut session, "nav.update", json!({"line": 1})),
        (code::NOT_FOUND, "nav.no_document".into())
    );
}

#[test]
fn update_rejects_a_position_that_disagrees_or_is_out_of_range() {
    let mut session = Session::new();
    open(&mut session, A);
    assert_eq!(
        error(&mut session, "nav.update", json!({"offset": 0, "line": 2})).0,
        code::INVALID_PARAMS
    );
    assert_eq!(
        error(&mut session, "nav.update", json!({"line": 100_000})).0,
        code::INVALID_PARAMS
    );
    assert_eq!(
        error(&mut session, "nav.update", json!({"top_line": 0})).0,
        code::INVALID_PARAMS
    );
    assert_eq!(place(&session_location(&mut session)), at(A, 1));
}

#[test]
fn doc_open_seeds_the_history_so_back_returns_to_the_opened_document() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 1);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(A, 1));
}

#[test]
fn doc_open_of_another_document_is_a_jump_once_the_history_has_entries() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    open(&mut session, C);
    // C is an entry of its own: B's entry is kept, A is two steps back
    // and there is nothing further.
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(B, 40));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(A, 1));
    assert_eq!(
        error(&mut session, "nav.back", json!({})).0,
        code::NOTHING_TO_DO
    );
    let forward = call(&mut session, "nav.forward", json!({"count": 2}));
    assert_eq!(place(&forward), at(C, 1));
}

#[test]
fn back_moves_count_entries_in_one_call_or_nothing_at_all() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 10);
    goto(&mut session, C, 20);
    let g = generation(&mut session);
    assert_eq!(
        error(&mut session, "nav.back", json!({"count": 3})),
        (code::NOTHING_TO_DO, "nav.no_history".into())
    );
    assert_eq!(generation(&mut session), g);
    assert_eq!(place(&session_location(&mut session)), at(C, 20));
    let back = call(&mut session, "nav.back", json!({"count": 2}));
    assert_eq!(place(&back), at(A, 1));
    let forward = call(&mut session, "nav.forward", json!({"count": 2}));
    assert_eq!(place(&forward), at(C, 20));
}

#[test]
fn a_negative_count_goes_the_other_way() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 10);
    let back = call(&mut session, "nav.forward", json!({"count": -1}));
    assert_eq!(place(&back), at(A, 1));
    let forward = call(&mut session, "nav.back", json!({"count": -1}));
    assert_eq!(place(&forward), at(B, 10));
}

#[test]
fn back_and_forward_with_no_history_are_1002() {
    let mut session = Session::new();
    for method in ["nav.back", "nav.forward"] {
        assert_eq!(
            error(&mut session, method, json!({})),
            (code::NOTHING_TO_DO, "nav.no_history".into())
        );
    }
}

#[test]
fn goto_after_back_discards_the_forward_entries() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 10);
    goto(&mut session, C, 20);
    call(&mut session, "nav.back", json!({}));
    goto(&mut session, A, 50);
    assert_eq!(
        error(&mut session, "nav.forward", json!({})),
        (code::NOTHING_TO_DO, "nav.no_history".into())
    );
    assert_eq!(place(&call(&mut session, "nav.back", json!({}))), at(B, 10));
}

#[test]
fn going_to_the_same_path_and_line_twice_stores_one_entry() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 10);
    goto(&mut session, B, 10);
    assert_eq!(place(&call(&mut session, "nav.back", json!({}))), at(A, 1));
    assert_eq!(
        error(&mut session, "nav.back", json!({})).0,
        code::NOTHING_TO_DO
    );
}

#[test]
fn goto_without_a_position_goes_to_the_start_and_opens_the_document() {
    let mut session = Session::new();
    let reached = call(&mut session, "nav.goto", json!({"path": fixture(B)}));
    assert_eq!(place(&reached), at(B, 1));
    assert_eq!(reached["pos"]["offset"], 0);
    let documents = call(&mut session, "doc.list", json!({}))["documents"].clone();
    assert_eq!(documents.as_array().unwrap().len(), 1);
}

#[test]
fn goto_accepts_a_relative_path_and_keys_it_absolute() {
    let mut session = Session::new();
    let reached = call(
        &mut session,
        "nav.goto",
        json!({"path": "../../fixtures/markdown/prompt.md", "line": 2, "col": 2}),
    );
    assert_eq!(place(&reached), at(A, 2));
    assert_eq!(reached["pos"]["col"], 2);
}

#[test]
fn goto_errors_change_nothing() {
    let mut session = Session::new();
    open(&mut session, A);
    let g = generation(&mut session);
    assert_eq!(
        error(
            &mut session,
            "nav.goto",
            json!({"path": "/no/such/file.md"})
        )
        .0,
        code::NOT_FOUND
    );
    assert_eq!(
        error(
            &mut session,
            "nav.goto",
            json!({"path": fixture(B), "line": 100_000})
        )
        .0,
        code::INVALID_PARAMS
    );
    assert_eq!(generation(&mut session), g);
    assert_eq!(place(&session_location(&mut session)), at(A, 1));
    let documents = call(&mut session, "doc.list", json!({}))["documents"].clone();
    assert_eq!(documents.as_array().unwrap().len(), 1);
}

#[test]
fn back_reopens_a_document_that_was_closed() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 10);
    call(&mut session, "doc.close", json!({"path": fixture(A)}));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(A, 1));
    assert_eq!(session.current_document().unwrap().path, fixture(A));
}

#[derive(Debug, Clone)]
enum Op {
    Goto(usize, usize),
    Back(i64),
    Forward(i64),
}

const FILES: [&str; 3] = [A, B, C];

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0..3usize, 1..20usize).prop_map(|(f, l)| Op::Goto(f, l)),
        (1..3i64).prop_map(Op::Back),
        (1..3i64).prop_map(Op::Forward),
    ]
}

/// Runs `ops` after opening A; back and forward past the ends fail
/// with 1002 and are otherwise ignored.
fn run(session: &mut Session, ops: &[Op]) {
    open(session, A);
    for op in ops {
        let result = match *op {
            Op::Goto(f, l) => {
                session.dispatch("nav.goto", json!({"path": fixture(FILES[f]), "line": l}))
            }
            Op::Back(n) => session.dispatch("nav.back", json!({"count": n})),
            Op::Forward(n) => session.dispatch("nav.forward", json!({"count": n})),
        };
        if let Err(e) = result {
            assert_eq!(e.code(), code::NOTHING_TO_DO, "{op:?}: {e:?}");
        }
    }
}

/// How many `nav.back` calls succeed from here, restoring the session
/// afterwards with as many `nav.forward` calls.
fn depth_back(session: &mut Session) -> usize {
    let mut n = 0;
    while session.dispatch("nav.back", json!({})).is_ok() {
        n += 1;
    }
    for _ in 0..n {
        call(session, "nav.forward", json!({}));
    }
    n
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn back_then_as_many_forwards_returns_to_the_location_held_before(
        ops in prop::collection::vec(op(), 0..15),
        n in 1..4usize,
    ) {
        let mut session = Session::new();
        run(&mut session, &ops);
        let n = n.min(depth_back(&mut session));
        let before = session_location(&mut session);
        for _ in 0..n {
            call(&mut session, "nav.back", json!({}));
        }
        for _ in 0..n {
            call(&mut session, "nav.forward", json!({}));
        }
        prop_assert_eq!(session_location(&mut session), before);
    }

    #[test]
    fn goto_after_back_discards_every_entry_ahead(
        ops in prop::collection::vec(op(), 0..15),
        n in 1..4usize,
        file in 0..3usize,
        line in 1..20usize,
    ) {
        let mut session = Session::new();
        run(&mut session, &ops);
        let n = n.min(depth_back(&mut session));
        for _ in 0..n {
            call(&mut session, "nav.back", json!({}));
        }
        goto(&mut session, FILES[file], line);
        let forward = session.dispatch("nav.forward", json!({})).unwrap_err();
        prop_assert_eq!(forward.code(), code::NOTHING_TO_DO);
        prop_assert_eq!(forward.kind(), "nav.no_history");
    }
}

fn history(session: &mut Session) -> Value {
    call(session, "nav.history", json!({}))
}

fn stack(history: &Value) -> Vec<(u64, String, u64)> {
    history["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let (path, line) = place(&e["location"]);
            (e["index"].as_u64().unwrap(), path, line)
        })
        .collect()
}

#[test]
fn history_lists_what_goto_pushed_and_the_current_index() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    goto(&mut session, C, 7);
    let history = history(&mut session);
    assert_eq!(history["index"], 2);
    assert_eq!(
        stack(&history),
        [(0, fixture(A), 1), (1, fixture(B), 40), (2, fixture(C), 7)]
    );
}

#[test]
fn history_follows_back_and_keeps_the_entries_ahead() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    call(&mut session, "nav.back", json!({}));
    let history = history(&mut session);
    assert_eq!(history["index"], 0);
    assert_eq!(history["entries"].as_array().unwrap().len(), 2);
}

#[test]
fn history_gives_the_current_entry_where_the_cursor_is() {
    let mut session = Session::new();
    goto(&mut session, A, 1);
    goto(&mut session, B, 2);
    call(&mut session, "nav.update", json!({"line": 3, "col": 1}));
    let entries = [(0, A, 1), (1, B, 3)].map(|(index, name, line)| (index, fixture(name), line));
    assert_eq!(stack(&history(&mut session)), entries);
    assert_eq!(
        history(&mut session)["entries"][1]["location"]["pos"],
        session_location(&mut session)["pos"]
    );
    call(&mut session, "nav.back", json!({}));
    assert_eq!(stack(&history(&mut session)), entries);
}

/// A search that is typed moves the cursor, and given up puts it back.
#[test]
fn history_gives_the_current_entry_where_a_search_being_typed_is() {
    let mut session = Session::new();
    goto(&mut session, B, 50);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    let (_, line) = place(&session_location(&mut session));
    assert_ne!(line, 50);
    assert_eq!(stack(&history(&mut session)), [(0, fixture(B), line)]);
    call(&mut session, "search.abort", json!({}));
    assert_eq!(stack(&history(&mut session)), [(0, fixture(B), 50)]);
}

#[test]
fn history_is_empty_with_nothing_open() {
    let mut session = Session::new();
    let history = history(&mut session);
    assert_eq!(history["entries"], json!([]));
    assert_eq!(history["index"], 0);
}

#[test]
fn jump_moves_to_the_oldest_entry_and_returns_its_location() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    goto(&mut session, C, 7);
    let g = generation(&mut session);
    let reached = call(&mut session, "nav.jump", json!({"index": 0}));
    assert_eq!(place(&reached), at(A, 1));
    assert_eq!(place(&session_location(&mut session)), at(A, 1));
    assert_eq!(session.current_document().unwrap().path, fixture(A));
    assert!(generation(&mut session) > g);
    assert_eq!(history(&mut session)["index"], 0);
}

#[test]
fn jump_records_the_location_left_and_forward_continues_from_there() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    goto(&mut session, C, 7);
    call(&mut session, "nav.update", json!({"line": 9}));
    call(&mut session, "nav.jump", json!({"index": 1}));
    assert_eq!(stack(&history(&mut session))[2], (2, fixture(C), 9));
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(place(&forward), at(C, 9));
}

#[test]
fn jump_out_of_range_is_1001_no_such_index_and_changes_nothing() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    goto(&mut session, C, 7);
    let g = generation(&mut session);
    assert_eq!(
        error(&mut session, "nav.jump", json!({"index": 99})),
        (code::NOT_FOUND, "nav.no_such_index".into())
    );
    assert_eq!(generation(&mut session), g);
    assert_eq!(history(&mut session)["index"], 2);
    assert_eq!(
        error(&mut session, "nav.jump", json!({"index": 3})).1,
        "nav.no_such_index"
    );
}

#[test]
fn jump_with_an_empty_history_is_no_such_index() {
    let mut session = Session::new();
    assert_eq!(
        error(&mut session, "nav.jump", json!({"index": 0})),
        (code::NOT_FOUND, "nav.no_such_index".into())
    );
}

#[test]
fn jump_removes_no_entries() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    goto(&mut session, C, 7);
    let before = history(&mut session)["entries"].as_array().unwrap().len();
    call(&mut session, "nav.jump", json!({"index": 0}));
    call(&mut session, "nav.jump", json!({"index": 1}));
    let after = history(&mut session)["entries"].as_array().unwrap().len();
    assert_eq!((before, after), (3, 3));
}

#[test]
fn jump_reopens_a_document_that_was_closed() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    call(&mut session, "doc.close", json!({"path": fixture(A)}));
    let reached = call(&mut session, "nav.jump", json!({"index": 0}));
    assert_eq!(place(&reached), at(A, 1));
    assert_eq!(session.current_document().unwrap().path, fixture(A));
}

/// The two rows of a view are the client's: kept as given, listed as
/// given, not listed when they are not.
#[test]
fn the_rows_of_the_view_are_kept_with_the_top_line_they_came_with() {
    let mut session = Session::new();
    open(&mut session, A);
    let view = |session: &mut Session| session_location(session)["view"].clone();
    call(
        &mut session,
        "nav.update",
        json!({"line": 9, "top_line": 7, "hscroll": 0, "top_row": 2, "cursor_row": 5}),
    );
    let given = json!({"top_line": 7, "hscroll": 0, "top_row": 2, "cursor_row": 5});
    assert_eq!(view(&mut session), given);

    call(&mut session, "nav.update", json!({"line": 10}));
    call(
        &mut session,
        "nav.update",
        json!({"top_row": 3, "cursor_row": 1}),
    );
    assert_eq!(view(&mut session), given, "ignored without a top line");

    goto(&mut session, B, 3);
    assert_eq!(view(&mut session), Value::Null);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["view"], given);

    call(&mut session, "nav.update", json!({"top_line": 7}));
    assert_eq!(
        view(&mut session),
        json!({"top_line": 7, "hscroll": 0}),
        "of the top line reported before"
    );
}

/// Places that differ in the rows of the view only are one place.
#[test]
fn a_jump_to_the_line_the_cursor_is_on_adds_no_entry_whatever_rows_were_reported() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, A, 9);
    let rows = json!({"top_line": 7, "top_row": 2, "cursor_row": 5});
    call(&mut session, "nav.update", rows);
    goto(&mut session, A, 9);
    let list = call(&mut session, "nav.history", json!({}));
    assert_eq!(list["entries"].as_array().unwrap().len(), 2);
}
