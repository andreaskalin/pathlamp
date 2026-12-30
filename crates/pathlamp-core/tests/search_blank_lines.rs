//! The search commands go to the empty lines (release 2,
//! search-finds-empty-lines): a match of no character counts there, and is
//! the place where the line starts.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};
use tempfile::TempDir;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Lines 2, 5 and 6 are empty, line 4 has blanks.
const TEXT: &str = "one\n\ntwo\n   \n\n\nthree\n";

const ENDS: [&str; 2] = ["\n", "\r\n"];

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn temp() -> (TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-search-blank-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    (tmp, dir)
}

/// A session with `text` open, and its path.
fn opened(text: &str) -> (Session, TempDir, String) {
    let (tmp, dir) = temp();
    let path = dir.join("f.txt").to_string_lossy().into_owned();
    fs::write(&path, text).unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    (session, tmp, path)
}

/// The byte offset where line `line` of `text` starts; its lines end in LF.
fn start_of(text: &str, line: usize) -> usize {
    text.split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum()
}

fn regex(pattern: &str) -> Value {
    json!({ "pattern": pattern, "mode": "regex" })
}

/// The lines and the lengths in bytes of `ranges`, each a range or holding
/// one in `range`.
fn lines_of(ranges: &Value) -> Vec<(u64, u64)> {
    ranges
        .as_array()
        .unwrap()
        .iter()
        .map(|found| {
            let range = found.get("range").unwrap_or(found);
            let offset = |end: &str| range[end]["offset"].as_u64().unwrap();
            assert_eq!(range["start"]["col"], 1, "{range}");
            (
                range["start"]["line"].as_u64().unwrap(),
                offset("end") - offset("start"),
            )
        })
        .collect()
}

#[test]
fn text_search_gives_the_empty_lines() {
    for end in ENDS {
        let (mut session, _tmp, path) = opened(&TEXT.replace('\n', end));
        for (pattern, wanted) in [
            ("^$", &[(2, 0), (5, 0), (6, 0)][..]),
            (r"^\s*$", &[(2, 0), (4, 3), (5, 0), (6, 0)]),
        ] {
            let params = json!({ "path": path, "pattern": pattern, "mode": "regex" });

            let found = call(&mut session, "text.search", params);

            assert_eq!(lines_of(&found["ranges"]), wanted, "{pattern} {end:?}");
        }
    }
}

/// The line the cursor is on.
fn line(session: &mut Session) -> u64 {
    call(session, "session.info", json!({}))["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

/// `search.next` or `search.prev`: the line reached and whether it wrapped.
fn stepped(session: &mut Session, method: &str, count: usize) -> (u64, bool) {
    let at = call(session, method, json!({ "count": count }));
    assert_eq!(at["pos"]["col"], 1, "{at}");
    (
        at["pos"]["line"].as_u64().unwrap(),
        at["wrapped"].as_bool().unwrap(),
    )
}

#[test]
fn search_start_next_and_prev_go_over_the_empty_lines() {
    for end in ENDS {
        let (mut session, _tmp, _) = opened(&TEXT.replace('\n', end));

        let started = call(&mut session, "search.start", regex("^$"));
        assert_eq!(
            started["match"]["start"], started["match"]["end"],
            "{end:?}"
        );
        assert_eq!(started["match"]["start"]["line"], 2, "{end:?}");
        assert_eq!(started["location"]["pos"]["line"], 2, "{end:?}");
        call(&mut session, "search.accept", json!({}));
        assert_eq!(line(&mut session), 2);

        assert_eq!(stepped(&mut session, "search.next", 1), (5, false));
        assert_eq!(stepped(&mut session, "search.next", 1), (6, false));
        assert_eq!(stepped(&mut session, "search.next", 1), (2, true));
        assert_eq!(stepped(&mut session, "search.prev", 1), (6, true));
        assert_eq!(stepped(&mut session, "search.prev", 2), (2, false));
        assert_eq!(stepped(&mut session, "search.next", 2), (6, false));
        assert_eq!(stepped(&mut session, "search.next", 4), (2, true));
    }
}

#[test]
fn a_search_begun_on_an_empty_line_takes_it_forward_and_not_backward() {
    for (direction, wanted) in [("forward", 5), ("backward", 2)] {
        let (mut session, _tmp, _) = opened(TEXT);
        call(&mut session, "nav.update", json!({ "line": 5 }));
        let mut params = regex("^$");
        params["direction"] = json!(direction);

        let started = call(&mut session, "search.start", params);

        assert_eq!(started["match"]["start"]["line"], wanted, "{direction}");
    }
}

#[test]
fn search_matches_has_a_match_of_no_character_where_its_line_end_is() {
    for end in ENDS {
        let text = TEXT.replace('\n', end);
        let (mut session, _tmp, _) = opened(&text);
        call(&mut session, "search.start", regex("^$"));
        let second = text.split_inclusive('\n').next().unwrap().len();
        let range = |start: usize, end: usize| json!({ "start": { "offset": start }, "end": { "offset": end } });
        let mut matches = |params: Value| {
            let found = call(&mut session, "search.matches", params);
            found["matches"].clone()
        };

        let all = matches(json!({}));
        assert_eq!(lines_of(&all), [(2, 0), (5, 0), (6, 0)], "{end:?}");
        let indices: Vec<&Value> = all
            .as_array()
            .unwrap()
            .iter()
            .map(|m| &m["index"])
            .collect();
        assert_eq!(indices, [0, 1, 2]);

        // The bytes that hold the line's end, and the empty place itself.
        for (from, to) in [
            (second, second + 1),
            (second, second),
            (second - 1, second + 1),
        ] {
            let found = matches(json!({ "range": range(from, to) }));
            assert_eq!(lines_of(&found), [(2, 0)], "{from}..{to} {end:?}");
            assert_eq!(found[0]["index"], 0);
        }
        // Bytes that end where the line starts, and those after its end.
        for (from, to) in [(0, second), (second + end.len(), second + end.len() + 3)] {
            let found = matches(json!({ "range": range(from, to) }));
            assert_eq!(found, json!([]), "{from}..{to} {end:?}");
        }
        let fifth = start_of(&text, 5);
        let ranges = json!([range(second, second + 1), range(fifth, fifth)]);
        let found = matches(json!({ "ranges": ranges, "index": false }));
        assert_eq!(lines_of(&found), [(2, 0), (5, 0)], "{end:?}");
    }
}

/// The targets of the links of the document `path`.
fn targets(session: &mut Session, path: &str) -> Vec<String> {
    call(session, "doc.links", json!({ "path": path }))["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| link["target"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn filter_lines_gives_the_empty_lines_each_with_its_link() {
    for (text, lines) in [
        (TEXT, &[2, 5, 6][..]),
        // Only one, and it is all there is to show.
        ("a\n\nb\n", &[2]),
        // The last line of the source is one of them.
        ("a\n\n\n", &[2, 3]),
    ] {
        for end in ENDS {
            let (mut session, _tmp, path) = opened(&text.replace('\n', end));

            let filtered = call(&mut session, "search.filter_lines", regex("^$"));

            let id = filtered["document"]["path"].as_str().unwrap().to_owned();
            let wanted: Vec<String> = lines.iter().map(|l| format!("{path}:{l}:1")).collect();
            assert_eq!(targets(&mut session, &id), wanted, "{text:?} {end:?}");
        }
    }
}

/// A project with an empty line in two files and none in two others.
fn project(files: &[(&str, &str)]) -> (TempDir, String) {
    let (tmp, dir) = temp();
    fs::create_dir(dir.join(".git")).unwrap();
    for (name, text) in files {
        fs::write(dir.join(name), text).unwrap();
    }
    let dir = dir.to_string_lossy().into_owned();
    (tmp, dir)
}

/// What `search.tree` for `pattern` found: its result, and the targets of
/// the links to lines, each from the file's name on.
fn searched(root: &str, pattern: &str) -> (Value, Vec<String>) {
    let mut session = Session::new();
    let mut params = regex(pattern);
    params["path"] = json!(root);
    let handle = call(&mut session, "search.tree", params);
    let job = handle_job(&handle).unwrap().to_owned();
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let links = targets(&mut session, "results:search.tree")
        .iter()
        .map(|target| target.rsplit('/').next().unwrap().to_owned())
        .filter(|target| target.contains(':'))
        .collect();
    (result, links)
}

#[test]
fn the_tree_search_gives_the_empty_lines_of_files_read_line_by_line() {
    let (_tmp, root) = project(&[
        ("a.txt", "one\n\ntwo\n"),
        ("b.txt", "\r\n\r\nthree\r\n"),
        ("c.txt", "four\nfive\n"),
        ("d.txt", ""),
    ]);

    let (result, links) = searched(&root, "^$");

    assert_eq!(result["matches"], 3, "{result}");
    assert_eq!(links, ["a.txt:2:1", "b.txt:1:1", "b.txt:2:1"]);
}

/// A pattern that names a line end has each file read whole.
#[test]
fn the_tree_search_gives_the_empty_lines_of_files_read_whole() {
    for (end, pattern) in [("\n", r"foo\n|^$"), ("\r\n", r"foo\r\n|^$")] {
        let text = "\nfoo\n\nbar\n\n".replace('\n', end);
        let (_tmp, root) = project(&[("a.txt", &text), ("d.txt", "")]);

        let (result, links) = searched(&root, pattern);

        assert_eq!(result["matches"], 4, "{end:?} {result}");
        assert_eq!(
            links,
            ["a.txt:1:1", "a.txt:2:1", "a.txt:3:1", "a.txt:5:1"],
            "{end:?}"
        );
    }
}
