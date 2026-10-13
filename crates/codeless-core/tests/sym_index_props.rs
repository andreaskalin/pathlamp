//! `sym.index` after any edits of a tree gives the index a rebuild of
//! the same tree gives, whether the files not changed come from the
//! session's own index or from the cache on disk.

mod sym_support;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use codeless_core::Session;
use codeless_index::{ScopeSource, SymbolSource};
use proptest::prelude::*;
use serde_json::{Value, json};

use sym_support::{Scratch, WRITTEN, call, index, write_at};

const FILES: [&str; 6] = [
    "a.rs",
    "b.py",
    "sub/c.rs",
    "sub/d.go",
    "notes.txt",
    "e.toml",
];
const NAMES: [&str; 4] = ["run", "runner", "stop", "dispatch"];

#[derive(Debug, Clone)]
enum Edit {
    /// Adds the file, or modifies it: it defines the names, in order.
    Write(usize, Vec<usize>),
    Remove(usize),
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        3 => (0..FILES.len(), prop::collection::vec(0..NAMES.len(), 0..4))
            .prop_map(|(file, names)| Edit::Write(file, names)),
        1 => (0..FILES.len()).prop_map(Edit::Remove),
    ]
}

/// A file of `file`'s language that defines `names`, each calling the
/// one before it where the language has calls.
fn content(file: &str, names: &[usize]) -> String {
    let names: Vec<&str> = names.iter().map(|name| NAMES[*name]).collect();
    let mut text = String::new();
    match Path::new(file).extension().and_then(|e| e.to_str()) {
        Some("rs") => {
            for (i, name) in names.iter().enumerate() {
                let body = if i > 0 {
                    format!("{}();", names[i - 1])
                } else {
                    String::new()
                };
                text.push_str(&format!("fn {name}() {{ {body} }}\n"));
            }
        }
        Some("py") => {
            for (i, name) in names.iter().enumerate() {
                let body = if i > 0 {
                    format!("{}()", names[i - 1])
                } else {
                    "pass".to_owned()
                };
                text.push_str(&format!("def {name}():\n    {body}\n\n"));
            }
        }
        Some("go") => {
            text.push_str("package p\n");
            for name in &names {
                text.push_str(&format!("func {name}() {{\n}}\n"));
            }
        }
        Some("toml") => {
            for name in &names {
                text.push_str(&format!("[{name}]\nkey = 1\n"));
            }
        }
        _ => text.push_str(&names.join(" ")),
    }
    text
}

/// A session caching under `cache`. Every session of the test reads
/// with the one scope source: loading it per session is most of the
/// time a case would take.
fn session(scratch: &Scratch, cache: &Path) -> Session {
    static SOURCE: OnceLock<Arc<ScopeSource>> = OnceLock::new();
    let source = SOURCE.get_or_init(|| Arc::new(ScopeSource::shipped()));
    let mut session = scratch.session_caching(Some(cache.to_owned()));
    session.set_symbol_source(Arc::clone(source) as Arc<dyn SymbolSource>);
    session
}

/// Every definition the session's index has, by name.
fn everything(session: &mut Session) -> Value {
    call(
        session,
        "sym.search",
        json!({"name": "", "match": "prefix", "limit": 10_000}),
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn the_index_after_any_edits_is_the_index_a_rebuild_gives(
        rounds in prop::collection::vec(prop::collection::vec(edit(), 1..5), 1..4),
    ) {
        let scratch = Scratch::new("props");
        let root = scratch.root();
        let path = json!({"path": root.to_str().unwrap()});
        let rebuild = json!({"path": root.to_str().unwrap(), "rebuild": true});
        let (kept, reopened, fresh): (PathBuf, PathBuf, PathBuf) = (
            scratch.cache_named("kept"),
            scratch.cache_named("reopened"),
            scratch.cache_named("fresh"),
        );
        // One session lives through every round: it has its own index
        // to start from.
        let mut kept_session = session(&scratch, &kept);
        // Every version of a file has a modification time of its own.
        let mut clock = WRITTEN;
        for edits in &rounds {
            for edit in edits {
                match edit {
                    Edit::Write(file, names) => {
                        clock += 1;
                        write_at(&root, FILES[*file], &content(FILES[*file], names), clock);
                    }
                    Edit::Remove(file) => {
                        let _ = fs::remove_file(root.join(FILES[*file]));
                    }
                }
            }
            let incremental = index(&mut kept_session, path.clone());

            // A session that starts from the cache on disk.
            let mut from_disk = session(&scratch, &reopened);
            let from_cache = index(&mut from_disk, path.clone());

            let mut rebuilt_session = session(&scratch, &fresh);
            let rebuilt = index(&mut rebuilt_session, rebuild.clone());

            prop_assert_eq!(rebuilt["cached"].as_u64(), Some(0));
            for (result, cache, found) in [
                (&incremental, &kept, everything(&mut kept_session)),
                (&from_cache, &reopened, everything(&mut from_disk)),
            ] {
                prop_assert_eq!(&result["files"], &rebuilt["files"]);
                prop_assert_eq!(&result["symbols"], &rebuilt["symbols"]);
                prop_assert_eq!(scratch.cached_in(cache), scratch.cached_in(&fresh));
                prop_assert_eq!(found, everything(&mut rebuilt_session));
            }
        }
    }
}
