//! The scopes of `search.tree` through the dispatcher: a throwaway
//! project with a `.git` (holding a match), a `.gitignore`, a dotfile,
//! a binary file by content and one by extension, and `.rs`, `.md` and
//! `.txt` files, all but the binary ones holding `needle`. No test
//! sleeps.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codeless_command::code;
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
            "cl-search-scopes-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project(fs::canonicalize(dir).unwrap());
        project.write(".git/config", "needle\n");
        project.write(".gitignore", "ignored.rs\n");
        project.write("ignored.rs", "needle\n");
        project.write(".dot.txt", "needle\n");
        project.write("top.rs", "needle\n");
        project.write("notes.txt", "needle\n");
        project.write("readme.md", "needle\n");
        project.write("crates/a.rs", "needle\n");
        project.write("crates/b.md", "needle\n");
        project.write("crates/c.txt", "needle\n");
        project.write("blob", "needle\0needle\n");
        project.write("logo.png", "needle\n");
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

/// The paths of the files `search.tree` finds with `params` (and the
/// pattern `needle`), in the order it reports them.
fn found(session: &mut Session, mut params: Value) -> Vec<String> {
    params["pattern"] = json!("needle");
    let handle = call(session, "search.tree", params);
    let job = handle_job(&handle).unwrap().to_owned();
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    result["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap().to_owned())
        .collect()
}

fn sorted(mut paths: Vec<String>) -> Vec<String> {
    paths.sort();
    paths
}

fn jobs_listed(session: &mut Session) -> usize {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn scope_subtree_with_a_path_searches_the_files_under_it() {
    let project = Project::new();
    let mut session = Session::new();
    let paths = found(
        &mut session,
        json!({"scope": "subtree", "path": project.path("crates")}),
    );
    assert_eq!(
        sorted(paths),
        ["crates/a.rs", "crates/b.md", "crates/c.txt"]
    );
}

#[test]
fn scope_types_with_a_path_searches_the_files_of_the_types_under_it() {
    let project = Project::new();
    let mut session = Session::new();
    let paths = found(
        &mut session,
        json!({"scope": "types", "types": ["rust"], "path": project.path("crates")}),
    );
    assert_eq!(paths, ["crates/a.rs"]);
}

#[test]
fn scope_types_searches_only_the_files_of_the_named_types() {
    let project = Project::new();
    let mut session = Session::new();
    let paths = found(
        &mut session,
        json!({"scope": "types", "types": ["rust", "markdown"], "path": project.path("")}),
    );
    assert_eq!(
        sorted(paths),
        ["crates/a.rs", "crates/b.md", "readme.md", "top.rs"]
    );
}

#[test]
fn scope_text_searches_every_non_binary_file_and_skips_the_binary_ones() {
    let project = Project::new();
    let mut session = Session::new();
    let paths = found(
        &mut session,
        json!({"scope": "text", "path": project.path("")}),
    );
    assert_eq!(
        sorted(paths),
        [
            "crates/a.rs",
            "crates/b.md",
            "crates/c.txt",
            "notes.txt",
            "readme.md",
            "top.rs"
        ]
    );
    for binary in ["blob", "logo.png"] {
        let class = call(
            &mut session,
            "fs.classify",
            json!({"path": project.path(binary)}),
        );
        assert_eq!(class["text"], false, "{binary}");
    }
}

#[test]
fn scope_visited_searches_only_the_files_opened_in_the_session() {
    let project = Project::new();
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("top.rs")}),
    );
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("crates/b.md")}),
    );
    let paths = found(&mut session, json!({"scope": "visited"}));
    assert_eq!(sorted(paths), ["crates/b.md", "top.rs"]);
}

#[test]
fn scope_visited_leaves_out_results_and_directories_and_files_that_are_gone() {
    let project = Project::new();
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("top.rs")}),
    );
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("crates")}),
    );
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("notes.txt")}),
    );
    fs::remove_file(project.path("notes.txt")).unwrap();
    found(
        &mut session,
        json!({"scope": "text", "path": project.path("crates")}),
    );
    let paths = found(&mut session, json!({"scope": "visited"}));
    assert_eq!(paths, ["top.rs"]);
}

#[test]
fn scope_visited_takes_neither_a_path_nor_ignore() {
    let project = Project::new();
    let mut session = Session::new();
    for extra in [json!({"path": project.path("")}), json!({"ignore": false})] {
        let mut params = json!({"pattern": "needle", "scope": "visited"});
        params
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let error = session.dispatch("search.tree", params).unwrap_err();
        assert_eq!(error.code(), code::INVALID_PARAMS);
        assert_eq!(error.kind(), "rpc.invalid_params");
    }
    assert_eq!(jobs_listed(&mut session), 0);
}

#[test]
fn ignore_false_includes_ignored_files_and_dotfiles_but_never_the_git_directory() {
    let project = Project::new();
    let mut session = Session::new();
    let paths = found(
        &mut session,
        json!({"scope": "text", "ignore": false, "path": project.path("")}),
    );
    assert_eq!(
        sorted(paths),
        [
            ".dot.txt",
            "crates/a.rs",
            "crates/b.md",
            "crates/c.txt",
            "ignored.rs",
            "notes.txt",
            "readme.md",
            "top.rs"
        ]
    );
}

#[test]
fn ignore_rules_are_on_by_default_for_every_scope() {
    let project = Project::new();
    let mut session = Session::new();
    for scope in [json!({"scope": "text"}), json!({"scope": "subtree"})] {
        let mut params = scope;
        params["path"] = json!(project.path(""));
        let paths = found(&mut session, params);
        assert!(!paths.contains(&"ignored.rs".to_owned()), "{paths:?}");
        assert!(!paths.contains(&".dot.txt".to_owned()), "{paths:?}");
    }
}

#[test]
fn an_unknown_type_is_invalid_params_naming_it_and_starts_no_job() {
    let project = Project::new();
    let mut session = Session::new();
    let error = session
        .dispatch(
            "search.tree",
            json!({"pattern": "needle", "scope": "types", "types": ["rust", "nosuch", "alsonot"],
                   "path": project.path("")}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "search.unknown_type");
    assert_eq!(error.data("types"), Some(&json!(["nosuch", "alsonot"])));
    assert_eq!(jobs_listed(&mut session), 0);
}

#[test]
fn types_go_with_scope_types_and_only_with_it() {
    let project = Project::new();
    let mut session = Session::new();
    for params in [
        json!({"pattern": "needle", "scope": "types"}),
        json!({"pattern": "needle", "scope": "types", "types": []}),
        json!({"pattern": "needle", "types": ["rust"]}),
        json!({"pattern": "needle", "scope": "text", "types": ["rust"]}),
    ] {
        let mut params = params;
        params["path"] = json!(project.path(""));
        let error = session.dispatch("search.tree", params.clone()).unwrap_err();
        assert_eq!(error.code(), code::INVALID_PARAMS, "{params}");
        assert_eq!(error.kind(), "rpc.invalid_params", "{params}");
    }
    assert_eq!(jobs_listed(&mut session), 0);
}

#[test]
fn a_second_search_from_the_results_document_without_a_path_searches_the_same_project() {
    let project = Project::new();
    let mut session = Session::new();
    let first = found(&mut session, json!({"path": project.path("crates")}));
    assert_eq!(
        call(&mut session, "doc.info", json!({}))["path"],
        "results:search.tree"
    );
    let second = found(&mut session, json!({"scope": "text"}));
    assert_eq!(first, ["crates/a.rs", "crates/b.md", "crates/c.txt"]);
    assert_eq!(
        sorted(second),
        [
            "crates/a.rs",
            "crates/b.md",
            "crates/c.txt",
            "notes.txt",
            "readme.md",
            "top.rs"
        ]
    );
}
