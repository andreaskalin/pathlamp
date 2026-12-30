//! When the job has parsed the large file its document takes the place of
//! the text, one revision higher, and is what a session that parses at once
//! has; the places in it are those there were (release 5,
//! large-file-parsed-beside-the-loop).

mod large_file_common;

use large_file_common::*;
use pathlamp_markdown::panic_on;
use serde_json::{Value, json};

/// `info` without its revision.
fn but_revision(mut info: Value) -> Value {
    info.as_object_mut().unwrap().remove("revision");
    info
}

/// The file parsed by the job is what it is parsed at once.
#[track_caller]
fn is_parsed_as_at_once(name: &str, text: &str, kind: &str) {
    let project = Project::new();
    let path = project.file(name, text);
    let mut reader = Reader::held();
    reader.open(&path);
    assert_eq!(reader.events("doc.opened"), [json!({"path": path})]);
    reader.release();
    let info = reader.info(&path);
    assert_whole(&info, kind, 2);
    assert_eq!(
        reader.call("doc.list", json!({}))["documents"],
        json!([info])
    );
    let mut at_once = Reader::at_once();
    let expected = at_once.open(&path);
    assert_whole(&expected, kind, 1);
    assert_eq!(but_revision(info), but_revision(expected));
    assert!(
        reader.document() == at_once.document(),
        "{name}: not the document parsed at once"
    );
    assert_eq!(reader.document().tab_width, Some(3));
    for outline in ["doc.outline", "sym.outline"] {
        let made = reader.outline(outline);
        assert_eq!(made["complete"], true, "{outline}");
        assert!(made == at_once.outline(outline), "{name}: {outline}");
    }
}

#[test]
fn a_table_is_parsed_as_at_once() {
    is_parsed_as_at_once("big.csv", &csv(), "table");
}

#[test]
fn markdown_is_parsed_as_at_once() {
    is_parsed_as_at_once("big.md", &markdown(), "markdown");
}

#[test]
fn source_is_parsed_as_at_once() {
    is_parsed_as_at_once("big.rs", &source(), "source");
}

#[test]
fn json_is_parsed_as_at_once() {
    is_parsed_as_at_once("big.json", &data(), "source");
}

#[test]
fn coloured_output_is_parsed_as_at_once() {
    is_parsed_as_at_once("big.log", &coloured(), "text");
}

#[test]
fn markdown_that_the_parser_fails_on_is_the_text_that_says_so() {
    panic_on("large-file-parser-net");
    let text = format!("{}\nlarge-file-parser-net\n", markdown());
    let project = Project::new();
    let path = project.file("bad.md", &text);
    let mut reader = Reader::held();
    reader.open(&path);
    assert_eq!(reader.info(&path).get("parse_failed"), None);
    reader.release();
    let info = reader.info(&path);
    assert_whole(&info, "text", 2);
    assert_eq!(info["parse_failed"], json!(true));
}

/// The option as it was when the file was opened guards the long lines.
#[test]
fn a_long_line_is_guarded_as_the_option_says() {
    let project = Project::new();
    let path = project.file("big.rs", &source());
    let params = json!({"name": "source.long_line_threshold", "value": 50_000});
    let documents = [Reader::held(), Reader::at_once()].map(|mut reader| {
        reader.call("config.set", params.clone());
        reader.open(&path);
        reader.release();
        (reader.info(&path)["revision"].clone(), reader.document())
    });
    assert_eq!(documents[0].0, 2);
    assert!(documents[0].1 == documents[1].1, "guarded otherwise");
}

/// One `doc.reloaded` tells of it, which names no line, for none differs;
/// and the job has ended as a job does.
#[test]
fn one_event_tells_of_the_exchange_and_names_no_line() {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let mut reader = Reader::held();
    let job = reader.open(&path)["job"].clone();
    reader.events("");
    reader.gate.open();
    reader.settle(READ);
    let events = reader.events("doc.reloaded");
    let expected = json!({"path": path, "revision": 2, "stage": "exact"});
    assert_eq!(events, [expected]);
    reader.turn_often();
    assert_eq!(reader.events("doc.reloaded"), [json!(null); 0]);
    let status = reader.call("job.status", json!({"job": job}));
    assert_eq!(status["state"], "done", "{status}");
    assert_eq!(status["command"], READ, "{status}");
}

/// Whoever has waited for the job finds the document parsed.
#[test]
fn after_waiting_for_the_job_the_document_is_there() {
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    let mut reader = Reader::held();
    let job = reader.open(&path)["job"].clone();
    reader.gate.open();
    let job = job.as_str().expect("the id of the job");
    reader.session.wait_job(job, Some(WATCHDOG)).unwrap();
    assert_whole(&reader.info(&path), "markdown", 2);
}

/// `answer` without the anchors of its locations, by which a reload finds
/// them again and which only a text that was replaced has given them.
fn but_anchors(mut answer: Value) -> Value {
    match &mut answer {
        Value::Object(fields) => {
            fields.remove("anchor");
            for value in fields.values_mut() {
                *value = but_anchors(value.take());
            }
        }
        Value::Array(values) => {
            for value in values {
                *value = but_anchors(value.take());
            }
        }
        _ => {}
    }
    answer
}

/// What a session has of places.
fn places(reader: &mut Reader) -> Value {
    but_anchors(json!({
        "location": reader.session.current_location(),
        "history": reader.call("nav.history", json!({})),
        "marks": reader.call("mark.list", json!({})),
    }))
}

/// The same `steps` while the file is held as text, and in a session that
/// parsed it at once: after the exchange every place is where it was, which
/// is where the other session has it.
#[track_caller]
fn keeps_places(name: &str, text: &str, steps: &[(&str, Value)]) -> [Reader; 2] {
    let project = Project::new();
    let path = project.file(name, text);
    let other = project.path("other.md");
    let [held, at_once] = [Reader::held(), Reader::at_once()].map(|mut reader| {
        reader.open(&path);
        for (method, params) in steps {
            let mut params = params.clone();
            match params["path"].as_str() {
                Some("other") => params["path"] = json!(other),
                Some("big") => params["path"] = json!(path),
                _ => {}
            }
            reader.call(method, params);
        }
        reader
    });
    let mut readers = [held, at_once];
    let before = places(&mut readers[0]);
    readers[0].release();
    assert_eq!(readers[0].info(&path)["revision"], 2, "not exchanged");
    let after = places(&mut readers[0]);
    assert_eq!(after, before);
    assert_eq!(after, places(&mut readers[1]));
    readers
}

/// Jumps and marks, all within lines of `text`, which is ASCII.
fn moves(text: &str) -> Vec<(&'static str, Value)> {
    let within = |tenths: usize| {
        let line = text[text.len() / 10 * tenths..].find('e').unwrap();
        text.len() / 10 * tenths + line
    };
    vec![
        ("nav.goto", json!({"path": "big", "offset": within(2)})),
        ("mark.set", json!({"name": "a"})),
        ("nav.goto", json!({"path": "big", "offset": within(5)})),
        ("mark.set", json!({"name": "B"})),
        ("nav.goto", json!({"path": "other", "line": 3})),
        ("nav.goto", json!({"path": "big", "offset": within(8)})),
        ("nav.back", json!({"count": 2})),
        (
            "nav.update",
            json!({"offset": within(6), "top_line": 1000, "hscroll": 1}),
        ),
    ]
}

#[test]
fn the_location_the_history_and_the_marks_stay_in_markdown() {
    let text = markdown();
    keeps_places("big.md", &text, &moves(&text));
}

#[test]
fn the_location_the_history_and_the_marks_stay_in_a_table() {
    let text = csv();
    keeps_places("big.csv", &text, &moves(&text));
}

/// After the exchange the way through the history goes on as it was.
#[test]
fn back_and_forward_lead_to_the_same_places_after_the_exchange() {
    let text = source();
    let mut readers = keeps_places("big.rs", &text, &moves(&text));
    for (method, params) in [
        ("nav.forward", json!({})),
        ("nav.forward", json!({})),
        ("mark.jump", json!({"name": "a"})),
        ("nav.back", json!({})),
        ("mark.jump", json!({"name": "B"})),
    ] {
        let [held, at_once] = readers
            .each_mut()
            .map(|reader| but_anchors(reader.call(method, params.clone())));
        assert_eq!(held, at_once, "{method} {params}");
    }
}

/// A search begun in the text goes on in the parsed document: the same
/// matches, the next one, and back to where it began.
#[test]
fn a_search_in_progress_goes_on_after_the_exchange() {
    let steps = [
        ("nav.goto", json!({"path": "big", "line": 700})),
        ("search.start", json!({"pattern": "one of"})),
        ("search.next", json!({})),
    ];
    let mut readers = keeps_places("big.md", &markdown(), &steps);
    for (method, params) in [
        ("search.matches", json!({})),
        ("search.next", json!({})),
        ("search.next", json!({})),
        ("search.prev", json!({})),
        ("search.abort", json!({})),
    ] {
        let [held, at_once] = readers
            .each_mut()
            .map(|reader| but_anchors(reader.call(method, params.clone())));
        assert_eq!(held, at_once, "{method} {params}");
        let [held, at_once] = readers.each_mut().map(places);
        assert_eq!(held, at_once, "after {method} {params}");
    }
}

/// A search that was accepted still steps from match to match. (What it
/// has highlighted is not looked at: a reload ends that.)
#[test]
fn an_accepted_search_goes_on_after_the_exchange() {
    let steps = [
        ("search.start", json!({"pattern": "item 7"})),
        ("search.accept", json!({})),
    ];
    let mut readers = keeps_places("big.json", &data(), &steps);
    for method in ["search.next", "search.next", "search.prev"] {
        let [held, at_once] = readers
            .each_mut()
            .map(|reader| but_anchors(reader.call(method, json!({}))));
        assert_eq!(held, at_once, "{method}");
    }
}

/// Following an agent, the exchange of a file it changed is no change: the
/// reader stays, and is not paused.
#[test]
fn the_exchange_is_no_change_for_the_feed() {
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    let mut reader = Reader::held();
    reader.open(&path);
    reader.call("nav.goto", json!({"path": path, "line": 900}));
    reader.call("user.follow", json!({"state": "start"}));
    let before = places(&mut reader);
    reader.release();
    reader.turn_often();
    assert_eq!(reader.info(&path)["revision"], 2, "not exchanged");
    assert_eq!(places(&mut reader), before);
    assert_eq!(reader.events("user.changed"), [json!(null); 0]);
    assert_eq!(
        reader.call("user.follow", json!({})),
        json!({"following": true, "paused": false})
    );
}
