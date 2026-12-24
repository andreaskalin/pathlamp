//! The outline of a JSON or XML document (code 6, format-outline):
//! `doc.outline` lists its keys or elements from the data's structure,
//! as headings of kind `section`. They are not symbols. A large document's outline
//! is made by a job: `complete` is false until it is done, and
//! `sym.upgraded` then carries it.

use std::fs;
use std::sync::{Arc, Condvar, Mutex};

use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn write(dir: &tempfile::TempDir, name: &str, text: &str) -> String {
    let path = dir.path().join(name);
    fs::write(&path, text).unwrap();
    fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn temp() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("pathlamp-data-outline-")
        .tempdir()
        .unwrap()
}

fn opened(path: &str) -> Session {
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": path}));
    session
}

fn outline(session: &mut Session) -> Value {
    call(session, "doc.outline", json!({}))
}

/// `(level, text)` of each heading.
fn shape(outline: &Value) -> Vec<(u64, String)> {
    outline["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            (
                h["level"].as_u64().unwrap(),
                h["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn pairs(list: &[(u64, &str)]) -> Vec<(u64, String)> {
    list.iter().map(|(l, t)| (*l, (*t).to_owned())).collect()
}

const COMPACT: &str = r#"{"name":"demo","version":"1.0","deps":{"a":1,"b":{"deep":true}},"list":[{"id":1},{"id":2}]}"#;

fn indented() -> String {
    r#"{
  "name": "demo",
  "version": "1.0",
  "deps": {
    "a": 1,
    "b": {
      "deep": true
    }
  },
  "list": [
    {
      "id": 1
    },
    {
      "id": 2
    }
  ]
}
"#
    .to_owned()
}

#[test]
fn a_json_documents_keys_are_its_headings_with_the_location_of_each_key() {
    let dir = temp();
    let path = write(&dir, "package.json", COMPACT);
    let mut session = opened(&path);
    let result = outline(&mut session);
    assert_eq!(result["complete"], json!(true));
    assert_eq!(
        shape(&result),
        pairs(&[
            (1, "name"),
            (1, "version"),
            (1, "deps"),
            (2, "a"),
            (2, "b"),
            (3, "deep"),
            (1, "list"),
            (2, "[0]"),
            (3, "id"),
            (2, "[1]"),
            (3, "id"),
        ])
    );
    for heading in result["headings"].as_array().unwrap() {
        assert_eq!(heading["kind"], json!("section"), "{heading}");
        assert_eq!(heading["location"]["path"], json!(path));
        let offset = heading["location"]["pos"]["offset"].as_u64().unwrap() as usize;
        let text = heading["text"].as_str().unwrap();
        if !text.starts_with('[') {
            assert!(
                COMPACT[offset..].starts_with(&format!("\"{text}\"")),
                "{heading}"
            );
        }
    }
}

#[test]
fn the_indented_twin_has_the_same_headings_on_their_own_lines() {
    let dir = temp();
    let twin = indented();
    let path = write(&dir, "pretty.json", &twin);
    let mut session = opened(&path);
    let result = outline(&mut session);
    let one = write(&dir, "one.json", COMPACT);
    let mut other = opened(&one);
    assert_eq!(shape(&result), shape(&outline(&mut other)));
    let lines: Vec<u64> = result["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["location"]["pos"]["line"].as_u64().unwrap())
        .collect();
    assert!(lines.windows(2).all(|w| w[0] < w[1]), "{lines:?}");
    let first = twin
        .lines()
        .nth(usize::try_from(lines[0]).unwrap() - 1)
        .unwrap();
    assert!(first.contains("\"name\""), "{first}");
}

#[test]
fn the_option_outline_depth_limits_the_headings() {
    let dir = temp();
    let path = write(&dir, "package.json", COMPACT);
    let mut session = opened(&path);
    call(
        &mut session,
        "config.set",
        json!({"name": "format.outline_depth", "value": 1}),
    );
    assert_eq!(
        shape(&outline(&mut session)),
        pairs(&[(1, "name"), (1, "version"), (1, "deps"), (1, "list")])
    );
    call(
        &mut session,
        "config.set",
        json!({"name": "format.outline_depth", "value": 4}),
    );
    assert_eq!(
        outline(&mut session)["headings"].as_array().unwrap().len(),
        11
    );
}

#[test]
fn a_name_that_comes_twice_gets_a_slug_that_is_its_own() {
    let dir = temp();
    let path = write(&dir, "d.json", r#"[{"id":1},{"id":2}]"#);
    let mut session = opened(&path);
    let result = outline(&mut session);
    let slugs: Vec<&str> = result["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["slug"].as_str().unwrap())
        .collect();
    assert_eq!(slugs, ["[0]", "id", "[1]", "id-1"]);
}

#[test]
fn array_elements_are_listed_by_position_and_a_long_file_ends_with_how_many_are_left() {
    let dir = temp();
    let items: Vec<String> = (0..1_500).map(|n| format!("{{\"n\":{n}}}")).collect();
    let path = write(&dir, "list.json", &format!("[{}]", items.join(",\n")));
    let mut session = opened(&path);
    let result = outline(&mut session);
    let headings = shape(&result);
    assert_eq!(headings[0], (1, "[0]".to_owned()));
    assert_eq!(headings[1], (2, "n".to_owned()));
    assert_eq!(headings[2], (1, "[1]".to_owned()));
    assert_eq!(headings.len(), 2_001);
    assert_eq!(headings[2_000].1, "… 1000 more");
    let last = &result["headings"][2_000]["location"]["pos"];
    assert_eq!(last["line"], json!(1_001), "{last}");
}

#[test]
fn an_xml_documents_elements_are_its_headings() {
    let dir = temp();
    let text = "<?xml version=\"1.0\"?>\n<library>\n  <book id=\"1\">\n    <title>One</title>\n  </book>\n  <book/>\n</library>\n";
    let path = write(&dir, "books.xml", text);
    let mut session = opened(&path);
    let result = outline(&mut session);
    assert_eq!(result["complete"], json!(true));
    assert_eq!(
        shape(&result),
        pairs(&[(1, "library"), (2, "book"), (3, "title"), (2, "book")])
    );
    let lines: Vec<u64> = result["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["location"]["pos"]["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [2, 3, 4, 6]);
    assert_eq!(result["headings"][0]["kind"], json!("section"));
}

#[test]
fn invalid_json_json_lines_and_a_text_file_have_no_headings_and_are_complete() {
    let dir = temp();
    for (name, text) in [
        ("bad.json", "{\"a\":1,"),
        ("log.jsonl", "{\"a\":1}\n{\"b\":2}\n"),
        ("notes.txt", "just some notes\n"),
    ] {
        let path = write(&dir, name, text);
        let mut session = opened(&path);
        assert_eq!(
            outline(&mut session),
            json!({"headings": [], "complete": true}),
            "{name}"
        );
    }
}

#[test]
fn the_symbol_commands_and_the_project_index_hold_no_key() {
    let dir = temp();
    let path = write(&dir, "package.json", COMPACT);
    write(&dir, "main.rs", "fn version() {}\n");
    let mut session = opened(&path);
    assert!(!shape(&outline(&mut session)).is_empty());
    let symbols = call(&mut session, "sym.outline", json!({}));
    assert_eq!(symbols["symbols"], json!([]), "{symbols}");
    fs::create_dir(dir.path().join(".git")).unwrap();
    let handle = call(
        &mut session,
        "sym.index",
        json!({"path": dir.path().to_str().unwrap()}),
    );
    session
        .wait_job(handle["job"].as_str().unwrap(), None)
        .unwrap();
    let found = call(&mut session, "sym.search", json!({"name": "version"}));
    let hits = found.to_string();
    assert!(!hits.contains("package.json"), "{hits}");
    assert!(
        session
            .dispatch("sym.definition", json!({"name": "deps"}))
            .is_err()
    );
}

/// More than `INLINE_BYTES` (256 KiB), as indented lines.
fn large() -> String {
    let items: Vec<String> = (0..12_000)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    let text = format!("[\n{}\n]\n", items.join(",\n"));
    assert!(text.len() > 256 * 1024, "{}", text.len());
    text
}

#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn wait(&self) {
        let (open, changed) = &*self.0;
        let mut open = open.lock().unwrap();
        while !*open {
            open = changed.wait(open).unwrap();
        }
    }

    fn open(&self) {
        let (open, changed) = &*self.0;
        *open.lock().unwrap() = true;
        changed.notify_all();
    }
}

fn outline_jobs(session: &mut Session) -> Vec<String> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == "doc.data_outline")
        .map(|j| j["job"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_large_documents_outline_is_incomplete_at_once_and_sym_upgraded_carries_it() {
    let dir = temp();
    let path = write(&dir, "big.json", &large());
    let mut session = Session::new();
    let gate = Gate::default();
    let at = gate.clone();
    session.hold_outlining(move || at.wait());
    let upgraded = session.registry().bus().subscribe("sym.upgraded");
    call(&mut session, "doc.open", json!({"path": path}));
    assert_eq!(
        outline(&mut session),
        json!({"headings": [], "complete": false})
    );
    // Asked again, the same job, not another.
    assert_eq!(
        outline(&mut session),
        json!({"headings": [], "complete": false})
    );
    let jobs = outline_jobs(&mut session);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    assert_eq!(upgraded.try_iter().count(), 0);
    gate.open();
    session.wait_job(&jobs[0], None).unwrap();
    let events: Vec<_> = upgraded.try_iter().collect();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].data["query"]["path"], json!(path));
    let carried = &events[0].data["result"];
    let now = outline(&mut session);
    assert_eq!(now["complete"], json!(true));
    assert_eq!(carried, &now);
    let headings = shape(&now);
    assert_eq!(headings.len(), 2_001);
    assert_eq!(headings[0], (1, "[0]".to_owned()));
    assert_eq!(headings[2_000].1, "… 34000 more");
}

#[test]
fn a_reload_cancels_the_job_of_the_old_revision() {
    let dir = temp();
    let path = write(&dir, "big.json", &large());
    let mut session = Session::new();
    let gate = Gate::default();
    let at = gate.clone();
    session.hold_outlining(move || at.wait());
    call(&mut session, "doc.open", json!({"path": path}));
    outline(&mut session);
    fs::write(&path, r#"{"small":1}"#).unwrap();
    call(&mut session, "doc.reload", json!({"path": path}));
    gate.open();
    assert_eq!(shape(&outline(&mut session)), pairs(&[(1, "small")]));
}

#[test]
fn after_a_reload_that_inserted_a_key_above_the_place_is_on_the_key_it_was_on() {
    let dir = temp();
    let parts = |first: &str, text: &str| {
        let members: Vec<String> = (1..=12)
            .map(|n| {
                let value = if n == 3 {
                    text.to_owned()
                } else {
                    format!("paragraph number {n}")
                };
                format!("  \"part_{n}\": {{\n    \"text\": \"{value}\"\n  }}")
            })
            .collect();
        format!("{{\n{first}{}\n}}\n", members.join(",\n"))
    };
    let old = parts("", "paragraph number 3");
    let path = write(&dir, "parts.json", &old);
    let mut session = opened(&path);
    let line = old.lines().position(|l| l.contains("number 3")).unwrap() + 1;
    call(&mut session, "nav.update", json!({"line": line}));
    // Another key in its place: the line is gone, not changed.
    let new = parts("  \"inserted\": 1,\n", "rewritten");
    let new = new.replace("\"text\": \"rewritten\"", "\"size\": 7");
    fs::write(&path, &new).unwrap();
    let reloaded = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    call(&mut session, "doc.reload", json!({"path": path}));
    let event = reloaded.try_recv().unwrap();
    assert_eq!(event.data["stage"], json!("heading"), "{}", event.data);
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    let at = usize::try_from(location["pos"]["line"].as_u64().unwrap()).unwrap();
    assert!(
        new.lines().nth(at - 1).unwrap().contains("\"part_3\""),
        "{location}"
    );
}

#[test]
fn a_file_that_is_not_open_has_its_outline_as_pathlamp_run_asks_for_it() {
    let dir = temp();
    let path = write(&dir, "package.json", COMPACT);
    let mut session = Session::new();
    let result = call(&mut session, "doc.outline", json!({"path": path}));
    assert_eq!(result["complete"], json!(true));
    assert_eq!(shape(&result).len(), 11);
    assert_eq!(result["headings"][0]["kind"], json!("section"));
}

fn job_state(session: &mut Session, job: &str) -> Value {
    call(session, "job.status", json!({"job": job}))["state"].clone()
}

/// Long enough that a worker that is not held has long finished.
fn a_while() {
    std::thread::sleep(std::time::Duration::from_millis(400));
}

fn held_session(path: &str) -> (Session, Gate) {
    let mut session = Session::new();
    let gate = Gate::default();
    let at = gate.clone();
    session.hold_outlining(move || at.wait());
    call(&mut session, "doc.open", json!({"path": path}));
    (session, gate)
}

#[test]
fn a_held_outline_job_is_still_running_after_a_while() {
    let dir = temp();
    let path = write(&dir, "big.json", &large());
    let (mut session, gate) = held_session(&path);
    outline(&mut session);
    let jobs = outline_jobs(&mut session);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    a_while();
    assert_eq!(job_state(&mut session, &jobs[0]), json!("running"));
    assert_eq!(outline(&mut session)["complete"], json!(false));
    gate.open();
    session.wait_job(&jobs[0], None).unwrap();
    assert_eq!(outline(&mut session)["complete"], json!(true));
}

#[test]
fn closing_the_document_cancels_its_outline_job() {
    let dir = temp();
    let path = write(&dir, "big.json", &large());
    let (mut session, gate) = held_session(&path);
    outline(&mut session);
    let jobs = outline_jobs(&mut session);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    call(&mut session, "doc.close", json!({}));
    assert_eq!(job_state(&mut session, &jobs[0]), json!("cancelled"));
    gate.open();
}

#[test]
fn a_document_opened_again_has_the_outline_of_its_file_as_it_is_now() {
    let dir = temp();
    let path = write(&dir, "package.json", r#"{"before":1}"#);
    let mut session = opened(&path);
    assert_eq!(shape(&outline(&mut session)), pairs(&[(1, "before")]));
    call(&mut session, "doc.close", json!({}));
    fs::write(&path, r#"{"after":1}"#).unwrap();
    call(&mut session, "doc.open", json!({"path": path}));
    assert_eq!(shape(&outline(&mut session)), pairs(&[(1, "after")]));
}

/// A JSON document of twelve parts, each with a `body` of a `text` and
/// a `more`; the body of part 3 has `extra` keys above them, and its
/// `more` holds `value`.
fn nested(extra: usize, value: &str) -> String {
    let extras: String = (0..extra)
        .map(|n| format!("      \"extra_{n}\": 0,\n"))
        .collect();
    let parts: Vec<String> = (1..=12)
        .map(|n| {
            let (pad, shown) = if n == 3 {
                (extras.as_str(), value.to_owned())
            } else {
                ("", format!("paragraph number {n}"))
            };
            format!(
                "  \"part_{n}\": {{\n    \"body\": {{\n{pad}      \"text\": \"{shown}\",\n      \"more\": \"{shown}\"\n    }}\n  }}"
            )
        })
        .collect();
    format!("{{\n{}\n}}\n", parts.join(",\n"))
}

#[test]
fn after_a_reload_the_place_is_on_the_deep_key_it_was_on() {
    let dir = temp();
    let old = nested(0, "paragraph number 3");
    let path = write(&dir, "deep.json", &old);
    let mut session = opened(&path);
    let line = old
        .lines()
        .position(|l| l.contains("\"more\": \"paragraph number 3"))
        .unwrap()
        + 1;
    call(&mut session, "nav.update", json!({"line": line}));
    // Another key in its place: the line is gone, not changed.
    let new = nested(3, "rewritten").replace("\"more\": \"rewritten\"", "\"size\": 7");
    fs::write(&path, &new).unwrap();
    let reloaded = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    call(&mut session, "doc.reload", json!({"path": path}));
    let event = reloaded.try_recv().unwrap();
    assert_eq!(event.data["stage"], json!("heading"), "{}", event.data);
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    let at = usize::try_from(location["pos"]["line"].as_u64().unwrap()).unwrap();
    assert!(
        new.lines()
            .nth(at - 1)
            .unwrap()
            .contains("\"text\": \"rewritten\""),
        "{location}: {}",
        new.lines().nth(at - 1).unwrap()
    );
}

#[test]
fn a_large_document_with_no_outline_yet_gives_a_reload_no_keys_to_go_by() {
    let dir = temp();
    let members: Vec<String> = (0..12_000)
        .map(|n| format!("  \"key_{n}\": \"value number {n}\""))
        .collect();
    let old = format!("{{\n{}\n}}\n", members.join(",\n"));
    assert!(old.len() > 256 * 1024, "{}", old.len());
    let path = write(&dir, "big.json", &old);
    let mut session = opened(&path);
    let line = old.lines().position(|l| l.contains("key_100\"")).unwrap() + 1;
    call(&mut session, "nav.update", json!({"line": line}));
    fs::write(&path, "{\n  \"key_99\": 1,\n  \"key_100\": 2\n}\n").unwrap();
    let reloaded = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    call(&mut session, "doc.reload", json!({"path": path}));
    let event = reloaded.try_recv().unwrap();
    // No outline of the old revision was made, and the reload does not
    // make one: it has no key to anchor the place by.
    assert_ne!(event.data["stage"], json!("heading"), "{}", event.data);
    assert!(outline_jobs(&mut session).is_empty());
}

#[test]
fn a_changed_depth_replaces_the_running_job_with_one_of_the_new_depth() {
    let dir = temp();
    let path = write(&dir, "big.json", &large());
    let (mut session, gate) = held_session(&path);
    outline(&mut session);
    let first = outline_jobs(&mut session);
    assert_eq!(first.len(), 1, "{first:?}");
    call(
        &mut session,
        "config.set",
        json!({"name": "format.outline_depth", "value": 1}),
    );
    assert_eq!(outline(&mut session)["complete"], json!(false));
    assert_eq!(job_state(&mut session, &first[0]), json!("cancelled"));
    let all = outline_jobs(&mut session);
    assert_eq!(all.len(), 2, "{all:?}");
    gate.open();
    session.wait_job(&all[1], None).unwrap();
    let done = outline(&mut session);
    assert_eq!(done["complete"], json!(true));
    // At depth 1 the elements have no keys below them.
    assert_eq!(shape(&done).len(), 2_001);
    assert!(shape(&done).iter().all(|(level, _)| *level == 1));
}

#[test]
fn a_cancelled_outline_job_is_replaced_by_a_new_one_when_asked_again() {
    let dir = temp();
    let path = write(&dir, "big.json", &large());
    let (mut session, gate) = held_session(&path);
    outline(&mut session);
    let first = outline_jobs(&mut session);
    call(&mut session, "job.cancel", json!({"job": first[0]}));
    assert_eq!(outline(&mut session)["complete"], json!(false));
    let all = outline_jobs(&mut session);
    assert_eq!(all.len(), 2, "{all:?}");
    gate.open();
    session.wait_job(&all[1], None).unwrap();
    assert_eq!(outline(&mut session)["complete"], json!(true));
}
