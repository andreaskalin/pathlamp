//! `doc.reload` of a file of more than 256 KiB, in a session with a change
//! poster, leaves the document that is open whole while a job parses the new
//! text, and answers with that document's info and the job; when the job has
//! ended the new document takes its place as after any reload (release 5,
//! large-file-read-again). The job is held, so nothing here depends on how
//! fast it is.

mod large_again_common;

use large_again_common::*;
use serde_json::{Value, json};

/// What the session answers of the document that is open.
fn answers(reader: &mut Reader, path: &str) -> Vec<(String, Value)> {
    let asked = [
        ("doc.blocks", json!({})),
        ("doc.blocks", json!({ "path": path })),
        ("doc.outline", json!({})),
        ("doc.outline", json!({ "path": path })),
        ("sym.outline", json!({})),
        ("session.info", json!({})),
    ];
    let mut answers = Vec::new();
    for (method, params) in asked {
        let mut answer = reader.call(method, params.clone());
        if method == "session.info" {
            answer = answer["location"].take();
        }
        answers.push((format!("{method} {params}"), answer));
    }
    answers
}

/// The old document is there in every way while the job of the reload is
/// held, and the one parsed from `new` after it, as in a session that
/// reloads at once.
#[track_caller]
fn stays_whole(name: &str, old: &str, new: &str) {
    let (project, path, mut reader) = reading_again(name, old);
    let mut at_once = Reader::at_once();
    at_once.open(&path);
    // Their jobs have ended: what they made is known.
    reader.outline("doc.outline");
    let before = (
        info(&mut reader, &path),
        reader.document(),
        answers(&mut reader, &path),
    );
    for (asked, answer) in &before.2 {
        assert_ne!(answer.get("complete"), Some(&json!(false)), "{asked}");
    }

    project.file(name, new);
    reader.events("");
    let job = reload_begins(&mut reader, &path, &before.0);
    for _ in 0..2 {
        assert_eq!(reader.jobs(READ), [(job.clone(), "running".to_owned())]);
        let expected = with_job(before.0.clone(), &json!(job));
        assert_eq!(info(&mut reader, &path), expected);
        let list = reader.call("doc.list", json!({}));
        assert_eq!(list["documents"], json!([expected]));
        let session = reader.call("session.info", json!({}));
        assert_eq!(session["documents"], json!([expected]));
        assert!(reader.document() == before.1, "{name}: another document");
        for (had, has) in before.2.iter().zip(answers(&mut reader, &path)) {
            assert!(*had == has, "{name}: {} is another", had.0);
        }
        reader.turn_often();
    }
    assert_eq!(reader.events("doc.reloaded"), none());

    let expected = at_once.call("doc.reload", json!({ "path": path }));
    assert_eq!(expected["revision"], 2, "{expected}");
    assert!(expected["line"].is_u64(), "{expected}");
    reader.release();
    let whole = info(&mut reader, &path);
    assert_whole(&whole, before.0["kind"].as_str().unwrap(), 2);
    assert_eq!(whole, info(&mut at_once, &path));
    assert!(
        reader.document() == at_once.document(),
        "{name}: not the document of a reload at once"
    );
    let told = json!({
        "path": path, "revision": 2,
        "stage": expected["stage"], "line": expected["line"],
    });
    assert_eq!(reader.events("doc.reloaded"), [told]);
    // What the job came to is the answer of a reload at once.
    let status = reader.call("job.status", json!({ "job": job }));
    assert_eq!(status["state"], "done", "{status}");
    assert_eq!(status["result"], expected);
    reader.turn_often();
    assert_eq!(reader.events("doc.reloaded"), none());
    assert_eq!(reader.states(READ), ["done"]);
    for outline in ["doc.outline", "sym.outline"] {
        assert!(reader.outline(outline) == at_once.outline(outline));
    }
}

#[test]
fn markdown_stays_until_the_new_text_is_parsed() {
    let old = markdown();
    let new = format!("## New part\n\nfirst\n\n{old}");
    stays_whole("big.md", &old, &new);
}

#[test]
fn a_table_stays_until_the_new_text_is_parsed() {
    let old = csv();
    let new = old.replacen('\n', "\n-1,new,row,1,x\n", 1);
    stays_whole("big.csv", &old, &new);
}

#[test]
fn json_stays_until_the_new_text_is_parsed() {
    let old = data();
    let new = old.replacen("[\n", "[\n  {\"id\": -5},\n", 1);
    stays_whole("big.json", &old, &new);
}

#[test]
fn source_stays_until_the_new_text_is_parsed() {
    let old = source();
    let new = format!("fn added() {{}}\n\n{old}");
    stays_whole("big.rs", &old, &new);
}

/// Without `path` it is the current document that is read again.
#[test]
fn without_a_path_the_current_document_stays_too() {
    let (project, path, mut reader) = reading_again("big.csv", &csv());
    let old = info(&mut reader, &path);
    project.file("big.csv", &format!("{}last,row,x,1,y\n", csv()));
    let answer = reader.call("doc.reload", json!({}));
    assert!(answer["job"].is_string(), "{answer}");
    assert_eq!(answer, with_job(old, &answer["job"]));
}

/// A file that nobody has written to is read again all the same: a revision
/// more, and no line.
#[test]
fn a_file_that_did_not_change_is_parsed_by_a_job_too() {
    let (_project, path, mut reader) = reading_again("big.csv", &csv());
    let old = info(&mut reader, &path);
    reload_begins(&mut reader, &path, &old);
    reader.release();
    assert_whole(&reader.info(&path), "table", 2);
    let told = json!({"path": path, "revision": 2, "stage": "exact"});
    assert_eq!(reader.events("doc.reloaded"), [told]);
}

/// A small file that has grown over the size, and one that is shown at
/// another tab width since.
#[test]
fn it_is_the_new_text_that_is_large() {
    let small = "id,name\n1,one\n";
    let (project, path, mut reader) = reading_again("grows.csv", small);
    let old = info(&mut reader, &path);
    project.file("grows.csv", &csv());
    project.file(".editorconfig", "root = true\n\n[*]\ntab_width = 5\n");
    reload_begins(&mut reader, &path, &old);
    assert_eq!(text(&reader), small);
    reader.release();
    assert_whole(&reader.info(&path), "table", 2);
    assert!(text(&reader) == csv());
    assert_eq!(reader.document().tab_width, Some(5));
}

/// The document shown is another: its reader is not moved, and the file is
/// exchanged behind it.
#[test]
fn a_file_that_is_not_current_is_read_again_behind_the_one_that_is() {
    let (project, path, mut reader) = reading_again("big.md", &markdown());
    let old = info(&mut reader, &path);
    reader.call("nav.goto", json!({"path": path, "line": 640}));
    let other = json!({"path": project.path("other.md"), "line": 3});
    reader.call("nav.goto", other);
    let location = reader.session.current_location().cloned();
    let generation = reader.session.generation();
    project.file("big.md", &format!("first\n\n{}", markdown()));
    reader.events("");
    reload_begins(&mut reader, &path, &old);
    assert_eq!(reader.session.current_location().cloned(), location);
    reader.release();
    let told = json!({"path": path, "revision": 2, "line": 1});
    assert_eq!(reader.events("doc.reloaded"), [told]);
    assert_eq!(reader.session.current_location().cloned(), location);
    assert_eq!(reader.session.generation(), generation, "nobody moved");
    let back = reader.call("nav.back", json!({}));
    assert_eq!(back["pos"]["line"], 642, "{back}");
}

/// The jobs that make something of the document that is open go on, and one
/// that is asked for while its file is read again is started; what they make
/// is known until the exchange.
#[track_caller]
fn its_jobs_go_on(name: &str, old: &str, command: &str, asked_before: bool) {
    let (project, path, mut reader) = reading_again(name, old);
    let gate = Gate::default();
    reader.session.hold_formatting(gate.hook());
    reader.session.hold_highlighting(gate.hook());
    reader.session.hold_implicit_links(gate.hook());
    let ask = |reader: &mut Reader| match command {
        "doc.format" => {
            reader.session.format();
        }
        "doc.highlight" => {
            reader.session.highlight(None, None).unwrap();
        }
        _ => {
            reader.call("doc.links", json!({}));
        }
    };
    if asked_before {
        ask(&mut reader);
        assert_eq!(reader.states(command), ["running"], "the premise");
    }
    let before = info(&mut reader, &path);
    project.file(name, &format!("{old}\n"));
    reload_begins(&mut reader, &path, &before);
    if !asked_before {
        ask(&mut reader);
    }
    reader.turn_often();
    assert_eq!(reader.states(command), ["running"]);
    gate.open();
    reader.settle(command);
    assert_eq!(reader.states(command), ["done"]);
    assert_eq!(reader.states(READ), ["running"]);
    assert_eq!(info(&mut reader, &path)["revision"], 1);
}

#[test]
fn the_formatting_of_the_old_document_goes_on() {
    for asked_before in [true, false] {
        its_jobs_go_on("big.json", &data(), "doc.format", asked_before);
    }
}

#[test]
fn the_highlighting_of_the_old_document_goes_on() {
    for asked_before in [true, false] {
        its_jobs_go_on("big.rs", &source(), "doc.highlight", asked_before);
    }
}

#[test]
fn the_search_for_links_in_the_old_document_goes_on() {
    let text = format!("See other.md here.\n\n{}", markdown());
    for asked_before in [true, false] {
        its_jobs_go_on("big.md", &text, "doc.implicit_links", asked_before);
    }
}

/// A question about its links is answered in full while its file is read
/// again.
#[test]
fn the_links_that_were_found_stay() {
    let text = format!("See other.md here.\n\n{}", markdown());
    let (project, path, mut reader) = reading_again("big.md", &text);
    reader.call("doc.links", json!({}));
    reader.settle("doc.implicit_links");
    let links = reader.call("doc.links", json!({}));
    assert_eq!(links["complete"], true, "the premise");
    let before = info(&mut reader, &path);
    project.file("big.md", &format!("{text}\n"));
    reload_begins(&mut reader, &path, &before);
    assert!(reader.call("doc.links", json!({})) == links);
}

/// The file is gone for a moment while its job runs: an error, and the job
/// goes on.
#[test]
fn a_reload_of_a_file_that_is_gone_leaves_the_job_and_the_document() {
    let (project, path, mut reader) = reading_again("big.csv", &csv());
    let old = info(&mut reader, &path);
    let new = format!("{}last,row,x,1,y\n", csv());
    project.file("big.csv", &new);
    let job = reload_begins(&mut reader, &path, &old);
    std::fs::remove_file(&path).unwrap();
    let refused = reader.ask("doc.reload", json!({})).unwrap_err();
    assert_eq!(refused.kind(), "doc.not_found");
    assert_eq!(info(&mut reader, &path), with_job(old, &json!(job)));
    reader.release();
    assert_whole(&reader.info(&path), "table", 2);
    assert!(text(&reader) == new);
}
