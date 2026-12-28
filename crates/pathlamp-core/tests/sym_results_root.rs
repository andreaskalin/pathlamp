//! `g d` on a line of a results list looks in the project of that
//! line's file, not in that of the working directory.

mod sym_support;

use pathlamp_core::Session;
use serde_json::{Value, json};

use sym_support::{Scratch, call, index_root, project, write};

/// Two more uses of `dispatch`, so the list has three lines.
const UTIL_RS: &str = "fn helper() {\n    dispatch(\"a\");\n    dispatch(\"b\");\n}\n";

fn index_jobs(session: &mut Session) -> usize {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "sym.index")
        .count()
}

/// A session that has indexed the scratch project, shows the
/// references of `dispatch` as a list, and has not been in the project
/// directory: its working directory is that of the test.
fn listing(scratch: &Scratch) -> Session {
    let root = project(scratch);
    write(&root, "src/util.rs", UTIL_RS);
    let mut session = Session::new();
    session.set_cache_dir(Some(scratch.cache()));
    index_root(&mut session, &scratch.root());
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("src/main.rs")}),
    );
    let result = call(&mut session, "sym.references", json!({"name": "dispatch"}));
    assert_eq!(result["complete"], true, "{result}");
    assert_eq!(result["document"]["kind"], "results", "{result}");
    session
}

#[test]
fn definition_on_a_line_of_the_list_answers_from_the_project_and_starts_no_index() {
    let scratch = Scratch::new("results-root");
    let mut session = listing(&scratch);
    let jobs = index_jobs(&mut session);
    let result: Value = call(
        &mut session,
        "sym.definition",
        json!({"name": "dispatch", "line": 2}),
    );
    assert_eq!(result["complete"], true, "{result}");
    assert_eq!(index_jobs(&mut session), jobs);
}

#[test]
fn definition_with_the_cursor_on_a_line_of_the_list_answers_from_the_project() {
    let scratch = Scratch::new("results-cursor");
    let mut session = listing(&scratch);
    let jobs = index_jobs(&mut session);
    call(
        &mut session,
        "nav.goto",
        json!({"path": "results:sym.references:dispatch", "line": 2}),
    );
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["complete"], true, "{result}");
    assert_eq!(index_jobs(&mut session), jobs);
}

#[test]
fn references_on_a_line_of_the_list_answers_from_the_project_and_starts_no_index() {
    let scratch = Scratch::new("results-refs");
    let mut session = listing(&scratch);
    let jobs = index_jobs(&mut session);
    let result = call(
        &mut session,
        "sym.references",
        json!({"name": "dispatch", "line": 2}),
    );
    assert_eq!(result["complete"], true, "{result}");
    assert_eq!(index_jobs(&mut session), jobs);
}

/// Waits for the `sym.index` job that runs, if one does.
fn waited_for_index(session: &mut Session) {
    let jobs = call(session, "job.list", json!({}))["jobs"].clone();
    for job in jobs.as_array().unwrap() {
        if job["state"] == "running" && job["command"] == "sym.index" {
            session
                .wait_job(job["job"].as_str().unwrap(), None)
                .unwrap();
        }
    }
}

/// The list is of a search over both projects, and the one indexed last is
/// that of the other line.
#[test]
fn a_line_with_a_link_asks_in_the_project_of_the_file_it_links_to() {
    let scratch = Scratch::new("results-link");
    let root = project(&scratch);
    let other = scratch.other_root();
    write(&other, "x.rs", "fn caller() {\n    dispatch(\"c\");\n}\n");
    let mut session = Session::new();
    session.set_cache_dir(Some(scratch.cache()));
    session.set_job_waker(|| {});
    index_root(&mut session, &root);
    index_root(&mut session, &other);
    let search = call(
        &mut session,
        "search.tree",
        json!({"pattern": "dispatch(\"", "path": root.parent().unwrap()}),
    );
    session
        .wait_job(search["job"].as_str().unwrap(), None)
        .unwrap();

    for (file, expected) in [("main.rs", "src/main.rs:"), ("x.rs", "x.rs:")] {
        let list = "results:search.tree";
        call(&mut session, "nav.goto", json!({"path": list, "line": 1}));
        let text = call(&mut session, "doc.text", json!({}));
        let lines: Vec<&str> = text["text"].as_str().unwrap().lines().collect();
        let heading = lines.iter().position(|line| line.ends_with(file)).unwrap();
        // The match under the heading of the file.
        let asked = json!({"name": "dispatch", "line": heading + 2});
        call(&mut session, "sym.references", asked.clone());
        waited_for_index(&mut session);
        call(&mut session, "nav.goto", json!({"path": list, "line": 1}));
        let result = call(&mut session, "sym.references", asked);

        assert_eq!(result["complete"], true, "{file}: {result}");
        let found = call(&mut session, "doc.text", json!({}));
        let found = found["text"].as_str().unwrap();
        assert!(
            found.lines().all(|line| line.starts_with(expected)),
            "{file}: {found}"
        );
    }
}
