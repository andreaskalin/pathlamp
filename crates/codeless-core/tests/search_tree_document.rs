//! The `results` document a `search.tree` job fills, through the
//! dispatcher: its shape, its growth as `search.progressed` is
//! collected, the links in it, the cap notice, sanitising, and the
//! cursor staying where the reader put it. No test sleeps: a test that
//! needs the job held running holds its worker in the job waker.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use codeless_command::Event;
use codeless_core::Session;
use codeless_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A throwaway project, removed on drop.
struct Project(PathBuf);

impl Project {
    fn new() -> Project {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-search-doc-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project(fs::canonicalize(dir).unwrap());
        project.write("crates/a/main.rs", "// a\nfn main() {}\n");
        project.write(
            "crates/b/main.rs",
            "fn main() {\n    b();\n}\nfn main() {}\n",
        );
        project.write("crates/c/lib.rs", "pub fn c() {}\n");
        project
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn path(&self, file: &str) -> String {
        self.0.join(file).to_string_lossy().into_owned()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn start(session: &mut Session, project: &Project, pattern: &str) -> String {
    let handle = call(
        session,
        "search.tree",
        json!({"pattern": pattern, "path": project.path("crates")}),
    );
    handle_job(&handle)
        .unwrap_or_else(|| panic!("not a handle: {handle}"))
        .to_owned()
}

/// The lines of the current document's text.
fn lines(session: &mut Session) -> Vec<String> {
    call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

fn blocks(session: &mut Session) -> Vec<Value> {
    call(session, "doc.blocks", json!({}))["blocks"]
        .as_array()
        .unwrap()
        .clone()
}

fn revision(session: &mut Session) -> u64 {
    call(session, "doc.info", json!({}))["revision"]
        .as_u64()
        .unwrap()
}

/// The link target of a block, if it has a link.
fn target(block: &Value) -> Option<String> {
    block["spans"][0]["link"]["target"]
        .as_str()
        .map(str::to_owned)
}

#[test]
fn the_document_is_a_results_document_with_a_name_line_per_file_and_a_line_per_match() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(&mut session, &project, "fn main");
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["kind"], "results");
    assert_eq!(info["path"], "results:search.tree");
    assert_eq!(
        lines(&mut session),
        [
            "crates/a/main.rs",
            "  2: fn main() {}",
            "crates/b/main.rs",
            "  1: fn main() {",
            "  4: fn main() {}",
        ]
    );
    let (a, b) = (
        project.path("crates/a/main.rs"),
        project.path("crates/b/main.rs"),
    );
    let targets: Vec<Option<String>> = blocks(&mut session).iter().map(target).collect();
    assert_eq!(
        targets,
        [
            Some(a.clone()),
            Some(format!("{a}:2:1")),
            Some(b.clone()),
            Some(format!("{b}:1:1")),
            Some(format!("{b}:4:1")),
        ]
    );
    // The same document by its id.
    let by_id = call(
        &mut session,
        "doc.blocks",
        json!({"path": "results:search.tree"}),
    );
    assert_eq!(by_id["blocks"].as_array().unwrap().len(), 5);
}

/// The events on `events` until `search.finished`, with the document
/// looked at each time the main thread has collected the worker's reports.
fn growth(
    session: &mut Session,
    wakes: &Receiver<()>,
    events: &Receiver<Event>,
) -> Vec<(usize, u64, usize)> {
    let mut seen = Vec::new();
    loop {
        wakes
            .recv_timeout(TIMEOUT)
            .expect("the worker wakes the loop");
        session.collect_jobs();
        let mut progressed = 0;
        let mut finished = false;
        for event in events.try_iter() {
            finished |= event.name == "search.finished";
            progressed += usize::from(event.name == "search.progressed");
        }
        if progressed > 0 {
            seen.push((blocks(session).len(), revision(session), progressed));
        }
        if finished {
            return seen;
        }
    }
}

#[test]
fn the_blocks_are_there_and_the_revision_is_higher_when_the_progress_event_is_seen() {
    let project = Project::new();
    project.write("crates/d/many.rs", &"fn main() {}\n".repeat(450));
    let mut session = Session::new();
    let events = session.registry().bus().subscribe("search.*");
    let (woken, wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    let before = {
        let job = start(&mut session, &project, "fn main");
        assert!(!job.is_empty());
        (blocks(&mut session).len(), revision(&mut session))
    };
    assert_eq!(before.0, 0);
    let seen = growth(&mut session, &wakes, &events);
    assert!(!seen.is_empty());
    let mut last = before;
    for (count, revision, _) in seen {
        assert!(count > last.0, "{count} blocks after {last:?}");
        assert!(revision > last.1, "revision {revision} after {last:?}");
        last = (count, revision);
    }
    // Two blocks for a, three for b, 451 for the big file.
    assert_eq!(last.0, 2 + 3 + 451);
}

#[test]
fn following_a_match_link_opens_the_file_at_the_line_and_a_file_link_at_line_1() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(&mut session, &project, "fn main");
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let followed = call(&mut session, "nav.follow", json!({"link": "l5"}));
    assert_eq!(
        followed["location"]["path"],
        project.path("crates/b/main.rs")
    );
    assert_eq!(followed["location"]["pos"]["line"], 4);
    assert_eq!(followed["location"]["pos"]["col"], 1);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], "results:search.tree");
    let followed = call(&mut session, "nav.follow", json!({"link": "l3"}));
    assert_eq!(
        followed["location"]["path"],
        project.path("crates/b/main.rs")
    );
    assert_eq!(followed["location"]["pos"]["line"], 1);
}

#[test]
fn reaching_the_cap_ends_the_document_with_one_notice_and_no_link() {
    let project = Project::new();
    project.write("crates/z/big.rs", &"fn main() {}\n".repeat(5_001));
    let mut session = Session::new();
    let job = start(&mut session, &project, "fn main");
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let lines = lines(&mut session);
    let notices: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("not listed"))
        .collect();
    assert_eq!(notices, ["not listed: more than 5000 matches"]);
    assert_eq!(lines.last().unwrap(), "not listed: more than 5000 matches");
    let blocks = blocks(&mut session);
    assert_eq!(target(blocks.last().unwrap()), None);
    let matches = lines.iter().filter(|l| l.starts_with("  ")).count();
    assert_eq!(matches, 5_000);
}

#[test]
fn a_matched_line_and_a_file_name_with_controls_are_shown_with_them_replaced() {
    let project = Project::new();
    project.write(
        "crates/e/odd\u{1b}[2J.rs",
        "needle \u{1b}[31m red \u{85} next \u{202e} flipped\n",
    );
    let mut session = Session::new();
    let job = start(&mut session, &project, "needle");
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let text = call(&mut session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    for bad in ['\u{1b}', '\u{85}', '\u{202e}'] {
        assert!(!text.contains(bad), "{text:?}");
    }
    assert!(
        text.contains("needle \u{fffd}[31m red \u{fffd} next"),
        "{text:?}"
    );
    assert!(text.starts_with("crates/e/odd\u{fffd}[2J.rs\n"), "{text:?}");
    let shown: String = blocks(&mut session)
        .iter()
        .flat_map(|b| b["spans"].as_array().unwrap().clone())
        .map(|s| s["text"].as_str().unwrap().to_owned())
        .collect();
    for bad in ['\u{1b}', '\u{85}', '\u{202e}'] {
        assert!(!shown.contains(bad), "{bad:?} in {shown}");
    }
}

/// A waker that holds the worker on its first call, until the returned
/// sender releases it, and reports every call.
fn holding_waker(session: &mut Session) -> (Receiver<()>, Sender<()>) {
    let (woken, wakes) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let released = Arc::new(Mutex::new(Some(released)));
    session.set_job_waker(move || {
        let _ = woken.send(());
        if let Some(released) = released.lock().unwrap().take() {
            let _ = released.recv_timeout(TIMEOUT);
        }
    });
    (wakes, release)
}

#[test]
fn the_cursor_stays_on_its_line_while_later_batches_land() {
    let project = Project::new();
    project.write("crates/d/many.rs", &"fn main() {}\n".repeat(450));
    let mut session = Session::new();
    let (wakes, release) = holding_waker(&mut session);
    let job = start(&mut session, &project, "fn main");
    wakes.recv_timeout(TIMEOUT).expect("the first batch");
    session.collect_jobs();
    call(
        &mut session,
        "nav.goto",
        json!({"path": "results:search.tree", "line": 3}),
    );
    let before = revision(&mut session);
    release.send(()).unwrap();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert!(revision(&mut session) > before);
    let info = call(&mut session, "session.info", json!({}));
    assert_eq!(info["location"]["pos"]["line"], 3);
}

#[test]
fn a_second_search_replaces_the_document_and_the_first_one_appends_nothing() {
    let project = Project::new();
    let mut session = Session::new();
    let (wakes, release) = holding_waker(&mut session);
    let first = start(&mut session, &project, "fn main");
    wakes.recv_timeout(TIMEOUT).expect("the first batch");
    // The first job's batch is queued and not yet collected.
    let second = start(&mut session, &project, "pub fn");
    release.send(()).unwrap();
    session.wait_job(&second, Some(TIMEOUT)).unwrap();
    session.collect_jobs();
    assert_eq!(
        lines(&mut session),
        ["crates/c/lib.rs", "  1: pub fn c() {}"]
    );
    assert_ne!(first, second);
}

#[test]
fn a_match_not_at_the_start_of_its_line_links_to_its_column() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(&mut session, &project, "main()");
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let a = project.path("crates/a/main.rs");
    let targets: Vec<Option<String>> = blocks(&mut session).iter().map(target).collect();
    assert_eq!(targets[1], Some(format!("{a}:2:4")));
    let followed = call(&mut session, "nav.follow", json!({"link": "l2"}));
    assert_eq!(followed["location"]["pos"]["line"], 2);
    assert_eq!(followed["location"]["pos"]["col"], 4);
}

#[test]
fn doc_text_takes_the_id_of_an_open_results_document() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(&mut session, &project, "fn main");
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let current = lines(&mut session).join("\n");
    let by_id = call(
        &mut session,
        "doc.text",
        json!({"path": "results:search.tree"}),
    );
    assert_eq!(by_id["text"], current.as_str());
    let ranged = call(
        &mut session,
        "doc.text",
        json!({"path": "results:search.tree", "range": {"start": {"line": 1}, "end": {"line": 2}}}),
    );
    assert!(
        ranged["text"]
            .as_str()
            .unwrap()
            .starts_with("crates/a/main.rs"),
        "{ranged}"
    );
}

#[test]
fn doc_text_of_a_path_that_is_neither_open_nor_on_disk_is_not_found() {
    let mut session = Session::new();
    let err = session
        .dispatch("doc.text", json!({"path": "results:search.tree"}))
        .unwrap_err();
    assert_eq!(err.code(), codeless_command::code::NOT_FOUND);
}

#[test]
fn doc_text_of_a_file_on_disk_is_still_read_from_disk() {
    let project = Project::new();
    let mut session = Session::new();
    let text = call(
        &mut session,
        "doc.text",
        json!({"path": project.path("crates/c/lib.rs")}),
    );
    assert_eq!(text["text"], "pub fn c() {}\n");
}
