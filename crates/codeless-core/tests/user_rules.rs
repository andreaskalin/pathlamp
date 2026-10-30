//! Rule files of the user's own (`<config>/rules/<language>.toml`): the
//! rules in effect for the outline of open documents and of other
//! files, for `sym.rules`, and for the index; reported when broken; and
//! renewed by `config.reload`.

mod sym_support;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codeless_command::Event;
use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use codeless_highlight::shipped_rule_files;
use serde_json::json;
use std::sync::mpsc::Receiver;

use sym_support::{Scratch, call, found, index_root, project};

/// Functions only.
const FUNCTIONS_ONLY: &str =
    "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n";

/// A configuration directory of its own, removed when dropped.
struct Config {
    dir: PathBuf,
}

impl Config {
    fn new(name: &str) -> Config {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-rules-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("rules")).unwrap();
        Config {
            dir: fs::canonicalize(dir).unwrap(),
        }
    }

    fn rules_file(&self, name: &str) -> PathBuf {
        self.dir.join("rules").join(name)
    }

    fn rules(&self, language: &str, text: &str) -> PathBuf {
        let path = self.rules_file(&format!("{language}.toml"));
        fs::write(&path, text).unwrap();
        path
    }

    fn spec(&self) -> ConfigSpec {
        ConfigSpec {
            file: Some(self.dir.join("config.toml")),
            ..ConfigSpec::default()
        }
    }

    fn session(&self) -> Session {
        let mut session = Session::with_config(&[], load(self.spec()));
        session.set_cache_dir(None);
        session
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// A `sym.rules` result without the fields of the query in effect,
/// which a build with the `tree-sitter` feature adds (query-overrides).
fn rule_file_only(mut result: serde_json::Value) -> serde_json::Value {
    for field in ["query", "query_source", "grammar"] {
        result.as_object_mut().unwrap().remove(field);
    }
    result
}

/// The names `sym.outline` of `path` lists.
fn outline(session: &mut Session, path: &str) -> Vec<(String, String)> {
    let result = call(session, "sym.outline", json!({"path": path}));
    assert_eq!(result["complete"], true, "{result}");
    result["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["kind"].as_str().unwrap().to_owned(),
                s["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn names(listed: &[(String, String)]) -> Vec<&str> {
    listed.iter().map(|(_, name)| name.as_str()).collect()
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn with_a_user_file_of_functions_only_the_outline_of_rust_lists_the_functions() {
    let config = Config::new("rust-functions");
    config.rules("rust", FUNCTIONS_ONLY);
    let listed = outline(&mut config.session(), &fixture("code/symbols.rs"));
    assert!(
        listed.iter().all(|(kind, _)| kind == "function"),
        "{listed:?}"
    );
    assert_eq!(
        names(&listed),
        ["area", "new", "norm", "scaled", "total", "main"]
    );
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn without_the_file_the_outline_of_rust_lists_the_structs_enums_and_traits_too() {
    let config = Config::new("rust-shipped");
    let listed = outline(&mut config.session(), &fixture("code/symbols.rs"));
    assert_eq!(listed.len(), 12);
    for kind in ["class", "interface", "module", "constant", "macro"] {
        assert!(listed.iter().any(|(k, _)| k == kind), "{kind}: {listed:?}");
    }
}

#[test]
fn a_user_file_for_awk_gives_an_outline_of_the_three_functions() {
    let config = Config::new("awk");
    config.rules(
        "awk",
        "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\nafter = [\"function\"]\n\n[ignore]\nnames = [\"if\", \"for\"]\n",
    );
    let listed = outline(&mut config.session(), &fixture("code/functions.awk"));
    assert_eq!(names(&listed), ["square", "total", "describe"]);
    assert!(listed.iter().all(|(kind, _)| kind == "function"));
}

#[test]
fn without_a_user_file_the_shipped_awk_rules_give_the_same_outline() {
    let config = Config::new("awk-shipped");
    let listed = outline(&mut config.session(), &fixture("code/functions.awk"));
    assert_eq!(names(&listed), ["square", "total", "describe"]);
}

#[test]
fn sym_rules_gives_the_shipped_file_as_builtin() {
    let config = Config::new("rules-builtin");
    let mut session = config.session();
    let result = call(&mut session, "sym.rules", json!({"language": "rust"}));
    let shipped = shipped_rule_files()
        .iter()
        .find(|(id, _)| *id == "rust")
        .unwrap()
        .1;
    assert_eq!(
        rule_file_only(result),
        json!({"language": "rust", "source": "builtin", "rules": shipped})
    );
}

#[test]
fn sym_rules_gives_the_users_file_with_its_path() {
    let config = Config::new("rules-user");
    let path = config.rules("rust", FUNCTIONS_ONLY);
    let mut session = config.session();
    let result = call(&mut session, "sym.rules", json!({"language": "rust"}));
    assert_eq!(
        rule_file_only(result),
        json!({"language": "rust", "source": path.to_str().unwrap(), "rules": FUNCTIONS_ONLY})
    );
}

#[test]
fn sym_rules_for_a_language_without_a_file_is_error_1001_no_rules() {
    let config = Config::new("rules-none");
    let mut session = config.session();
    for language in ["zzz", "kotlin"] {
        let error = session
            .dispatch("sym.rules", json!({"language": language}))
            .unwrap_err();
        assert_eq!(
            (error.code(), error.kind()),
            (1001, "sym.no_rules"),
            "{language}"
        );
    }
}

#[test]
fn sym_rules_without_a_language_uses_that_of_the_current_document() {
    let config = Config::new("rules-current");
    let mut session = config.session();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture("code/symbols.py")}),
    );
    let result = call(&mut session, "sym.rules", json!({}));
    assert_eq!(result["language"], "python");
    assert_eq!(result["source"], "builtin");
}

#[test]
fn sym_rules_without_a_language_and_a_document_is_error_1001_no_rules() {
    let config = Config::new("rules-nothing");
    let error = config
        .session()
        .dispatch("sym.rules", json!({}))
        .unwrap_err();
    assert_eq!((error.code(), error.kind()), (1001, "sym.no_rules"));
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn a_user_file_with_an_unknown_kind_is_reported_with_its_path_and_line_and_the_shipped_rules_stay()
{
    let config = Config::new("broken");
    let path = config.rules(
        "rust",
        "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n\n[[definition]]\nscope = \"entity.name.struct\"\nkind = \"widget\"\n",
    );
    let mut session = config.session();
    let issue = session
        .config_issues()
        .iter()
        .find(|i| i.file == path)
        .unwrap_or_else(|| panic!("{:?}", session.config_issues()));
    assert_eq!(issue.line, Some(7));
    assert!(
        issue.message.contains("unknown kind `widget`"),
        "{}",
        issue.message
    );

    assert_eq!(outline(&mut session, &fixture("code/symbols.rs")).len(), 12);
    let result = call(&mut session, "sym.rules", json!({"language": "rust"}));
    assert_eq!(result["source"], "builtin");

    let failures = call(&mut session, "config.reload", json!({}))["failures"].clone();
    let failure = failures
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["file"] == path.to_str().unwrap())
        .unwrap_or_else(|| panic!("{failures}"));
    assert_eq!(failure["line"], 7);
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn a_file_for_no_detected_language_is_reported_as_an_unknown_language_and_the_session_starts() {
    let config = Config::new("unknown-language");
    let path = config.rules("zzz", FUNCTIONS_ONLY);
    let mut session = config.session();
    let issue = session
        .config_issues()
        .iter()
        .find(|i| i.file == path)
        .unwrap_or_else(|| panic!("{:?}", session.config_issues()));
    assert_eq!(issue.line, None);
    assert!(
        issue.message.contains("unknown language"),
        "{}",
        issue.message
    );
    let failures = call(&mut session, "config.reload", json!({}))["failures"].clone();
    assert!(
        failures
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["file"] == path.to_str().unwrap()
                && f["message"].as_str().unwrap().contains("unknown language")),
        "{failures}"
    );
    error_free_outline(&mut session);
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn a_rules_directory_that_cannot_be_read_is_reported_and_the_session_starts() {
    let config = Config::new("rules-not-a-directory");
    let rules = config.dir.join("rules");
    fs::remove_dir(&rules).unwrap();
    fs::write(&rules, "not a directory").unwrap();
    let mut session = config.session();
    let issues = session.config_issues();
    assert!(issues.iter().any(|i| i.file == rules), "{issues:?}");
    error_free_outline(&mut session);
}

#[test]
fn a_configuration_directory_without_rules_is_no_issue() {
    let config = Config::new("no-rules-directory");
    fs::remove_dir(config.dir.join("rules")).unwrap();
    let session = config.session();
    assert_eq!(session.config_issues(), []);
}

fn error_free_outline(session: &mut Session) {
    assert_eq!(outline(session, &fixture("code/symbols.rs")).len(), 12);
}

/// A session over the project of `scratch` with the configuration
/// `config`, caching in the scratch's cache directory.
fn project_session(scratch: &Scratch, config: &Config) -> Session {
    let mut session = Session::with_config(&[], load(config.spec()));
    session.set_cache_dir(Some(scratch.cache()));
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.root().to_str().unwrap()}),
    );
    session
}

fn ignoring(name: &str) -> String {
    format!("{FUNCTIONS_ONLY}\n[ignore]\nnames = [\"{name}\"]\n")
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn the_index_holds_the_symbols_the_users_file_gives() {
    let scratch = Scratch::new("user-index");
    let root = project(&scratch);
    let config = Config::new("user-index");
    config.rules("rust", &ignoring("display"));
    let mut session = project_session(&scratch, &config);
    index_root(&mut session, &root);
    let search = |session: &mut Session, name: &str| {
        let result = call(session, "sym.search", json!({"name": name}));
        (found(&root, &result), result["complete"].clone())
    };
    assert_eq!(
        search(&mut session, "display"),
        (Vec::<String>::new(), json!(true))
    );
    assert_eq!(
        search(&mut session, "dispatch").0,
        [
            "src/main.rs:1 function dispatch",
            "tools/run.py:1 function dispatch"
        ]
    );
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn after_the_file_changes_and_config_reload_the_index_is_not_complete_until_indexed_again() {
    let scratch = Scratch::new("reload-index");
    let root = project(&scratch);
    let config = Config::new("reload-index");
    config.rules("rust", &ignoring("display"));
    let mut session = project_session(&scratch, &config);
    index_root(&mut session, &root);

    config.rules("rust", &ignoring("dispatch"));
    call(&mut session, "config.reload", json!({}));
    let result = call(&mut session, "sym.search", json!({"name": "display"}));
    assert_eq!(result["complete"], false, "{result}");

    let indexed = index_root(&mut session, &root);
    assert_eq!(indexed["cached"], 0, "{indexed}");
    let result = call(&mut session, "sym.search", json!({"name": "display"}));
    assert_eq!(found(&root, &result), ["src/main.rs:5 function display"]);
    assert_eq!(result["complete"], true);
    let result = call(&mut session, "sym.search", json!({"name": "dispatch"}));
    assert_eq!(found(&root, &result), ["tools/run.py:1 function dispatch"]);
}

fn upgrades(events: &Receiver<Event>) -> usize {
    events
        .try_iter()
        .filter(|e| e.name == "sym.upgraded")
        .count()
}

/// The highlighting job that is not `old`.
fn newest_job(session: &mut Session, old: &[String]) -> String {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == "doc.highlight")
        .map(|j| j["job"].as_str().unwrap().to_owned())
        .find(|job| !old.contains(job))
        .expect("a new highlighting job")
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn an_open_documents_outline_reflects_a_changed_file_after_config_reload_and_its_new_job() {
    let config = Config::new("reload-outline");
    let mut session = config.session();
    let events = session.registry().bus().subscribe("sym.upgraded");
    let path = fixture("code/symbols.rs");
    call(&mut session, "doc.open", json!({"path": path}));
    call(&mut session, "sym.outline", json!({}));
    let first = newest_job(&mut session, &[]);
    session
        .wait_job(&first, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(upgrades(&events), 1);
    assert_eq!(
        call(&mut session, "sym.outline", json!({}))["symbols"]
            .as_array()
            .unwrap()
            .len(),
        12
    );

    config.rules("rust", FUNCTIONS_ONLY);
    call(&mut session, "config.reload", json!({}));
    let asked = call(&mut session, "sym.outline", json!({}));
    assert_eq!(
        (asked["complete"].clone(), asked["symbols"].clone()),
        (json!(false), json!([]))
    );
    let second = newest_job(&mut session, &[first]);
    session
        .wait_job(&second, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(upgrades(&events), 1, "sym.upgraded came once more");

    let after = call(&mut session, "sym.outline", json!({}));
    assert_eq!(after["complete"], true);
    let kinds: Vec<&str> = after["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["function"; 6]);
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn removing_the_users_file_and_reloading_brings_the_shipped_rules_back() {
    let config = Config::new("reload-removed");
    let path = config.rules("rust", FUNCTIONS_ONLY);
    let mut session = config.session();
    assert_eq!(outline(&mut session, &fixture("code/symbols.rs")).len(), 6);
    fs::remove_file(path).unwrap();
    call(&mut session, "config.reload", json!({}));
    assert_eq!(outline(&mut session, &fixture("code/symbols.rs")).len(), 12);
}

/// The highlighting jobs `job.list` has, as `(job, state)`.
fn highlighting(session: &mut Session) -> Vec<(String, String)> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == "doc.highlight")
        .map(|j| {
            (
                j["job"].as_str().unwrap().to_owned(),
                j["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// A session with the Rust fixture open and its outline made once.
fn outlined(config: &Config) -> (Session, Receiver<Event>, String) {
    let mut session = config.session();
    let events = session.registry().bus().subscribe("sym.upgraded");
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture("code/symbols.rs")}),
    );
    call(&mut session, "sym.outline", json!({}));
    let first = newest_job(&mut session, &[]);
    session
        .wait_job(&first, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(upgrades(&events), 1);
    (session, events, first)
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn config_reload_with_a_changed_file_starts_the_highlighting_job_of_the_open_document_unasked() {
    let config = Config::new("reload-unasked");
    let (mut session, events, first) = outlined(&config);

    config.rules("rust", FUNCTIONS_ONLY);
    call(&mut session, "config.reload", json!({}));
    let second = newest_job(&mut session, &[first]);
    session
        .wait_job(&second, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(
        upgrades(&events),
        1,
        "sym.upgraded came once, with no outline asked for"
    );

    let outline = call(&mut session, "doc.outline", json!({}));
    assert_eq!(outline["complete"], true);
    let names: Vec<&str> = outline["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["area", "new", "norm", "scaled", "total", "main"]);
    assert_eq!(
        highlighting(&mut session).len(),
        2,
        "no job but the reload's"
    );
}

#[test]
fn config_reload_starts_the_job_of_every_open_source_document_with_rules() {
    let config = Config::new("reload-all");
    let (mut session, events, first) = outlined(&config);
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture("code/symbols.py")}),
    );
    call(&mut session, "sym.outline", json!({}));
    let python = newest_job(&mut session, std::slice::from_ref(&first));
    session
        .wait_job(&python, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(upgrades(&events), 1);

    config.rules("rust", FUNCTIONS_ONLY);
    call(&mut session, "config.reload", json!({}));
    let started: Vec<String> = highlighting(&mut session)
        .into_iter()
        .map(|(job, _)| job)
        .filter(|job| *job != first && *job != python)
        .collect();
    assert_eq!(
        started.len(),
        2,
        "one job per open source document: {started:?}"
    );
    for job in &started {
        session
            .wait_job(job, Some(Duration::from_secs(30)))
            .unwrap();
    }
    assert_eq!(upgrades(&events), 2);
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn config_reload_with_unchanged_files_starts_no_job_and_keeps_the_outline() {
    let config = Config::new("reload-same");
    config.rules("rust", FUNCTIONS_ONLY);
    let (mut session, events, first) = outlined(&config);

    call(&mut session, "config.reload", json!({}));
    assert_eq!(highlighting(&mut session), [(first, "done".to_owned())]);
    let outline = call(&mut session, "doc.outline", json!({}));
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"].as_array().unwrap().len(), 6);
    assert_eq!(upgrades(&events), 0);
}
