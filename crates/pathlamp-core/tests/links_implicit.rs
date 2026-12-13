//! Paths in prose (`doc.links`, `doc.blocks`, `nav.follow`): a file
//! name written in a markdown document is a link of kind
//! `implicit-path` once it resolves to a file. A session with a loop
//! finds them in a job, `doc.implicit_links`; a session without one,
//! and a file that is not open, in the calling thread.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use pathlamp_core::Session;

const COMMAND: &str = "doc.implicit_links";

/// How long a test waits for a worker before it calls the job lost.
const WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// A project with `.git`, `docs/architecture.md` and `notes.md` with
/// `notes` as its text; the path of `notes.md`, symlinks resolved.
fn project(test: &str, notes: &str) -> (tempfile::TempDir, PathBuf, String) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-implicit-{test}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("docs")).unwrap();
    fs::write(
        base.join("docs/architecture.md"),
        "# Architecture\n\nline two\n",
    )
    .unwrap();
    fs::write(base.join("notes.md"), notes).unwrap();
    let notes = base.join("notes.md").to_string_lossy().into_owned();
    (temp, base, notes)
}

fn architecture(base: &std::path::Path) -> String {
    base.join("docs/architecture.md")
        .to_string_lossy()
        .into_owned()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn implicit(result: &Value) -> Vec<&Value> {
    result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "implicit-path")
        .collect()
}

fn jobs_of_the_command(session: &mut Session) -> Vec<Value> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == COMMAND)
        .cloned()
        .collect()
}

/// Holds every detection job of a session at its start, until the gate
/// is opened or dropped.
struct Gate {
    open: Option<Sender<()>>,
    entered: Arc<AtomicUsize>,
}

impl Gate {
    fn open(&mut self) {
        self.open.take();
    }

    fn entered(&self) -> usize {
        self.entered.load(Ordering::SeqCst)
    }
}

fn hold(session: &mut Session) -> Gate {
    let (open, opened) = mpsc::channel::<()>();
    let opened = Mutex::new(opened);
    let entered = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&entered);
    session.hold_implicit_links(move || {
        count.fetch_add(1, Ordering::SeqCst);
        let _ = opened.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    Gate {
        open: Some(open),
        entered,
    }
}

/// Makes `session` report each finished worker on the channel returned.
fn woken(session: &mut Session) -> Receiver<()> {
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    woken
}

// Without a loop: in the calling thread.

#[test]
fn a_mention_of_an_existing_file_is_an_implicit_link_numbered_after_the_written_ones() {
    let notes = "# Notes\n\nSee docs/architecture.md and [the guide](docs/architecture.md).\n";
    let (_dir, _, path) = project("mention", notes);
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert_eq!(result["complete"], true);
    let links = result["links"].as_array().unwrap();
    assert_eq!(links.len(), 2);
    let offset = notes.find("docs/architecture.md").unwrap();
    assert_eq!(links[0]["id"], "l2", "after the one written link");
    assert_eq!(links[0]["kind"], "implicit-path");
    assert_eq!(links[0]["target"], "docs/architecture.md");
    assert_eq!(links[0]["source"]["start"]["offset"], offset);
    assert_eq!(
        links[0]["source"]["end"]["offset"],
        offset + "docs/architecture.md".len()
    );
    assert_eq!(links[1]["id"], "l1", "a written link keeps its id");
    assert_eq!(links[1]["kind"], "explicit");
}

#[test]
fn a_missing_file_and_a_url_are_no_links() {
    let notes = "About docs/nonexistent.md and https://example.com/docs/architecture.md \
                 and www.example.com/x and e.g so on.\n";
    let (_dir, _, path) = project("missing", notes);
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert_eq!(implicit(&result), Vec::<&Value>::new());
    assert_eq!(
        result["links"].as_array().unwrap().len(),
        2,
        "the two autolinks are written links"
    );
    assert_eq!(result["complete"], true);
}

#[test]
fn punctuation_is_stripped_from_the_target_and_left_out_of_the_source() {
    let notes = "Read (docs/architecture.md), then stop.\n";
    let (_dir, _, path) = project("punctuation", notes);
    let mut session = Session::new();
    open(&mut session, &path);
    let result = call(&mut session, "doc.links", json!({}));
    let links = implicit(&result);
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["target"], "docs/architecture.md");
    let offset = notes.find("docs/").unwrap();
    assert_eq!(links[0]["source"]["start"]["offset"], offset);
    assert_eq!(
        links[0]["source"]["end"]["offset"],
        offset + "docs/architecture.md".len()
    );

    let blocks = call(&mut session, "doc.blocks", json!({}));
    let spans = blocks["blocks"][0]["spans"].as_array().unwrap();
    let texts: Vec<&str> = spans.iter().map(|s| s["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["Read (", "docs/architecture.md", "), then stop."]);
    assert_eq!(spans[1]["link"]["kind"], "implicit-path");
    assert_eq!(spans[1]["link"]["id"], "l1");
    assert!(spans[0].get("link").is_none() && spans[2].get("link").is_none());
}

#[test]
fn a_mention_in_inline_code_links_the_whole_code_span_and_keeps_its_class() {
    let notes = "Look at `docs/architecture.md` now.\n";
    let (_dir, _, path) = project("code", notes);
    let mut session = Session::new();
    open(&mut session, &path);
    let result = call(&mut session, "doc.links", json!({}));
    let links = implicit(&result);
    assert_eq!(links.len(), 1);
    let offset = notes.find('`').unwrap();
    assert_eq!(links[0]["source"]["start"]["offset"], offset);
    assert_eq!(
        links[0]["source"]["end"]["offset"],
        offset + "`docs/architecture.md`".len()
    );
    let blocks = call(&mut session, "doc.blocks", json!({}));
    let spans = blocks["blocks"][0]["spans"].as_array().unwrap();
    let code = spans.iter().find(|s| s["kind"] == "code").unwrap();
    assert_eq!(code["class"], "code.inline");
    assert_eq!(code["link"]["kind"], "implicit-path");
}

#[test]
fn doc_parse_and_doc_blocks_of_a_path_stay_the_parse() {
    let (_dir, _, path) = project("parse", "See docs/architecture.md.\n");
    let mut session = Session::new();
    open(&mut session, &path);
    call(&mut session, "doc.links", json!({}));
    for (method, key) in [("doc.parse", "document"), ("doc.blocks", "blocks")] {
        let result = call(&mut session, method, json!({ "path": path }));
        let text = result[key].to_string();
        assert!(!text.contains("implicit-path"), "{method}");
    }
}

#[test]
fn a_line_suffix_is_part_of_the_target_and_following_lands_on_the_line() {
    let (_dir, base, path) = project("suffix", "At docs/architecture.md:3:2 now.\n");
    let mut session = Session::new();
    open(&mut session, &path);
    let result = call(&mut session, "doc.links", json!({}));
    assert_eq!(implicit(&result)[0]["target"], "docs/architecture.md:3:2");
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["kind"], "location");
    assert_eq!(followed["location"]["path"], architecture(&base));
    assert_eq!(followed["location"]["pos"]["line"], 3);
    assert_eq!(followed["location"]["pos"]["col"], 2);
}

/// `project` with 60 lines in `docs/architecture.md`.
fn long_project(test: &str, notes: &str) -> (tempfile::TempDir, PathBuf, String) {
    let (dir, base, path) = project(test, notes);
    let lines: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    fs::write(base.join("docs/architecture.md"), lines).unwrap();
    (dir, base, path)
}

fn targets_and_sources<'a>(result: &'a Value, notes: &str) -> Vec<(&'a str, String)> {
    implicit(result)
        .iter()
        .map(|l| {
            let at = |end: &str| l["source"][end]["offset"].as_u64().unwrap() as usize;
            (
                l["target"].as_str().unwrap(),
                notes[at("start")..at("end")].to_string(),
            )
        })
        .collect()
}

#[test]
fn every_suffix_form_gives_one_target_and_following_lands_on_the_position() {
    let cases = [
        ("docs/architecture.md:40", "docs/architecture.md:40", 40, 1),
        (
            "docs/architecture.md:40:5",
            "docs/architecture.md:40:5",
            40,
            5,
        ),
        ("docs/architecture.md#L40", "docs/architecture.md:40", 40, 1),
        (
            "docs/architecture.md (40,5)",
            "docs/architecture.md:40:5",
            40,
            5,
        ),
        (
            "docs/architecture.md (40, 5)",
            "docs/architecture.md:40:5",
            40,
            5,
        ),
        (
            "docs/architecture.md line 40",
            "docs/architecture.md:40",
            40,
            1,
        ),
    ];
    for (n, (written, target, line, col)) in cases.into_iter().enumerate() {
        let notes = format!("Look at {written}, which matters.\n");
        let (_dir, base, path) = long_project(&format!("sfx-forms{n}"), &notes);
        let mut session = Session::new();
        open(&mut session, &path);
        let result = call(&mut session, "doc.links", json!({}));
        assert_eq!(
            targets_and_sources(&result, &notes),
            [(target, written.to_string())],
            "{written}"
        );
        let resolved = call(
            &mut session,
            "fs.resolve",
            json!({"target": target, "from": path}),
        );
        assert_eq!(resolved["pos"]["line"], line, "{written}");
        let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
        assert_eq!(followed["location"]["path"], architecture(&base));
        assert_eq!(followed["location"]["pos"]["line"], line, "{written}");
        assert_eq!(followed["location"]["pos"]["col"], col, "{written}");
    }
}

#[test]
fn a_suffix_never_makes_a_link_for_a_missing_file() {
    let notes = "See docs/nonexistent.md:40 and docs/nonexistent.md (40,5).\n";
    let (_dir, _, path) = long_project("sfx-missing", notes);
    let mut session = Session::new();
    open(&mut session, &path);
    let result = call(&mut session, "doc.links", json!({}));
    assert!(implicit(&result).is_empty());
}

#[test]
fn a_colon_without_a_number_gives_the_path_with_no_line() {
    let notes = "See docs/architecture.md: and docs/architecture.md:x here.\n";
    let (_dir, _, path) = long_project("sfx-nocolon", notes);
    let mut session = Session::new();
    open(&mut session, &path);
    let result = call(&mut session, "doc.links", json!({}));
    assert_eq!(
        targets_and_sources(&result, notes),
        [
            ("docs/architecture.md", "docs/architecture.md".to_string()),
            ("docs/architecture.md", "docs/architecture.md".to_string()),
        ]
    );
}

#[test]
fn a_line_past_the_end_stays_an_invalid_position_on_follow() {
    let notes = "See docs/architecture.md:99 here.\n";
    let (_dir, _, path) = long_project("sfx-past", notes);
    let mut session = Session::new();
    open(&mut session, &path);
    let result = call(&mut session, "doc.links", json!({}));
    assert_eq!(implicit(&result)[0]["target"], "docs/architecture.md:99");
    let error = session
        .dispatch("nav.follow", json!({"link": "l1"}))
        .unwrap_err();
    assert!(
        format!("{error:?}").contains("32602") || format!("{error:?}").contains("invalid_position"),
        "{error:?}"
    );
}

#[test]
fn check_says_an_implicit_link_is_not_broken() {
    let (_dir, _, path) = project("check", "See docs/architecture.md.\n");
    let result = call(
        &mut Session::new(),
        "doc.links",
        json!({"path": path, "check": true}),
    );
    assert_eq!(implicit(&result)[0]["broken"], false);
}

// With a loop: in a job.

#[test]
fn the_job_finds_the_links_and_they_can_be_followed() {
    let (_dir, base, path) = project("job", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let woken = woken(&mut session);
    let mut gate = hold(&mut session);
    let finished = session.registry().bus().subscribe("doc.finished");
    open(&mut session, &path);

    let asked = call(&mut session, "doc.links", json!({}));
    assert_eq!(asked["complete"], false);
    assert_eq!(asked["links"], json!([]));
    let jobs = jobs_of_the_command(&mut session);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0]["state"], "running");
    let again = call(&mut session, "doc.links", json!({}));
    assert_eq!(again["complete"], false);
    assert_eq!(
        jobs_of_the_command(&mut session).len(),
        1,
        "not started twice"
    );

    gate.open();
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    assert_eq!(gate.entered(), 1);

    let done = call(&mut session, "doc.links", json!({}));
    assert_eq!(done["complete"], true);
    let links = implicit(&done);
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["id"], "l1");
    assert_eq!(links[0]["target"], "docs/architecture.md");
    assert_eq!(
        jobs_of_the_command(&mut session).len(),
        1,
        "not started again once collected"
    );
    let events: Vec<_> = finished.try_iter().collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].data["command"], COMMAND);
    assert_eq!(events[0].data["result"]["path"], path);
    assert_eq!(events[0].data["result"]["links"], 1);

    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["kind"], "location");
    assert_eq!(followed["location"]["path"], architecture(&base));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], path);

    let checked = call(&mut session, "doc.links", json!({"check": true}));
    assert_eq!(implicit(&checked)[0]["broken"], false);
}

#[test]
fn the_woven_document_is_what_the_session_shows_once_the_job_is_collected() {
    let (_dir, _, path) = project("current", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let woken = woken(&mut session);
    open(&mut session, &path);
    assert_eq!(session.current_document().unwrap().links().count(), 0);
    call(&mut session, "doc.links", json!({}));
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    let shown = session.current_document().unwrap();
    let links: Vec<_> = shown.links().collect();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].target, "docs/architecture.md");
}

#[test]
fn the_plain_document_is_the_one_shown_without_its_woven_links() {
    let (_dir, _, path) = project("plain", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let woken = woken(&mut session);
    open(&mut session, &path);
    call(&mut session, "doc.links", json!({}));
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    let shown = session.current_document().unwrap();
    let plain = session.current_plain().unwrap();
    assert_eq!(shown.links().count(), 1);
    assert_eq!(plain.links().count(), 0);
    assert_eq!(
        (&plain.id, &plain.path, plain.revision, plain.kind),
        (&shown.id, &shown.path, shown.revision, shown.kind)
    );
}

#[test]
fn no_document_open_has_no_plain_document() {
    assert!(Session::new().current_plain().is_none());
}

#[test]
fn a_file_that_is_not_open_is_complete_at_once_even_with_a_loop() {
    let (_dir, _, path) = project("cold", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let _woken = woken(&mut session);
    let result = call(&mut session, "doc.links", json!({ "path": path }));
    assert_eq!(result["complete"], true);
    assert_eq!(implicit(&result).len(), 1);
    assert_eq!(jobs_of_the_command(&mut session), Vec::<Value>::new());
}

#[test]
fn closing_the_document_cancels_its_job() {
    let (_dir, _, path) = project("close", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let _woken = woken(&mut session);
    let _gate = hold(&mut session);
    open(&mut session, &path);
    call(&mut session, "doc.links", json!({}));
    call(&mut session, "doc.close", json!({}));
    let jobs = jobs_of_the_command(&mut session);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0]["state"], "cancelled");
}

#[test]
fn a_cancelled_job_is_not_started_again_by_the_next_ask() {
    let (_dir, _, path) = project("cancelled", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let _woken = woken(&mut session);
    let _gate = hold(&mut session);
    open(&mut session, &path);
    call(&mut session, "doc.links", json!({}));
    let jobs = jobs_of_the_command(&mut session);
    call(&mut session, "job.cancel", json!({"job": jobs[0]["job"]}));
    let again = call(&mut session, "doc.links", json!({}));
    assert_eq!(again["complete"], false);
    let jobs = jobs_of_the_command(&mut session);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0]["state"], "cancelled");
}

// The option.

#[test]
fn with_the_option_off_there_are_no_links_no_job_and_complete_is_true() {
    let (_dir, _, path) = project("off", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let _woken = woken(&mut session);
    call(
        &mut session,
        "config.set",
        json!({"name": "nav.implicit_links", "value": false}),
    );
    open(&mut session, &path);
    let current = call(&mut session, "doc.links", json!({}));
    assert_eq!(current["complete"], true);
    assert_eq!(implicit(&current), Vec::<&Value>::new());
    let by_path = call(&mut session, "doc.links", json!({ "path": path }));
    assert_eq!(by_path["complete"], true);
    assert_eq!(implicit(&by_path), Vec::<&Value>::new());
    assert_eq!(jobs_of_the_command(&mut session), Vec::<Value>::new());
}

#[test]
fn what_was_found_is_kept_while_the_option_is_off() {
    let (_dir, _, path) = project("kept", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    open(&mut session, &path);
    assert_eq!(
        implicit(&call(&mut session, "doc.links", json!({}))).len(),
        1
    );
    call(
        &mut session,
        "config.set",
        json!({"name": "nav.implicit_links", "value": false}),
    );
    let off = call(&mut session, "doc.links", json!({}));
    assert_eq!(implicit(&off).len(), 0);
    assert_eq!(session.current_document().unwrap().links().count(), 0);
    call(
        &mut session,
        "config.set",
        json!({"name": "nav.implicit_links", "value": true}),
    );
    assert_eq!(
        implicit(&call(&mut session, "doc.links", json!({}))).len(),
        1
    );
}

#[test]
fn doc_links_of_an_open_markdown_file_by_path_weaves_its_mentions() {
    let (_dir, _, path) = project("open-by-path", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    open(&mut session, &path);
    let result = call(&mut session, "doc.links", json!({ "path": path }));
    assert_eq!(result["complete"], true);
    assert_eq!(implicit(&result).len(), 1);
}
