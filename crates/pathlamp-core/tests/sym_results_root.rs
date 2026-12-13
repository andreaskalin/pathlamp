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
