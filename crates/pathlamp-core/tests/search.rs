//! The incremental search session through the dispatcher:
//! `search.start`, `search.update`, `search.accept` and `search.abort`,
//! on `fixtures/markdown/idea-review.md`, where `markless` is on lines
//! 12, 31, 46, 63 and later.

use pathlamp_command::code;
use pathlamp_core::Session;
use proptest::prelude::*;
use serde_json::{Value, json};

fn fixture() -> String {
    let path = format!(
        "{}/../../fixtures/markdown/idea-review.md",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn error(session: &mut Session, method: &str, params: Value) -> (i32, String) {
    let e = session.dispatch(method, params).unwrap_err();
    (e.code(), e.kind().to_owned())
}

/// A session with the fixture open, the cursor on `line`, the view at
/// top line `top` scrolled `hscroll` columns.
fn at(line: usize, top: usize, hscroll: usize) -> Session {
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": fixture()}));
    call(
        &mut session,
        "nav.update",
        json!({"line": line, "top_line": top, "hscroll": hscroll}),
    );
    session
}

fn location(session: &mut Session) -> Value {
    call(session, "session.info", json!({}))["location"].clone()
}

fn match_line(result: &Value) -> Option<u64> {
    result["match"]["start"]["line"].as_u64()
}

#[test]
fn start_returns_the_first_match_and_moves_there() {
    let mut session = at(1, 1, 0);
    let result = call(&mut session, "search.start", json!({"pattern": "markless"}));
    assert_eq!(match_line(&result), Some(12));
    assert_eq!(result["match"]["start"]["col"], 31);
    assert_eq!(result["location"]["path"], fixture());
    assert_eq!(result["location"]["pos"], result["match"]["start"]);
    assert_eq!(result["wrapped"], false);
    assert_eq!(location(&mut session)["pos"], result["match"]["start"]);
}

#[test]
fn backward_finds_the_nearer_match_before_the_cursor() {
    let mut session = at(50, 40, 0);
    let forward = call(&mut session, "search.start", json!({"pattern": "markless"}));
    assert_eq!(match_line(&forward), Some(63));
    let mut session = at(50, 40, 0);
    let backward = call(
        &mut session,
        "search.start",
        json!({"pattern": "markless", "direction": "backward"}),
    );
    assert_eq!(match_line(&backward), Some(46));
}

#[test]
fn passing_the_end_of_the_document_is_reported() {
    let mut session = at(130, 120, 0);
    let result = call(&mut session, "search.start", json!({"pattern": "markless"}));
    assert_eq!(match_line(&result), Some(12));
    assert_eq!(result["wrapped"], true);
}

#[test]
fn no_match_leaves_the_cursor_where_it_was() {
    let mut session = at(50, 40, 2);
    let before = location(&mut session);
    let result = call(&mut session, "search.start", json!({"pattern": "zzzz"}));
    assert_eq!(result["match"], Value::Null);
    assert_eq!(location(&mut session), before);
}

#[test]
fn an_invalid_pattern_at_start_is_invalid_params() {
    let mut session = at(1, 1, 0);
    let (code, kind) = error(
        &mut session,
        "search.start",
        json!({"pattern": "(", "mode": "regex"}),
    );
    assert_eq!(code, code::INVALID_PARAMS);
    assert_eq!(kind, "search.invalid_pattern");
}

#[test]
fn start_with_no_document_is_not_found() {
    let mut session = Session::new();
    let (code, _) = error(&mut session, "search.start", json!({"pattern": "x"}));
    assert_eq!(code, code::NOT_FOUND);
}

#[test]
fn update_searches_again_from_where_the_search_started() {
    let mut session = at(50, 40, 0);
    call(&mut session, "search.start", json!({"pattern": "m"}));
    let result = call(
        &mut session,
        "search.update",
        json!({"pattern": "markless"}),
    );
    assert_eq!(result["pattern_valid"], true);
    assert_eq!(match_line(&result), Some(63));
    assert_eq!(location(&mut session)["pos"]["line"], 63);
}

#[test]
fn an_invalid_update_keeps_the_last_valid_match_and_says_so() {
    let mut session = at(50, 40, 0);
    let started = call(
        &mut session,
        "search.start",
        json!({"pattern": "markless", "mode": "regex"}),
    );
    let result = call(&mut session, "search.update", json!({"pattern": "("}));
    assert_eq!(result["pattern_valid"], false);
    assert_eq!(result["match"], started["match"]);
    assert_eq!(result["location"], started["location"]);
}

#[test]
fn update_does_not_push_history() {
    let mut session = at(50, 40, 0);
    let mut before = call(&mut session, "nav.history", json!({}));
    call(&mut session, "search.start", json!({"pattern": "m"}));
    let updated = call(
        &mut session,
        "search.update",
        json!({"pattern": "markless"}),
    );
    // The current entry has the cursor, which is on the match.
    before["entries"][0]["location"]["pos"] = updated["location"]["pos"].clone();
    assert_eq!(call(&mut session, "nav.history", json!({})), before);
}

#[test]
fn abort_restores_position_top_line_and_hscroll_exactly() {
    let mut session = at(50, 40, 7);
    let before = location(&mut session);
    assert_eq!(before["view"], json!({"top_line": 40, "hscroll": 7}));
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(
        &mut session,
        "search.update",
        json!({"pattern": "markless keeps"}),
    );
    let restored = call(&mut session, "search.abort", json!({}));
    assert_eq!(restored, before);
    assert_eq!(location(&mut session), before);
}

#[test]
fn accept_pushes_history_so_back_returns_to_where_the_search_started() {
    let mut session = at(50, 40, 7);
    let before = location(&mut session);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    let accepted = call(&mut session, "search.accept", json!({}));
    assert_eq!(accepted["pos"]["line"], 63);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back, before);
}

#[test]
fn accept_and_abort_end_the_session() {
    let mut session = at(50, 40, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    assert_eq!(
        error(&mut session, "search.update", json!({"pattern": "x"})).0,
        code::NOTHING_TO_DO
    );
    assert_eq!(
        error(&mut session, "search.abort", json!({})).0,
        code::NOTHING_TO_DO
    );
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.abort", json!({}));
    assert_eq!(
        error(&mut session, "search.accept", json!({})).0,
        code::NOTHING_TO_DO
    );
}

#[test]
fn accept_with_no_current_match_is_nothing_to_do() {
    let mut session = at(50, 40, 0);
    call(&mut session, "search.start", json!({"pattern": "zzzz"}));
    let (code, kind) = error(&mut session, "search.accept", json!({}));
    assert_eq!(code, code::NOTHING_TO_DO);
    assert_eq!(kind, "search.no_match");
}

#[test]
fn a_second_start_aborts_the_first_session() {
    let mut session = at(50, 40, 7);
    let before = location(&mut session);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    let second = call(
        &mut session,
        "search.start",
        json!({"pattern": "markless", "direction": "backward"}),
    );
    assert_eq!(
        match_line(&second),
        Some(46),
        "the second search starts from the restored cursor, not the first's match"
    );
    assert_eq!(call(&mut session, "search.abort", json!({})), before);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn updates_then_abort_leave_location_and_view_unchanged(
        line in 1usize..=138,
        top in 1usize..=138,
        hscroll in 0usize..20,
        backward in any::<bool>(),
        regex in any::<bool>(),
        patterns in proptest::collection::vec("[a-z()\\[*. ]{0,6}", 0..8),
    ) {
        let mut session = at(line, top, hscroll);
        let before = location(&mut session);
        let direction = if backward { "backward" } else { "forward" };
        let mode = if regex { "regex" } else { "plain" };
        call(
            &mut session,
            "search.start",
            json!({"pattern": "markless", "direction": direction, "mode": mode}),
        );
        for pattern in patterns {
            call(&mut session, "search.update", json!({"pattern": pattern}));
        }
        prop_assert_eq!(call(&mut session, "search.abort", json!({})), before.clone());
        prop_assert_eq!(location(&mut session), before);
    }
}

fn line_of(result: &Value) -> Option<u64> {
    result["pos"]["line"].as_u64()
}

#[test]
fn next_with_a_count_lands_on_the_nth_match_after_the_cursor() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    call(&mut session, "nav.update", json!({"line": 1}));
    let third = call(&mut session, "search.next", json!({"count": 3}));
    assert_eq!(line_of(&third), Some(31), "line 31 holds two matches");
    assert!(third["pos"]["col"].as_u64().unwrap() > 31, "the second one");
    assert_eq!(third["path"], fixture());
    assert_eq!(third["wrapped"], false);
    assert_eq!(location(&mut session)["pos"], third["pos"]);
}

#[test]
fn next_moves_from_the_cursor_not_from_the_last_match() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    call(&mut session, "nav.update", json!({"line": 100}));
    let result = call(&mut session, "search.next", json!({}));
    assert_eq!(line_of(&result), Some(102));
    let result = call(&mut session, "search.next", json!({}));
    assert_eq!(line_of(&result), Some(118));
}

#[test]
fn next_works_while_the_search_is_still_open() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    let result = call(&mut session, "search.next", json!({}));
    assert_eq!(line_of(&result), Some(31));
}

#[test]
fn prev_wraps_from_the_first_match_to_the_last() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    let result = call(&mut session, "search.prev", json!({}));
    assert_eq!(line_of(&result), Some(129));
    assert_eq!(result["wrapped"], true);
    let result = call(&mut session, "search.prev", json!({"count": 2}));
    assert_eq!(line_of(&result), Some(121));
    assert_eq!(result["wrapped"], false);
}

#[test]
fn next_past_the_last_match_wraps() {
    let mut session = at(125, 120, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    call(&mut session, "nav.update", json!({"line": 125}));
    let result = call(&mut session, "search.next", json!({"count": 2}));
    assert_eq!(line_of(&result), Some(12));
    assert_eq!(result["wrapped"], true);
}

#[test]
fn next_and_prev_before_any_pattern_are_nothing_to_do() {
    let mut session = at(1, 1, 0);
    for method in ["search.next", "search.prev"] {
        let (code, kind) = error(&mut session, method, json!({}));
        assert_eq!(code, code::NOTHING_TO_DO, "{method}");
        assert_eq!(kind, "search.no_pattern");
    }
}

#[test]
fn next_with_a_pattern_that_matches_nothing_is_nothing_to_do() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "zzzz"}));
    let (code, kind) = error(&mut session, "search.next", json!({}));
    assert_eq!(code, code::NOTHING_TO_DO);
    assert_eq!(kind, "search.no_match");
}

#[test]
fn next_keeps_the_options_of_the_last_search() {
    let mut session = at(1, 1, 0);
    call(
        &mut session,
        "search.start",
        json!({"pattern": "MARKLESS", "case": "sensitive"}),
    );
    let (code, _) = error(&mut session, "search.next", json!({}));
    assert_eq!(code, code::NOTHING_TO_DO, "no upper-case match exists");
}

#[test]
fn next_pushes_no_history() {
    let mut session = at(50, 40, 7);
    let before = location(&mut session);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    call(&mut session, "search.next", json!({}));
    call(&mut session, "search.next", json!({}));
    call(&mut session, "search.prev", json!({}));
    assert_eq!(call(&mut session, "nav.back", json!({})), before);
}

fn match_lines(result: &Value) -> Vec<u64> {
    result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["range"]["start"]["line"].as_u64().unwrap())
        .collect()
}

#[test]
fn matches_returns_the_matches_overlapping_the_range_with_their_index() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    let all = call(&mut session, "search.matches", json!({}));
    let lines = match_lines(&all);
    let mut distinct = lines.clone();
    distinct.dedup();
    assert_eq!(&distinct[..4], [12, 31, 46, 63]);
    let indexes: Vec<u64> = all["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["index"].as_u64().unwrap())
        .collect();
    assert_eq!(indexes, (0..lines.len() as u64).collect::<Vec<_>>());
    let some = call(
        &mut session,
        "search.matches",
        json!({"range": {"start": {"line": 30}, "end": {"line": 47}}}),
    );
    let in_range = match_lines(&some);
    assert!(in_range.iter().all(|l| (30..47).contains(l)));
    assert_eq!(in_range.first(), Some(&31));
    assert_eq!(in_range.last(), Some(&46));
    let first = lines.iter().position(|&l| l == 31).unwrap();
    assert_eq!(some["matches"][0]["index"], first);
    assert_eq!(
        in_range.len(),
        lines.iter().filter(|l| (30..47).contains(*l)).count()
    );
    let none = call(
        &mut session,
        "search.matches",
        json!({"range": {"start": {"line": 1}, "end": {"line": 2}}}),
    );
    assert_eq!(none, json!({"matches": []}));
}

#[test]
fn matches_without_a_search_is_empty_not_an_error() {
    let mut session = at(1, 1, 0);
    let result = call(&mut session, "search.matches", json!({}));
    assert_eq!(result, json!({"matches": []}));
    assert_eq!(
        error(
            &mut session,
            "search.matches",
            json!({"range": {"start": {"line": 3}, "end": {"line": 2}}})
        )
        .0,
        code::INVALID_PARAMS
    );
}

#[test]
fn matches_stay_after_accept_and_clear_empties_them_without_moving() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    let kept = call(&mut session, "search.matches", json!({}));
    assert!(!match_lines(&kept).is_empty());
    let before = call(&mut session, "session.info", json!({}));
    call(&mut session, "search.clear", json!({}));
    assert_eq!(
        call(&mut session, "search.matches", json!({})),
        json!({"matches": []})
    );
    assert_eq!(call(&mut session, "session.info", json!({})), before);
}

#[test]
fn clear_leaves_a_search_in_progress_to_accept_and_next_still_works() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.clear", json!({}));
    assert_eq!(
        call(&mut session, "search.matches", json!({})),
        json!({"matches": []})
    );
    let next = call(&mut session, "search.next", json!({}));
    assert_eq!(next["pos"]["line"], 31);
}

#[test]
fn abort_turns_highlighting_off() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.abort", json!({}));
    assert_eq!(
        call(&mut session, "search.matches", json!({})),
        json!({"matches": []})
    );
}

#[test]
fn clear_with_nothing_to_clear_is_fine() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.clear", json!({}));
}

/// The lines of the fixture that contain `markless`, ignoring case.
fn markless_lines() -> Vec<(usize, String)> {
    std::fs::read_to_string(fixture())
        .unwrap()
        .lines()
        .enumerate()
        .filter(|(_, l)| l.to_lowercase().contains("markless"))
        .map(|(i, l)| (i + 1, l.to_owned()))
        .collect()
}

#[test]
fn filter_lines_returns_a_results_document_with_an_entry_per_matching_line() {
    let mut session = Session::new();
    let result = call(
        &mut session,
        "search.filter_lines",
        json!({"path": fixture(), "pattern": "markless"}),
    );
    let expected = markless_lines();
    let document = &result["document"];
    assert_eq!(document["kind"], "results");
    let blocks = document["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), expected.len());
    let text = call(&mut session, "doc.text", json!({}));
    let shown: Vec<&str> = text["text"].as_str().unwrap().split('\n').collect();
    let wanted: Vec<&str> = expected.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(shown, wanted);
    for (block, (line, _)) in blocks.iter().zip(&expected) {
        assert_eq!(
            block["spans"][0]["link"]["target"],
            json!(format!("{}:{line}:1", fixture()))
        );
    }
    assert_eq!(call(&mut session, "doc.info", json!({}))["kind"], "results");
}

#[test]
fn following_a_filtered_entry_opens_the_source_at_its_line_and_pushes_history() {
    let mut session = Session::new();
    call(
        &mut session,
        "search.filter_lines",
        json!({"path": fixture(), "pattern": "markless"}),
    );
    let (line, _) = markless_lines()[2].clone();
    let result = call(&mut session, "nav.follow", json!({"link": "l3"}));
    assert_eq!(result["location"]["path"], json!(fixture()));
    assert_eq!(result["location"]["pos"]["line"], line);
    let back = call(&mut session, "nav.back", json!({}));
    assert!(back["path"].as_str().unwrap().starts_with("results:"));
}

#[test]
fn filtering_a_filtered_list_links_to_the_file_it_was_made_of() {
    let mut session = Session::new();
    call(
        &mut session,
        "search.filter_lines",
        json!({"path": fixture(), "pattern": "markless"}),
    );
    let (line, text) = markless_lines()[2].clone();
    let result = call(
        &mut session,
        "search.filter_lines",
        json!({"pattern": text, "mode": "plain", "case": "sensitive"}),
    );
    assert_eq!(
        result["document"]["blocks"][0]["spans"][0]["link"]["target"],
        json!(format!("{}:{line}:1", fixture()))
    );
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["location"]["path"], json!(fixture()));
    assert_eq!(followed["location"]["pos"]["line"], line);
}

#[test]
fn filter_lines_on_the_current_document_needs_no_path() {
    let mut session = at(1, 1, 0);
    let result = call(
        &mut session,
        "search.filter_lines",
        json!({"pattern": "markless"}),
    );
    assert_eq!(
        result["document"]["blocks"].as_array().unwrap().len(),
        markless_lines().len()
    );
}

#[test]
fn filter_lines_without_a_match_is_an_empty_results_document() {
    let mut session = Session::new();
    let result = call(
        &mut session,
        "search.filter_lines",
        json!({"path": fixture(), "pattern": "no such text anywhere"}),
    );
    assert_eq!(result["document"]["kind"], "results");
    assert_eq!(result["document"]["blocks"], json!([]));
}

#[test]
fn filter_lines_reuses_the_options_of_a_search_in_progress() {
    let mut session = at(1, 1, 0);
    call(
        &mut session,
        "search.start",
        json!({"pattern": "markless", "case": "sensitive"}),
    );
    let reused = call(
        &mut session,
        "search.filter_lines",
        json!({"path": fixture(), "pattern": "MARKLESS"}),
    );
    let explicit = call(
        &mut session,
        "search.filter_lines",
        json!({"path": fixture(), "pattern": "MARKLESS", "case": "insensitive"}),
    );
    assert_eq!(reused["document"]["blocks"].as_array().unwrap().len(), 0);
    assert_eq!(
        explicit["document"]["blocks"].as_array().unwrap().len(),
        markless_lines().len()
    );
}

#[test]
fn filter_lines_errors() {
    let mut session = Session::new();
    assert_eq!(
        error(&mut session, "search.filter_lines", json!({"pattern": "x"})).0,
        1001
    );
    assert_eq!(
        error(
            &mut session,
            "search.filter_lines",
            json!({"path": fixture(), "pattern": "(", "mode": "regex"})
        ),
        (-32602, "search.invalid_pattern".to_owned())
    );
}

#[test]
fn a_step_after_abort_highlights_the_matches_of_the_accepted_pattern() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    let accepted = call(&mut session, "search.matches", json!({}));
    assert!(!accepted["matches"].as_array().unwrap().is_empty());
    call(&mut session, "search.start", json!({"pattern": "the"}));
    call(&mut session, "search.abort", json!({}));
    assert_eq!(call(&mut session, "search.matches", json!({})), accepted);
    call(&mut session, "search.next", json!({}));
    assert_eq!(call(&mut session, "search.matches", json!({})), accepted);
}

#[test]
fn a_step_after_clear_highlights_the_matches_again() {
    let mut session = at(1, 1, 0);
    call(&mut session, "search.start", json!({"pattern": "markless"}));
    call(&mut session, "search.accept", json!({}));
    let before = call(&mut session, "search.matches", json!({}));
    call(&mut session, "search.clear", json!({}));
    assert_eq!(
        call(&mut session, "search.matches", json!({})),
        json!({"matches": []})
    );
    call(&mut session, "search.prev", json!({}));
    assert_eq!(call(&mut session, "search.matches", json!({})), before);
}

#[test]
fn a_failed_step_leaves_the_matches_as_they_were() {
    let mut session = at(1, 1, 0);
    error(&mut session, "search.next", json!({}));
    assert_eq!(
        call(&mut session, "search.matches", json!({})),
        json!({"matches": []})
    );
    call(&mut session, "search.start", json!({"pattern": "zzzz"}));
    error(&mut session, "search.next", json!({}));
    assert_eq!(
        call(&mut session, "search.matches", json!({})),
        json!({"matches": []})
    );
}
