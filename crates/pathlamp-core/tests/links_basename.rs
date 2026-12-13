//! Bare file names (`doc.links`, `nav.follow`): a name that
//! `fs.resolve` does not find is matched as a path suffix against the
//! project's walked files. One match is an ordinary implicit link; a
//! name with several is a link whose following opens a `results`
//! document of them (P57).

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;

use serde_json::{Value, json};

use pathlamp_core::Session;

const WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// A project with `.git`, the `files` (path, text) and `notes.md` with
/// `notes` as its text; the project's directory, symlinks resolved.
fn project(test: &str, files: &[(&str, &str)], notes: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-basename-{test}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    for (path, text) in files {
        let path = base.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fs::write(base.join("notes.md"), notes).unwrap();
    (temp, base)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open_notes(session: &mut Session, base: &std::path::Path) -> String {
    let path = base.join("notes.md").to_string_lossy().into_owned();
    call(session, "doc.open", json!({ "path": path }));
    path
}

fn targets(result: &Value) -> Vec<String> {
    result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "implicit-path")
        .map(|l| l["target"].as_str().unwrap().to_owned())
        .collect()
}

fn file(base: &std::path::Path, relative: &str) -> String {
    base.join(relative).to_string_lossy().into_owned()
}

#[test]
fn a_bare_name_is_a_link_to_the_one_file_that_ends_with_it() {
    let (_dir, base) = project(
        "one",
        &[("docs/command-api.md", "# API\n")],
        "See command-api.md.\n",
    );
    let mut session = Session::new();
    let path = file(&base, "notes.md");
    let result = call(&mut session, "doc.links", json!({ "path": path }));
    assert_eq!(result["complete"], true);
    assert_eq!(targets(&result), ["docs/command-api.md"]);

    open_notes(&mut session, &base);
    let links = call(&mut session, "doc.links", json!({}));
    assert_eq!(targets(&links), ["docs/command-api.md"]);
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["kind"], "location");
    assert_eq!(
        followed["location"]["path"],
        file(&base, "docs/command-api.md")
    );
}

#[test]
fn a_line_after_a_bare_name_is_kept_in_the_target() {
    let (_dir, base) = project(
        "line",
        &[("docs/command-api.md", "one\ntwo\nthree\n")],
        "See command-api.md:2 and command-api.md (3, 1).\n",
    );
    let path = file(&base, "notes.md");
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert_eq!(
        targets(&result),
        ["docs/command-api.md:2", "docs/command-api.md:3:1"]
    );
}

#[test]
fn a_directory_part_that_does_not_resolve_is_matched_as_a_suffix() {
    let (_dir, base) = project(
        "suffix",
        &[
            ("crates/core/src/commands/doc.rs", "fn main() {}\n"),
            ("docs/command-api.md", "# API\n"),
        ],
        "In `commands/doc.rs` and also api.md here.\n",
    );
    let path = file(&base, "notes.md");
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert_eq!(targets(&result), ["crates/core/src/commands/doc.rs"]);
}

#[test]
fn a_name_that_resolves_as_written_is_not_matched_by_suffix() {
    let (_dir, base) = project(
        "written",
        &[("README.md", "root\n"), ("a/README.md", "a\n")],
        "See README.md.\n",
    );
    let path = file(&base, "notes.md");
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert_eq!(targets(&result), ["README.md"]);
    let mut session = Session::new();
    open_notes(&mut session, &base);
    call(&mut session, "doc.links", json!({}));
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["location"]["path"], file(&base, "README.md"));
}

#[test]
fn a_name_with_no_match_is_no_link() {
    let (_dir, base) = project("none", &[("docs/a.md", "a\n")], "See b.md and docs/c.md.\n");
    let path = file(&base, "notes.md");
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert!(targets(&result).is_empty());
}

#[test]
fn a_file_in_an_ignored_directory_is_not_offered() {
    let (_dir, base) = project(
        "ignored",
        &[
            (".gitignore", "build/\n"),
            ("build/command-api.md", "# built\n"),
        ],
        "See command-api.md.\n",
    );
    let path = file(&base, "notes.md");
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert!(targets(&result).is_empty());
}

#[test]
fn an_ignored_match_does_not_make_a_single_match_several() {
    let (_dir, base) = project(
        "ignored-one",
        &[
            (".gitignore", "build/\n"),
            ("build/command-api.md", "# built\n"),
            ("docs/command-api.md", "# API\n"),
        ],
        "See command-api.md.\n",
    );
    let path = file(&base, "notes.md");
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert_eq!(targets(&result), ["docs/command-api.md"]);
}

// Several matches.

fn readmes(test: &str, notes: &str) -> (tempfile::TempDir, PathBuf, Session) {
    let (dir, base) = project(
        test,
        &[
            ("a/README.md", "a one\na two\na three\n"),
            ("b/README.md", "b one\nb two\nb three\n"),
        ],
        notes,
    );
    let mut session = Session::new();
    open_notes(&mut session, &base);
    (dir, base, session)
}

#[test]
fn a_name_with_several_matches_is_a_link_with_the_name_as_its_target() {
    let (_dir, _, mut session) = readmes("several-link", "See README.md here.\n");
    let result = call(&mut session, "doc.links", json!({ "check": true }));
    assert_eq!(targets(&result), ["README.md"]);
    let link = &result["links"][0];
    assert_eq!(link["kind"], "implicit-path");
    assert_eq!(link["broken"], false);
}

#[test]
fn following_a_name_with_several_matches_opens_a_results_document_as_a_jump() {
    let (_dir, base, mut session) = readmes("several-follow", "See README.md here.\n");
    call(&mut session, "doc.links", json!({}));
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["kind"], "location");
    assert_eq!(followed["location"]["path"], "results:nav.follow:README.md");
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["kind"], "results");

    let listed = call(&mut session, "doc.links", json!({}));
    let links = listed["links"].as_array().unwrap();
    assert_eq!(links.len(), 2);
    assert_eq!(links[0]["target"], file(&base, "a/README.md"));
    assert_eq!(links[1]["target"], file(&base, "b/README.md"));
    let text = call(&mut session, "doc.text", json!({}));
    let text = text["text"].as_str().unwrap();
    assert_eq!(text, "a/README.md\nb/README.md");

    let second = call(&mut session, "nav.follow", json!({"link": links[1]["id"]}));
    assert_eq!(second["kind"], "location");
    assert_eq!(second["location"]["path"], file(&base, "b/README.md"));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], "results:nav.follow:README.md");
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], file(&base, "notes.md"));
}

#[test]
fn the_entries_of_a_name_with_a_line_carry_it() {
    let (_dir, base, mut session) = readmes("several-line", "See README.md:2:3 here.\n");
    let listed = call(&mut session, "doc.links", json!({}));
    assert_eq!(targets(&listed), ["README.md:2:3"]);
    call(&mut session, "nav.follow", json!({"link": "l1"}));
    let listed = call(&mut session, "doc.links", json!({}));
    let links = listed["links"].as_array().unwrap();
    assert_eq!(
        links[0]["target"],
        format!("{}:2:3", file(&base, "a/README.md"))
    );
    let followed = call(&mut session, "nav.follow", json!({"link": links[1]["id"]}));
    assert_eq!(followed["location"]["path"], file(&base, "b/README.md"));
    assert_eq!(followed["location"]["pos"]["line"], 2);
    assert_eq!(followed["location"]["pos"]["col"], 3);
}

#[test]
fn a_directory_part_with_several_matches_is_a_list_too() {
    let (_dir, base) = project(
        "several-dir",
        &[("x/src/lib.rs", "x\n"), ("y/src/lib.rs", "y\n")],
        "See src/lib.rs.\n",
    );
    let mut session = Session::new();
    open_notes(&mut session, &base);
    let result = call(&mut session, "doc.links", json!({}));
    assert_eq!(targets(&result), ["src/lib.rs"]);
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(
        followed["location"]["path"],
        "results:nav.follow:src/lib.rs"
    );
}

// A name from a walked tree is not trusted.

fn assert_no_control(value: &Value) {
    let all = serde_json::to_string(value).unwrap();
    assert!(!all.chars().any(char::is_control), "{all}");
}

#[test]
fn a_matched_path_with_a_control_character_or_a_percent_is_encoded_in_the_target() {
    let (_dir, base) = project(
        "hostile-one",
        &[("d\u{7}i%r/x.md", "x\n")],
        "See x.md and more.\n",
    );
    let mut session = Session::new();
    open_notes(&mut session, &base);
    let listed = call(&mut session, "doc.links", json!({}));
    assert_eq!(targets(&listed), ["d%07i%25r/x.md"]);
    assert_no_control(&listed);
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["location"]["path"], file(&base, "d\u{7}i%r/x.md"));
}

#[test]
fn the_lines_and_targets_of_a_list_of_walked_names_hold_no_control_character() {
    let (_dir, base) = project(
        "hostile-several",
        &[
            ("d\u{1b}[2J/x.md", "one\n"),
            ("e\u{7}/x.md", "two\n"),
            ("f/x.md", "three\n"),
        ],
        "See x.md.\n",
    );
    let mut session = Session::new();
    open_notes(&mut session, &base);
    call(&mut session, "doc.links", json!({}));
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["location"]["path"], "results:nav.follow:x.md");
    assert_no_control(&followed);
    let listed = call(&mut session, "doc.links", json!({}));
    assert_no_control(&listed);
    let links = listed["links"].as_array().unwrap();
    assert_eq!(links.len(), 3);
    assert_eq!(links[0]["target"], file(&base, "d%1B[2J/x.md"));
    let blocks = call(&mut session, "doc.blocks", json!({}));
    assert_no_control(&blocks);
    let third = call(&mut session, "nav.follow", json!({"link": links[2]["id"]}));
    assert_eq!(third["location"]["path"], file(&base, "f/x.md"));
    let first = call(&mut session, "nav.back", json!({}));
    assert_eq!(first["path"], "results:nav.follow:x.md");
    let first = call(&mut session, "nav.follow", json!({"link": links[0]["id"]}));
    assert_eq!(first["location"]["path"], file(&base, "d\u{1b}[2J/x.md"));
}

// In a job.

#[test]
fn the_job_walks_and_a_name_with_several_matches_is_followed_after_it() {
    let (_dir, base) = project(
        "job",
        &[("a/README.md", "a\n"), ("b/README.md", "b\n")],
        "See README.md and command-api.md.\n",
    );
    fs::create_dir_all(base.join("docs")).unwrap();
    fs::write(base.join("docs/command-api.md"), "# API\n").unwrap();
    let mut session = Session::new();
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    open_notes(&mut session, &base);
    let asked = call(&mut session, "doc.links", json!({}));
    assert_eq!(asked["complete"], false);
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    let done = call(&mut session, "doc.links", json!({}));
    assert_eq!(done["complete"], true);
    assert_eq!(targets(&done), ["README.md", "docs/command-api.md"]);
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["location"]["path"], "results:nav.follow:README.md");
    let listed = call(&mut session, "doc.links", json!({}));
    assert_eq!(listed["links"].as_array().unwrap().len(), 2);
}
