//! `search.matches ranges=[…] index=false` (release 2,
//! marks-of-a-chopped-long-line): the matches in several ranges of the
//! document, in order and each once, for a client that shows parts of
//! long lines.

mod search_model;

use pathlamp_core::Session;
use search_model::{call, session};
use serde_json::{Value, json};
use tempfile::TempDir;

fn searching(text: &str, pattern: &str) -> (Session, TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-search-ranges-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("f.txt");
    std::fs::write(&path, text).unwrap();
    let mut session = session();
    call(&mut session, "doc.open", json!({ "path": path }));
    let params = json!({ "pattern": pattern, "mode": "regex" });
    call(&mut session, "search.start", params);
    (session, tmp)
}

fn range(start: usize, end: usize) -> Value {
    json!({ "start": { "offset": start }, "end": { "offset": end } })
}

/// The offsets of the matches in `ranges`.
fn found(session: &mut Session, ranges: Value) -> Vec<(u64, u64)> {
    let params = json!({ "ranges": ranges, "index": false });
    let found = call(session, "search.matches", params);
    let offset = |m: &Value, end: &str| m["range"][end]["offset"].as_u64().unwrap();
    found["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            assert!(m.get("index").is_none(), "{m}");
            (offset(m, "start"), offset(m, "end"))
        })
        .collect()
}

const TEXT: &str = "ab ab ab\nabab\nåb ab\n";

#[test]
fn the_matches_are_those_in_the_ranges_given() {
    let (mut session, _tmp) = searching(TEXT, "ab");

    let some = found(
        &mut session,
        json!([range(1, 2), range(5, 11), range(17, 20)]),
    );
    assert_eq!(some, [(0, 2), (6, 8), (9, 11), (18, 20)]);
    assert_eq!(found(&mut session, json!([])), []);
    assert_eq!(found(&mut session, json!([range(2, 3), range(5, 6)])), []);
    // Other ranges than the time before, of the same extent.
    assert_eq!(
        found(&mut session, json!([range(2, 4), range(5, 6)])),
        [(3, 5)]
    );

    // By line and column too, and ranges that touch.
    let by_line = json!([
        { "start": { "line": 1, "col": 1 }, "end": { "line": 1, "col": 3 } },
        { "start": { "line": 1, "col": 3 }, "end": { "line": 1, "col": 5 } },
        { "start": { "line": 3, "col": 4 }, "end": { "line": 3, "col": 5 } },
    ]);
    assert_eq!(found(&mut session, by_line), [(0, 2), (3, 5), (18, 20)]);
}

#[test]
fn a_match_in_two_of_the_ranges_is_given_once_with_its_whole_range() {
    let (mut session, _tmp) = searching(TEXT, "ab.*");
    let ranges = json!([range(1, 2), range(4, 5), range(7, 8), range(9, 10)]);

    assert_eq!(found(&mut session, ranges), [(0, 8), (9, 13)]);
}

fn refused(session: &mut Session, params: Value) -> (i32, String) {
    let error = session
        .dispatch("search.matches", params.clone())
        .expect_err(&params.to_string());
    (error.code(), error.kind().to_owned())
}

#[test]
fn ranges_out_of_order_or_that_overlap_are_invalid() {
    let (mut session, _tmp) = searching(TEXT, "ab");
    for ranges in [
        json!([range(5, 6), range(1, 2)]),
        json!([range(1, 4), range(3, 6)]),
        json!([range(1, 4), range(1, 4)]),
    ] {
        let error = refused(&mut session, json!({ "ranges": ranges, "index": false }));
        assert_eq!(error, (-32602, "doc.invalid_range".into()), "{ranges}");
    }
}

#[test]
fn ranges_with_an_index_or_with_a_range_are_invalid() {
    let (mut session, _tmp) = searching(TEXT, "ab");
    let ranges = json!([range(1, 2)]);
    for params in [
        json!({ "ranges": ranges }),
        json!({ "ranges": ranges, "index": true }),
        json!({ "ranges": ranges, "index": false, "range": range(1, 2) }),
        json!({ "ranges": [] }),
    ] {
        let error = refused(&mut session, params.clone());
        assert_eq!(error, (-32602, "doc.invalid_range".into()), "{params}");
    }
}

/// As for `range`.
#[test]
fn a_range_that_does_not_resolve_is_an_invalid_parameter() {
    let (mut session, _tmp) = searching(TEXT, "ab");
    for bad in [range(3, 2), range(0, 1000), range(15, 16)] {
        let params = json!({ "ranges": [range(0, 1), bad], "index": false });
        let error = refused(&mut session, params);
        assert_eq!(error, (-32602, "doc.invalid_range".into()), "{bad}");
    }

    let params = json!({ "ranges": [range(0, 1)], "index": false });
    let error = refused(&mut Session::new(), params);
    assert_eq!(error, (1001, "nav.no_document".into()));
}
