//! A document that another program holds a lease on and does not give
//! back: what opens or reads it ends within three seconds with an error
//! that says so, and what was there stays. One that is given back is
//! waited for (story leased-document-in-time).
//!
//! The commands run in the test process, one after the other as on the
//! main loop. A lease that is kept is given back after [`KEPT`], long
//! before the system takes it back, so that a command that waits for it
//! ends too. Linux only.
#![cfg(target_os = "linux")]

mod common;
#[path = "../../../test-support/lease.rs"]
mod lease;
mod project_files_common;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use lease::Lease;
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use project_files_common::Project;
use serde_json::{Value, json};

/// How long a lease is kept that is not given back in time.
const KEPT: Duration = Duration::from_secs(6);
/// A command ends this long after it has first asked for the file.
const MOST: Duration = Duration::from_secs(3);
/// How long a holder takes that gives the lease back.
const A_WHILE: Duration = Duration::from_millis(500);

const MAIN: &str = "# Main\n\n[go](leased.md) [plain](plain)\n\nthe place\n";
const LEASED: &str = "# Leased\n\nits text\n";

/// A directory with `main.md`, `leased.md` and `plain`, removed on drop.
struct Files {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Files {
    fn new() -> Files {
        let temp = tempfile::Builder::new().prefix("pl-ld-").tempdir().unwrap();
        let files = Files {
            root: fs::canonicalize(temp.path()).unwrap(),
            _temp: temp,
        };
        fs::create_dir(files.root.join(".git")).unwrap();
        files.write("main.md", MAIN);
        files.write("leased.md", LEASED);
        files.write("plain", LEASED);
        files
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.root.join(name), text).unwrap();
    }

    fn path(&self, name: &str) -> String {
        self.root.join(name).to_str().unwrap().to_owned()
    }

    fn lease(&self, name: &str, after: Duration) -> Lease {
        Lease::given_back(&self.root.join(name), after)
    }
}

#[track_caller]
fn ok(session: &mut Session, method: &str, params: Value) -> Value {
    let asked = format!("{method} {params}");
    session
        .dispatch(method, params)
        .unwrap_or_else(|error| panic!("{asked}: {error:?}"))
}

/// What a failed command must leave as it was.
fn state(session: &mut Session) -> Vec<Value> {
    [
        ("doc.list", json!({})),
        ("doc.text", json!({})),
        ("doc.info", json!({})),
        ("nav.history", json!({})),
        ("mark.list", json!({})),
        ("nav.breadcrumbs", json!({})),
    ]
    .map(|(method, params)| ok(session, method, params))
    .into()
}

/// The error of a file whose lease is kept: which file, and why.
#[track_caller]
fn assert_leased(error: &pathlamp_command::Error, path: &str) {
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.unreadable", "{error:?}");
    let message = error.message();
    assert!(
        message.contains(path) && message.contains("another program"),
        "{error:?}"
    );
}

/// `attempt` says how long it took and judges what came of it: the
/// fastest of some counts, as a busy machine only adds time.
#[track_caller]
fn in_time(mut attempt: impl FnMut() -> Duration) {
    let mut fastest = Duration::MAX;
    for _ in 0..3 {
        fastest = fastest.min(attempt());
        if fastest <= MOST {
            return;
        }
    }
    panic!("it ended {fastest:?} after it first asked for the file");
}

/// `method`, after `before`, is refused in time while the lease of
/// `leased.md` is kept, changes nothing, and gives what it should once
/// the lease is given back.
#[track_caller]
fn refused_in_time(
    before: impl Fn(&mut Session, &Files),
    method: &str,
    params: impl Fn(&Files) -> Value,
) {
    refused_in_time_for("leased.md", before, method, params);
}

/// [`refused_in_time`] for the file `name`.
#[track_caller]
fn refused_in_time_for(
    name: &str,
    before: impl Fn(&mut Session, &Files),
    method: &str,
    params: impl Fn(&Files) -> Value,
) {
    in_time(|| {
        let files = Files::new();
        let mut session = Session::new();
        before(&mut session, &files);
        let was = state(&mut session);
        let lease = files.lease(name, KEPT);
        let answer = session.dispatch(method, params(&files));
        let took = lease.asked_at().expect("nobody opened the file").elapsed();
        match answer {
            Ok(result) => panic!("{method} waited {took:?} for the lease and gave {result}"),
            Err(error) => assert_leased(&error, &files.path(name)),
        }
        assert_eq!(state(&mut session), was, "{method}");
        drop(lease);
        ok(&mut session, method, params(&files));
        took
    });
}

/// `main.md` open at its last line, with a mark.
fn in_main(session: &mut Session, files: &Files) {
    let main = files.path("main.md");
    ok(session, "doc.open", json!({ "path": main }));
    ok(session, "nav.update", json!({"line": 5, "col": 5}));
    ok(session, "mark.set", json!({"name": "m"}));
}

/// `leased.md` was open, with the mark `L`, and is closed; `main.md` is
/// after it in the history.
fn after_leased(session: &mut Session, files: &Files) {
    let leased = files.path("leased.md");
    ok(session, "doc.open", json!({ "path": leased }));
    ok(session, "mark.set", json!({"name": "L", "line": 3}));
    in_main(session, files);
    ok(session, "doc.close", json!({ "path": leased }));
}

fn path(files: &Files) -> Value {
    json!({ "path": files.path("leased.md") })
}

#[test]
fn doc_open_ends_in_time_and_leaves_what_was_open() {
    refused_in_time(in_main, "doc.open", path);
}

#[test]
fn nav_follow_ends_in_time_and_leaves_what_was_open() {
    refused_in_time(in_main, "nav.follow", |_| json!({"link": "l1"}));
}

/// A file whose name does not say its kind is opened twice, first to tell
/// whether it is binary: the two share the time.
#[test]
fn nav_follow_to_a_file_with_no_extension_ends_in_time() {
    refused_in_time_for("plain", in_main, "nav.follow", |_| json!({"link": "l2"}));
}

#[test]
fn nav_back_to_a_closed_document_ends_in_time_and_stays() {
    refused_in_time(after_leased, "nav.back", |_| json!({}));
}

#[test]
fn mark_jump_to_a_closed_document_ends_in_time_and_stays() {
    refused_in_time(after_leased, "mark.jump", |_| json!({"name": "L"}));
}

/// Those that only read the file and do not open it, each by its own way.
#[test]
fn doc_parse_ends_in_time() {
    refused_in_time(in_main, "doc.parse", path);
}

#[test]
fn doc_text_ends_in_time() {
    refused_in_time(in_main, "doc.text", path);
}

#[test]
fn doc_links_ends_in_time() {
    refused_in_time(in_main, "doc.links", path);
}

#[test]
fn doc_reload_ends_in_time_and_keeps_the_text_the_place_and_the_marks() {
    let open = |session: &mut Session, files: &Files| {
        let leased = files.path("leased.md");
        ok(session, "doc.open", json!({ "path": leased }));
        ok(session, "nav.update", json!({"line": 3, "col": 5}));
        ok(session, "mark.set", json!({"name": "m"}));
        files.write("leased.md", "# Leased\n\nmore\n\nits text\n");
    };
    refused_in_time(open, "doc.reload", |_| json!({}));
    refused_in_time(open, "doc.reload", path);
}

/// `doc.links` with `check` reads each document that a link names a
/// heading of. All of them share the time, and a link to one that cannot
/// be read is not said to be broken, as now.
#[test]
fn the_documents_that_one_command_reads_share_the_time() {
    in_time(|| {
        let files = Files::new();
        let names = ["a.md", "b.md", "c.md"];
        let links: String = names
            .iter()
            .map(|name| format!("[{name}]({name}#leased)\n"))
            .collect();
        files.write("main.md", &links);
        let mut session = Session::new();
        in_main_of(&mut session, &files);
        let leases = names.map(|name| {
            files.write(name, LEASED);
            files.lease(name, KEPT)
        });
        let links = ok(&mut session, "doc.links", json!({"check": true}));
        let took = leases[0]
            .asked_at()
            .expect("nobody opened the first file")
            .elapsed();
        let links = links["links"].as_array().unwrap();
        assert_eq!(links.len(), names.len(), "{links:?}");
        assert!(links.iter().all(|link| link["broken"] != true), "{links:?}");
        took
    });
}

/// So do the files that one question for a symbol looks into; one that is
/// not leased is read also when the time is up.
#[test]
fn the_files_that_a_question_for_a_symbol_reads_share_the_time() {
    in_time(|| {
        let files = Files::new();
        let names = ["a.c", "b.c", "c.c"];
        let mut tags = String::new();
        for name in names.iter().chain(&["free.c"]) {
            files.write(name, "int helper;\n");
            tags += &format!("helper\t{name}\t1;\"\tf\n");
        }
        files.write("tags", &tags);
        let mut session = Session::new();
        in_main_of(&mut session, &files);
        let leases = names.map(|name| files.lease(name, KEPT));
        let found = ok(&mut session, "sym.definition", json!({"name": "helper"}));
        let took = leases[0]
            .asked_at()
            .expect("nobody opened the first file")
            .elapsed();
        let paths: Vec<&Value> = found["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|candidate| &candidate["location"]["path"])
            .collect();
        assert_eq!(paths, [&json!(files.path("free.c"))], "after {took:?}");
        took
    });
}

fn in_main_of(session: &mut Session, files: &Files) {
    let main = files.path("main.md");
    ok(session, "doc.open", json!({ "path": main }));
}

/// The time is each command's own: what one has waited is not taken from
/// the next.
#[test]
fn a_command_after_one_that_gave_up_waits_again() {
    let files = Files::new();
    files.write("other.md", "# Other\n");
    let mut session = Session::new();
    let kept = files.lease("leased.md", KEPT);
    let answer = session.dispatch("doc.open", path(&files));
    let error = answer.expect_err("doc.open waited for the lease");
    assert_leased(&error, &files.path("leased.md"));
    let given_back = files.lease("other.md", A_WHILE);
    let other = json!({ "path": files.path("other.md") });
    ok(&mut session, "doc.open", other);
    given_back.assert_was_asked_back();
    drop(kept);
}

/// A holder that gives the lease back in time.
#[test]
fn guard_a_lease_that_is_given_back_is_waited_for() {
    type Case = (fn(&mut Session, &Files), &'static str, fn(&Files) -> Value);
    let cases: [Case; 6] = [
        (in_main, "doc.open", path),
        (in_main, "nav.goto", path),
        (in_main, "nav.follow", |_| json!({"link": "l1"})),
        (after_leased, "nav.back", |_| json!({})),
        (after_leased, "mark.jump", |_| json!({"name": "L"})),
        (after_leased, "nav.jump", |_| json!({"index": 0})),
    ];
    for (before, method, params) in cases {
        let files = Files::new();
        let mut session = Session::new();
        before(&mut session, &files);
        let lease = files.lease("leased.md", A_WHILE);
        ok(&mut session, method, params(&files));
        lease.assert_was_asked_back();
        let text = ok(&mut session, "doc.text", json!({}));
        assert_eq!(text["text"], LEASED, "{method}");
    }
}

#[test]
fn guard_a_reload_waits_for_a_lease_that_is_given_back() {
    let files = Files::new();
    let mut session = Session::new();
    let opened = ok(&mut session, "doc.open", path(&files));
    files.write("leased.md", "# Leased\n\nnew\n");
    let lease = files.lease("leased.md", A_WHILE);
    let reloaded = ok(&mut session, "doc.reload", json!({}));
    lease.assert_was_asked_back();
    assert_eq!(
        reloaded["revision"].as_u64().unwrap(),
        opened["revision"].as_u64().unwrap() + 1
    );
    let text = ok(&mut session, "doc.text", json!({}));
    assert_eq!(text["text"], "# Leased\n\nnew\n");
}

/// Two commands may together take longer than one has.
#[test]
fn guard_each_command_has_time_of_its_own() {
    let files = Files::new();
    let mut session = Session::new();
    for name in ["leased.md", "main.md"] {
        let lease = files.lease(name, Duration::from_millis(1300));
        ok(
            &mut session,
            "doc.open",
            json!({ "path": files.path(name) }),
        );
        lease.assert_was_asked_back();
    }
}

/// A job's worker reads the file before git runs; the job ends with the
/// error.
#[test]
fn git_blame_ends_in_time() {
    in_time(|| {
        let files = Files::new();
        let mut session = Session::new();
        let lease = files.lease("leased.md", KEPT);
        let handle = ok(&mut session, "git.blame", path(&files));
        let job = handle_job(&handle).unwrap().to_owned();
        let ended = session.wait_job(&job, Some(KEPT * 3));
        let took = lease.asked_at().expect("nobody opened the file").elapsed();
        let error = ended.expect_err("there is no repository");
        assert_leased(&error, &files.path("leased.md"));
        took
    });
}

/// The program run once: it ends in time with the error on standard
/// error, and prints the other files there are.
#[track_caller]
fn program_refused_in_time(args: &[&str], stdout: &str) {
    in_time(|| {
        let project = Project::new();
        project.write("project/leased.md", LEASED);
        project.write("project/other.md", "other\n");
        let path = project.root.join("leased.md");
        let lease = Lease::given_back(&path, KEPT);
        let ended = project.pathlamp_within(KEPT * 3, args, "", None);
        let asked: Instant = lease.asked_at().expect("nobody opened the file");
        let took = asked.elapsed();
        assert_eq!(
            ended.code,
            Some(1),
            "{args:?} after {took:?}: {}",
            ended.stdout
        );
        assert_eq!(ended.stdout, stdout, "{args:?}");
        let error: Value = serde_json::from_str(&ended.stderr)
            .unwrap_or_else(|e| panic!("{args:?}: {e}: {}", ended.stderr));
        assert_eq!(error["code"], 1003, "{args:?}: {error}");
        assert_eq!(error["data"]["kind"], "doc.unreadable", "{args:?}: {error}");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains("another program"), "{args:?}: {error}");
        took
    });
}

#[test]
fn run_ends_in_time() {
    program_refused_in_time(&["run", "doc.open", "path=leased.md"], "");
}

#[test]
fn render_ends_in_time() {
    program_refused_in_time(&["render", "leased.md"], "");
}

/// With no terminal the files are printed one after the other.
#[test]
fn several_files_on_the_command_line_end_in_time_and_the_others_are_printed() {
    program_refused_in_time(&["leased.md", "other.md"], "other\n");
}

#[test]
fn guard_run_and_render_say_nothing_of_a_lease_that_is_given_back() {
    let cases: [&[&str]; 3] = [
        &["run", "doc.open", "path=leased.md"],
        &["render", "leased.md"],
        &["leased.md", "other.md"],
    ];
    for args in cases {
        let ended = [false, true].map(|leased| {
            let project = Project::new();
            project.write("project/leased.md", LEASED);
            project.write("project/other.md", "other\n");
            let path = project.root.join("leased.md");
            let lease = leased.then(|| Lease::given_back(&path, A_WHILE));
            let ended = project.pathlamp(args, "");
            if let Some(lease) = lease {
                lease.assert_was_asked_back();
            }
            assert_eq!(ended.stderr, "", "{args:?}");
            assert_eq!(ended.code, Some(0), "{args:?}");
            ended.stdout.replace(project.root.to_str().unwrap(), "")
        });
        assert_eq!(ended[0], ended[1], "{args:?}");
    }
}
