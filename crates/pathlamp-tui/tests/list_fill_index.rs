//! A list waits for the index of its own project, whatever else is
//! indexed or asked meanwhile: see `list_fill_common`.

mod list_fill_common;

use std::sync::{Arc, Condvar, Mutex};

use list_fill_common::*;
use pathlamp_index::{Found, ScopeSource, SourceName, SymbolSource};
use serde_json::{Value, json};

/// Every list here is of `helper`; its entries in [`two_open`].
const ENTRIES: [&str; 3] = ["main.rs:4:", "other.rs:2:", "zz.rs:2:"];

fn jobs(f: &mut Fixture) -> Vec<Value> {
    let jobs = ok(&mut f.view, "job.list", json!({}));
    let jobs = jobs["jobs"].as_array().unwrap().iter();
    jobs.filter(|job| job["command"] == "sym.index")
        .cloned()
        .collect()
}

/// Turns the loop until no `sym.index` job runs and none was started when
/// the last one ended. Returns how many there have been. `job.list` itself
/// collects a job, and the viewer acts on its end after the answer, so it
/// is asked twice.
fn until_idle(f: &mut Fixture) -> usize {
    let mut idle = 0;
    loop {
        let jobs = jobs(f);
        let running = jobs.iter().any(|job| job["state"] == "running");
        idle = if running { 0 } else { idle + 1 };
        if idle == 2 {
            return jobs.len();
        }
        std::thread::yield_now();
    }
}

/// A second project, in the directory `b` of the first; its file.
fn another_project(f: &Fixture) -> String {
    let b = f.dir.join("b");
    std::fs::create_dir_all(b.join(".git")).unwrap();
    let file = b.join("x.rs");
    std::fs::write(&file, "fn bee() {}\nfn cee() { bee(); }\n").unwrap();
    file.to_str().unwrap().to_owned()
}

/// The commands with a list of `helper` in this build.
fn lists(f: &mut Fixture) -> &'static [&'static str] {
    if f.has_extents() {
        &["references", "callers"]
    } else {
        &["references"]
    }
}

/// The list is whole, but asked while another project is indexed, whose
/// index takes the place of its own.
#[test]
fn a_list_keeps_its_entries_when_another_project_is_indexed() {
    for command in lists(&mut two_open()) {
        let mut f = two_open();
        let root = f.dir.to_str().unwrap().to_owned();
        f.later("sym.index", json!({"path": root}));
        f.until_indexed();
        let b = another_project(&f);
        f.later("doc.open", json!({"path": b}));
        f.command("sym.references name=bee");
        f.command("nav.back");
        f.command("nav.back");
        f.command(&format!("sym.{command} name=helper"));
        f.keys(&["j"]);
        let shown = f.later("doc.text", json!({}));
        f.until_indexed();
        let partial = lines_of(&answered(&shown));
        assert_lines(&partial[..3], &ENTRIES);
        assert_eq!(partial.len(), 4, "{partial:?}");
        assert_lines(&f.lines()[..3], &ENTRIES);

        assert_eq!(until_idle(&mut f), 3, "one more, of the list's project");
        assert_eq!(f.current(), list(command, "helper"));
        assert_lines(&f.lines(), &ENTRIES);
        assert_eq!(f.here().1, 2);
        let status = f.status();
        assert!(status.contains("indexed: 3"), "{status}");
    }
}

/// A list that was left does not have its project indexed again.
#[test]
fn a_list_left_does_not_index_its_project_again() {
    let mut f = two_open();
    let b = another_project(&f);
    f.command("sym.references name=helper");
    f.later(
        "sym.index",
        json!({"path": std::path::Path::new(&b).parent()}),
    );
    f.command("nav.back");
    assert_eq!(until_idle(&mut f), 2);
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
}

#[test]
fn a_list_waits_for_the_index_job_that_replaced_the_one_it_waited_for() {
    for command in lists(&mut two_open()) {
        for other in [false, true] {
            let mut f = two_open();
            let b = another_project(&f);
            let root = if other {
                b.strip_suffix("/x.rs").unwrap().to_owned()
            } else {
                f.dir.to_str().unwrap().to_owned()
            };
            f.command(&format!("sym.{command} name=helper"));
            f.command(&format!("sym.index path={root}"));
            assert_eq!(until_idle(&mut f), if other { 3 } else { 2 });
            assert_eq!(f.current(), list(command, "helper"));
            assert_lines(&f.lines(), &ENTRIES);
            let status = f.status();
            assert!(status.contains("indexed: 3"), "{status}");
        }
    }
}

/// The shipped symbol source, held until the test lets it go on.
struct Held {
    inner: ScopeSource,
    open: Arc<(Mutex<bool>, Condvar)>,
}

impl SymbolSource for Held {
    fn id(&self) -> String {
        self.inner.id()
    }

    fn symbols(&self, path: &str, language: &str, text: &str) -> Option<Vec<Found>> {
        let mut open = self.open.0.lock().unwrap();
        while !*open {
            open = self.open.1.wait(open).unwrap();
        }
        self.inner.symbols(path, language, text)
    }

    fn which(&self, language: &str) -> Option<SourceName> {
        self.inner.which(language)
    }
}

/// The reader stopped the indexing: it is not started again for the list.
#[test]
fn an_index_job_that_was_cancelled_and_not_replaced_ends_the_wait() {
    let mut f = two_open();
    let open: Arc<(Mutex<bool>, Condvar)> = Arc::default();
    f.view.session_mut().set_symbol_source(Arc::new(Held {
        inner: ScopeSource::shipped(),
        open: open.clone(),
    }));
    f.command("sym.references name=helper");
    let job = loop {
        if let Some(job) = jobs(&mut f).pop() {
            break job["job"].clone();
        }
    };
    let partial = f.lines();
    f.later("job.cancel", json!({"job": job}));
    *open.0.lock().unwrap() = true;
    open.1.notify_all();
    assert_eq!(until_idle(&mut f), 1);
    assert_eq!(jobs(&mut f)[0]["state"], "cancelled");
    assert_eq!(f.lines(), partial);
    assert!(!f.status().contains("indexed"), "{}", f.status());
}

/// `g d` in the list on a word that has no definition.
#[test]
fn a_definition_not_found_in_the_list_does_not_keep_it_from_being_filled_in() {
    for command in lists(&mut two_open()) {
        let mut f = two_open();
        let before = f.history_len();
        f.command(&format!("sym.{command} name=helper"));
        f.later("view.cursor", json!({"line": 1, "col": 6}));
        f.keys(&["g", "d"]);
        let status = f.later("view.render", json!({}));
        assert_eq!(until_idle(&mut f), 1, "no other project is indexed");
        let status = answered(&status)["lines"].to_string();
        assert!(status.contains("no definition of `rs`"), "{status}");
        assert_eq!(f.current(), list(command, "helper"));
        assert_lines(&f.lines(), &ENTRIES);
        assert_eq!(f.history_len(), before + 1);
    }
}

/// `main.rs` with a call of `leaf` beside that of `helper`; `other.rs`
/// defines both.
fn defined_elsewhere() -> Fixture {
    let main = "fn helper() {}\n\nfn main() {\n    helper(); leaf();\n}\n";
    let other = "fn helper() {}\nfn leaf() {}\nfn more() {\n    helper();\n}\n";
    build(&[("main.rs", main), ("other.rs", other)], &[])
}

/// Both are asked again: the list is filled in, and the definition that
/// the index brings is gone to, from the list.
#[test]
fn a_definition_the_index_brings_is_gone_to_from_the_filled_list() {
    let mut f = defined_elsewhere();
    f.command("sym.references name=helper");
    f.later("view.cursor", json!({"line": 1, "col": 23}));
    f.keys(&["g", "d"]);
    let shown = f.later("doc.info", json!({}));
    assert_eq!(until_idle(&mut f), 1);
    assert_eq!(answered(&shown)["path"], list("references", "helper"));
    assert_eq!(f.here(), ("other.rs".to_owned(), 2));
    let status = f.status();
    assert!(status.contains("indexed: 1 definition"), "{status}");
    ok(&mut f.view, "nav.back", json!({}));
    assert_lines(&f.lines(), &["main.rs:4:", "other.rs:4:"]);
}

/// A definition followed from a list is asked again for the project of the
/// list, not for that of the working directory.
#[test]
fn a_definition_followed_from_a_list_is_asked_again_in_its_project() {
    let mut f = defined_elsewhere();
    f.command("sym.references name=helper");
    f.later("view.cursor", json!({"line": 1, "col": 13}));
    f.keys(&["g", "d"]);
    let at = f.later("session.info", json!({}));
    assert_eq!(until_idle(&mut f), 1, "no other project is indexed");
    assert_eq!(place_of(&answered(&at)), ("main.rs".to_owned(), 1));
    assert_eq!(f.current(), list("definition", "helper"));
    assert_lines(&f.lines(), &["main.rs:1:", "other.rs:1:"]);
}
