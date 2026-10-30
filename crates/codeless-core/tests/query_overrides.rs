//! Tags queries of the user's own (`<config>/queries/<language>/tags.scm`):
//! read only by a build with the `tree-sitter` feature, they replace the
//! bundled query of their language; reported when broken, shown by
//! `sym.rules` and renewed by `config.reload`.

mod sym_support;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use serde_json::json;

use sym_support::call;

/// Functions only, named: what the bundled query calls
/// `@definition.function`.
const FUNCTIONS: &str = "(function_item name: (identifier) @name) @definition.function\n";

/// A configuration directory of its own, removed when dropped.
struct Config {
    dir: PathBuf,
}

impl Config {
    fn new(name: &str) -> Config {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-queries-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Config {
            dir: fs::canonicalize(dir).unwrap(),
        }
    }

    /// Writes `queries/<directory>/tags.scm`.
    fn query(&self, directory: &str, text: &str) -> PathBuf {
        let dir = self.dir.join("queries").join(directory);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tags.scm");
        fs::write(&path, text).unwrap();
        path
    }

    fn session(&self) -> Session {
        let spec = ConfigSpec {
            file: Some(self.dir.join("config.toml")),
            ..ConfigSpec::default()
        };
        let mut session = Session::with_config(&[], load(spec));
        session.set_cache_dir(None);
        session
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(feature = "tree-sitter")]
fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[cfg(feature = "tree-sitter")]
/// `kind name` of each symbol `sym.outline` lists for `path`.
fn outline(session: &mut Session, path: &str) -> Vec<String> {
    let result = call(session, "sym.outline", json!({"path": path}));
    assert_eq!(result["complete"], true, "{result}");
    result["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            format!(
                "{} {}",
                s["kind"].as_str().unwrap(),
                s["name"].as_str().unwrap()
            )
        })
        .collect()
}

/// The problems of the start-up message and of `config.reload`, as
/// `file: message`.
fn problems(session: &mut Session) -> (Vec<String>, Vec<String>) {
    let startup = session
        .config_issues()
        .iter()
        .map(ToString::to_string)
        .collect();
    let failures = call(session, "config.reload", json!({}))["failures"].clone();
    let reloaded = failures
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            format!(
                "{}: {}",
                f["file"].as_str().unwrap(),
                f["message"].as_str().unwrap()
            )
        })
        .collect();
    (startup, reloaded)
}

#[cfg(not(feature = "tree-sitter"))]
mod without_the_feature {
    use super::*;

    #[test]
    fn the_queries_directory_is_not_read_and_nothing_is_reported() {
        let config = Config::new("default-build");
        config.query("rust", "(this does not compile");
        config.query("julia", FUNCTIONS);
        config.query("rs", FUNCTIONS);
        let mut session = config.session();
        assert_eq!(session.config_issues(), []);
        assert_eq!(problems(&mut session), (vec![], vec![]));
        let result = call(&mut session, "sym.rules", json!({"language": "rust"}));
        let fields: Vec<&String> = result.as_object().unwrap().keys().collect();
        assert_eq!(fields, ["language", "rules", "source"]);
    }
}

#[cfg(feature = "tree-sitter")]
mod with_the_feature {
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    use codeless_command::Event;
    use serde_json::Value;

    use super::*;

    const SYMBOLS: &str = "code/symbols.rs";

    fn upgrades(events: &Receiver<Event>) -> usize {
        events
            .try_iter()
            .filter(|e| e.name == "sym.upgraded")
            .count()
    }

    /// The highlighting jobs `job.list` has.
    fn highlighting(session: &mut Session) -> Vec<String> {
        call(session, "job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|j| j["command"] == "doc.highlight")
            .map(|j| j["job"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn a_query_of_functions_only_leaves_the_functions_and_no_struct() {
        let config = Config::new("functions");
        config.query("rust", FUNCTIONS);
        let own = outline(&mut config.session(), &fixture(SYMBOLS));
        assert!(!own.is_empty());
        assert!(own.iter().all(|s| s.starts_with("function ")), "{own:?}");
        assert!(own.contains(&"function norm".to_owned()), "{own:?}");

        let bundled = outline(&mut Config::new("bundled").session(), &fixture(SYMBOLS));
        assert!(bundled.contains(&"class Point".to_owned()), "{bundled:?}");
        assert!(bundled.len() > own.len());
    }

    #[test]
    fn a_query_that_does_not_compile_and_one_with_a_widget_are_reported_and_the_bundled_one_stays()
    {
        let config = Config::new("broken");
        let broken = config.query("rust", "(function_item @definition.function\n");
        let widget = config.query(
            "python",
            "(function_definition name: (identifier) @name) @definition.widget\n",
        );
        let mut session = config.session();
        let (startup, reloaded) = problems(&mut session);
        for (path, word) in [(&broken, "compile"), (&widget, "widget")] {
            let path = path.to_str().unwrap();
            for list in [&startup, &reloaded] {
                assert!(
                    list.iter().any(|p| p.starts_with(path) && p.contains(word)),
                    "{path} {word}: {list:?}"
                );
            }
        }
        let bundled = outline(&mut Config::new("bundled").session(), &fixture(SYMBOLS));
        assert_eq!(outline(&mut session, &fixture(SYMBOLS)), bundled);
        let python = outline(
            &mut Config::new("bundled-py").session(),
            &fixture("code/symbols.py"),
        );
        assert_eq!(outline(&mut session, &fixture("code/symbols.py")), python);
    }

    #[test]
    fn a_query_for_julia_and_one_at_rs_are_ignored_with_their_paths_and_change_nothing() {
        let config = Config::new("ignored");
        let julia = config.query("julia", FUNCTIONS);
        let rs = config.query("rs", FUNCTIONS);
        let mut session = config.session();
        let (startup, reloaded) = problems(&mut session);
        for (path, word) in [(&julia, "grammar"), (&rs, "unknown language")] {
            let path = path.to_str().unwrap();
            for list in [&startup, &reloaded] {
                assert!(
                    list.iter().any(|p| p.starts_with(path) && p.contains(word)),
                    "{path} {word}: {list:?}"
                );
            }
        }
        let bundled = outline(&mut Config::new("bundled").session(), &fixture(SYMBOLS));
        assert_eq!(outline(&mut session, &fixture(SYMBOLS)), bundled);
        let rules = call(&mut session, "sym.rules", json!({"language": "julia"}));
        assert!(rules.get("query").is_none(), "{rules}");
    }

    #[test]
    fn a_directory_without_a_tags_file_is_no_issue() {
        let config = Config::new("empty-directory");
        fs::create_dir_all(config.dir.join("queries/rust")).unwrap();
        fs::write(config.dir.join("queries/rust/highlights.scm"), "x").unwrap();
        assert_eq!(config.session().config_issues(), []);
    }

    #[test]
    fn sym_rules_gives_the_bundled_query_the_grammar_and_the_users_path_when_there_is_a_file() {
        let config = Config::new("rules-fields");
        let mut session = config.session();
        let result = call(&mut session, "sym.rules", json!({"language": "rust"}));
        assert_eq!(result["query_source"], "builtin");
        assert_eq!(result["grammar"], "tree-sitter-rust 0.24.2");
        assert!(
            result["query"]
                .as_str()
                .unwrap()
                .contains("@definition.function")
        );
        assert_eq!(
            result["source"], "builtin",
            "the rule file is another thing"
        );

        let path = config.query("rust", FUNCTIONS);
        call(&mut session, "config.reload", json!({}));
        let result = call(&mut session, "sym.rules", json!({"language": "rust"}));
        assert_eq!(result["query_source"], path.to_str().unwrap());
        assert_eq!(result["query"], FUNCTIONS);
        assert_eq!(result["grammar"], "tree-sitter-rust 0.24.2");

        let other = call(&mut session, "sym.rules", json!({"language": "python"}));
        assert_eq!(other["query_source"], "builtin");
        assert_eq!(other["grammar"], "tree-sitter-python 0.25.0");
    }

    #[test]
    fn sym_rules_for_julia_has_none_of_the_three_fields() {
        let config = Config::new("rules-julia");
        let result = call(
            &mut config.session(),
            "sym.rules",
            json!({"language": "julia"}),
        );
        for field in ["query", "query_source", "grammar"] {
            assert!(result.get(field).is_none(), "{field}: {result}");
        }
        assert_eq!(result["source"], "builtin");
    }

    #[test]
    fn a_query_may_use_definition_impl_for_the_label_of_a_block() {
        let config = Config::new("impl");
        config.query("rust", "(impl_item type: (_) @name) @definition.impl\n");
        let own = outline(&mut config.session(), &fixture("code/impls.rs"));
        assert!(own.contains(&"class impl Point".to_owned()), "{own:?}");
        assert!(own.iter().all(|s| s.starts_with("class impl")), "{own:?}");
    }

    #[test]
    fn after_the_query_is_written_and_config_reload_the_open_outline_follows_once_the_job_finishes()
    {
        let config = Config::new("reload");
        let mut session = config.session();
        let events: Receiver<Event> = session.registry().bus().subscribe("sym.upgraded");
        call(&mut session, "doc.open", json!({"path": fixture(SYMBOLS)}));
        call(&mut session, "sym.outline", json!({}));
        let first = highlighting(&mut session);
        assert_eq!(first.len(), 1);
        session
            .wait_job(&first[0], Some(Duration::from_secs(30)))
            .unwrap();
        assert_eq!(upgrades(&events), 1);
        let before = call(&mut session, "sym.outline", json!({}))["symbols"].clone();
        assert!(
            before
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["kind"] == "class")
        );

        // Unchanged: no job.
        call(&mut session, "config.reload", json!({}));
        assert_eq!(highlighting(&mut session), first);
        assert_eq!(upgrades(&events), 0);

        config.query("rust", FUNCTIONS);
        call(&mut session, "config.reload", json!({}));
        let all = highlighting(&mut session);
        assert_eq!(all.len(), 2, "{all:?}");
        let second = all.iter().find(|j| !first.contains(j)).unwrap();
        session
            .wait_job(second, Some(Duration::from_secs(30)))
            .unwrap();
        assert_eq!(upgrades(&events), 1);
        let after = call(&mut session, "sym.outline", json!({}));
        assert_eq!(after["complete"], true);
        let kinds: Vec<&Value> = after["symbols"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| &s["kind"])
            .collect();
        assert!(
            !kinds.is_empty() && kinds.iter().all(|k| *k == "function"),
            "{kinds:?}"
        );

        // Unchanged again: no job.
        call(&mut session, "config.reload", json!({}));
        assert_eq!(highlighting(&mut session).len(), 2);
        assert_eq!(upgrades(&events), 0);

        // Removed: the bundled query is back.
        fs::remove_dir_all(config.dir.join("queries")).unwrap();
        call(&mut session, "config.reload", json!({}));
        let third = highlighting(&mut session);
        assert_eq!(third.len(), 3, "{third:?}");
    }
}
