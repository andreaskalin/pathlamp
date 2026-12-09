//! A candidate of an external index says whether its file changed
//! after the index recorded it: `stale` on the `Symbol`, ` (stale)` at
//! the end of its results line. The `tags` file's own modification
//! time is the time of its entries; `codegraph`'s is each node's
//! `updatedAt`, and for callers and callees, which have none, the
//! `lastIndexed` of its `status --json`. The program is a stub of this
//! test, never the real one.

#![cfg(unix)]

mod sym_support;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use codeless_core::Session;
use serde_json::{Value, json};

use sym_support::{Scratch, call, index_root, project, write_at};

/// The time of the `tags` file in the fixtures, in seconds.
const INDEXED: u64 = 1_000;
/// A file older than the `tags` file, and one newer.
const BEFORE: u64 = 500;
const AFTER: u64 = 2_000;

/// The stub `codegraph`: it records its arguments in `calls.log` beside
/// the project, then runs `body.sh`. A `status` call has the project
/// last, the others have `--path`.
const STUB: &str = r#"#!/bin/sh
root=
prev=
for arg in "$@"; do
    if [ "$prev" = --path ]; then root=$arg; fi
    prev=$arg
done
if [ "$1" = status ]; then root=$prev; fi
dir=$(dirname "$root")/stub
{
    printf 'ARGS'
    for arg in "$@"; do printf '\t%s' "$arg"; done
    printf '\n'
} >> "$dir/calls.log"
exec /bin/sh "$dir/body.sh" "$@"
"#;

fn stub_on_path() {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        // A static is never dropped, so no `TempDir`: a fixed directory
        // of this binary under the target directory, which `cargo clean`
        // removes. The program is renamed into place, so two runs at
        // once are safe.
        let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("codeless-cgstale-stub");
        fs::create_dir_all(&bin).unwrap();
        let program = tempfile::NamedTempFile::new_in(&bin).unwrap();
        fs::write(program.path(), STUB).unwrap();
        fs::set_permissions(program.path(), fs::Permissions::from_mode(0o755)).unwrap();
        program.persist(bin.join("codegraph")).unwrap();
        let path = format!("{}:/usr/bin:/bin", bin.display());
        // SAFETY: every test of this binary calls this first, through
        // `Fixture::new`, and the once-cell lets one of them set the
        // variable before any of them starts a session.
        unsafe { std::env::set_var("PATH", path) };
        bin
    });
}

const DUP: &str = "fn dup() {}\n";

/// The lines of the current document, the results.
fn lines(session: &mut Session) -> Vec<String> {
    let text = call(session, "doc.text", json!({}));
    text["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// The `stale` of each candidate, by its file's name under `lib/`:
/// `None` when it has no such field.
fn stale_by_file(symbols: &Value) -> BTreeMap<String, Option<bool>> {
    symbols
        .as_array()
        .unwrap_or_else(|| panic!("{symbols}"))
        .iter()
        .map(|symbol| {
            let path = symbol["location"]["path"].as_str().unwrap();
            let file = path.rsplit('/').next().unwrap().to_owned();
            let stale = symbol.get("stale").map(|stale| stale.as_bool().unwrap());
            (file, stale)
        })
        .collect()
}

mod from_tags {
    use super::*;

    /// A project whose `lib/a.txt` and `lib/b.txt` hold `dup`, modified
    /// at `a` and `b`, with a `tags` file modified at [`INDEXED`] that
    /// has `dup` in both and `dupe` in the second; indexed.
    fn session(scratch: &Scratch, a: u64, b: u64) -> (PathBuf, Session) {
        let root = project(scratch);
        write_at(&root, "lib/a.txt", DUP, a);
        write_at(&root, "lib/b.txt", &format!("{DUP}fn dupe() {{}}\n"), b);
        let tags = "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n\
            dup\tlib/a.txt\t1;\"\tf\n\
            dup\tlib/b.txt\t1;\"\tf\n\
            dupe\tlib/b.txt\t2;\"\tf\n";
        write_at(&root, "tags", tags, INDEXED);
        let mut session = scratch.session();
        index_root(&mut session, &root);
        (root, session)
    }

    #[test]
    fn a_tags_file_older_than_its_files_marks_each_candidate_stale_and_its_line() {
        let scratch = Scratch::new("stale-tags-old");
        let (_, mut session) = session(&scratch, AFTER, AFTER);
        let result = call(&mut session, "sym.definition", json!({"name": "dup"}));
        assert_eq!(result["source"], "tags", "{result}");
        assert_eq!(
            stale_by_file(&result["candidates"]),
            BTreeMap::from([
                ("a.txt".to_owned(), Some(true)),
                ("b.txt".to_owned(), Some(true))
            ])
        );
        assert_eq!(
            lines(&mut session),
            [
                "lib/a.txt:1: fn dup() {} (stale)",
                "lib/b.txt:1: fn dup() {} (stale)"
            ]
        );
    }

    #[test]
    fn files_older_than_the_tags_file_are_not_stale_and_have_no_suffix() {
        let scratch = Scratch::new("stale-tags-fresh");
        let (_, mut session) = session(&scratch, BEFORE, BEFORE);
        let result = call(&mut session, "sym.definition", json!({"name": "dup"}));
        assert_eq!(
            stale_by_file(&result["candidates"]),
            BTreeMap::from([
                ("a.txt".to_owned(), Some(false)),
                ("b.txt".to_owned(), Some(false))
            ])
        );
        assert_eq!(
            lines(&mut session),
            ["lib/a.txt:1: fn dup() {}", "lib/b.txt:1: fn dup() {}"]
        );
    }

    #[test]
    fn a_file_changed_at_the_very_time_of_the_tags_file_is_not_stale() {
        let scratch = Scratch::new("stale-tags-equal");
        let (_, mut session) = session(&scratch, INDEXED, INDEXED);
        let result = call(&mut session, "sym.definition", json!({"name": "dup"}));
        assert_eq!(
            stale_by_file(&result["candidates"]),
            BTreeMap::from([
                ("a.txt".to_owned(), Some(false)),
                ("b.txt".to_owned(), Some(false))
            ])
        );
        assert_eq!(
            lines(&mut session),
            ["lib/a.txt:1: fn dup() {}", "lib/b.txt:1: fn dup() {}"]
        );
    }

    #[test]
    fn a_tier_one_candidate_has_no_stale_field_at_all() {
        let scratch = Scratch::new("stale-tier-one");
        let (_, mut session) = session(&scratch, AFTER, AFTER);
        let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        assert_ne!(result["source"], "tags", "{result}");
        let candidates = result["candidates"].as_array().unwrap();
        assert!(!candidates.is_empty(), "{result}");
        for candidate in candidates {
            assert!(candidate.get("stale").is_none(), "{candidate}");
        }
    }

    #[test]
    fn staleness_is_per_candidate_not_one_flag_for_the_result() {
        let scratch = Scratch::new("stale-tags-each");
        let (_, mut session) = session(&scratch, BEFORE, AFTER);
        let result = call(&mut session, "sym.definition", json!({"name": "dup"}));
        assert_eq!(
            stale_by_file(&result["candidates"]),
            BTreeMap::from([
                ("a.txt".to_owned(), Some(false)),
                ("b.txt".to_owned(), Some(true))
            ])
        );
        assert_eq!(
            lines(&mut session),
            [
                "lib/a.txt:1: fn dup() {}",
                "lib/b.txt:1: fn dup() {} (stale)"
            ]
        );
    }

    #[test]
    fn sym_search_flags_each_symbol_the_same_way() {
        let scratch = Scratch::new("stale-tags-search");
        let (_, mut session) = session(&scratch, BEFORE, AFTER);
        let result = call(
            &mut session,
            "sym.search",
            json!({"name": "dup", "match": "prefix"}),
        );
        assert_eq!(result["source"], "tags", "{result}");
        let symbols = result["symbols"].as_array().unwrap();
        let flags: Vec<(String, Option<bool>)> = symbols
            .iter()
            .map(|symbol| {
                (
                    format!(
                        "{}:{}",
                        symbol["location"]["path"]
                            .as_str()
                            .unwrap()
                            .rsplit('/')
                            .next()
                            .unwrap(),
                        symbol["name"].as_str().unwrap()
                    ),
                    symbol.get("stale").map(|stale| stale.as_bool().unwrap()),
                )
            })
            .collect();
        for (place, stale) in [
            ("a.txt:dup", Some(false)),
            ("b.txt:dup", Some(true)),
            ("b.txt:dupe", Some(true)),
        ] {
            assert!(
                flags.contains(&(place.to_owned(), stale)),
                "{place} {stale:?} in {flags:?}"
            );
        }
    }

    #[test]
    fn a_stale_tier_two_answer_still_replaces_a_fresh_tier_one_answer() {
        let scratch = Scratch::new("stale-replaces");
        let root = project(&scratch);
        write_at(&root, "lib/a.txt", "fn dispatch() {}\n", AFTER);
        // Tier 1 knows `dispatch` in `src/main.rs` and `tools/run.py`.
        write_at(
            &root,
            "tags",
            "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n\
             dispatch\tlib/a.txt\t1;\"\tf\n",
            INDEXED,
        );
        let mut session = scratch.session();
        index_root(&mut session, &root);
        let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        assert_eq!(result["source"], "tags", "{result}");
        let candidates = result["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{result}");
        assert_eq!(candidates[0]["stale"], true, "{result}");
    }
}

mod from_codegraph {
    use super::*;

    const GRAPH: &str = "// graph\nimpl Graph {\n    pub fn dispatch(&self) {}\n    pub fn dispatcher(&self) {}\n}\n";

    struct Fixture {
        scratch: Scratch,
    }

    impl Fixture {
        fn new(name: &str) -> Fixture {
            stub_on_path();
            let scratch = Scratch::new(name);
            let root = project(&scratch);
            write_at(&root, "lib/graph.txt", GRAPH, 1_700_000_000);
            write_at(&root, "lib/second.txt", GRAPH, 1_700_000_000);
            fs::create_dir_all(root.join(".codegraph")).unwrap();
            fs::create_dir_all(Self::stub_dir(&scratch)).unwrap();
            Fixture { scratch }
        }

        fn stub_dir(scratch: &Scratch) -> PathBuf {
            scratch.root().parent().unwrap().join("stub")
        }

        /// The stub answers `status` with `status` (a failure when
        /// `None`) and anything else with `answer`.
        fn says(&self, answer: &Value, status: Option<&str>) {
            let status = match status {
                Some(last) => format!(
                    "cat <<'EOF'\n{}\nEOF",
                    json!({"initialized": true, "lastIndexed": last})
                ),
                None => "echo 'no status' >&2; exit 3".to_owned(),
            };
            let body = format!(
                "if [ \"$1\" = status ]; then\n{status}\nexit\nfi\ncat <<'EOF'\n{answer}\nEOF\n"
            );
            fs::write(Self::stub_dir(&self.scratch).join("body.sh"), body).unwrap();
        }

        fn calls(&self) -> Vec<Vec<String>> {
            fs::read_to_string(Self::stub_dir(&self.scratch).join("calls.log"))
                .unwrap_or_default()
                .lines()
                .filter_map(|line| line.strip_prefix("ARGS"))
                .map(|args| args.split('\t').skip(1).map(str::to_owned).collect())
                .collect()
        }

        fn session(&self) -> Session {
            let mut session = self.scratch.session();
            index_root(&mut session, &self.scratch.root());
            session
        }
    }

    fn node(name: &str, file: &str, line: u64, updated: Option<u64>) -> Value {
        let mut node = json!({
            "id": format!("{file}:{name}"), "kind": "method", "name": name,
            "filePath": file, "startLine": line, "endLine": line,
        });
        if let Some(updated) = updated {
            node["updatedAt"] = json!(updated);
        }
        json!({"node": node, "score": 99.0})
    }

    fn peer(name: &str, file: &str, line: u64) -> Value {
        json!({
            "id": format!("{file}:{name}"), "name": name, "kind": "method",
            "filePath": file, "startLine": line, "relationships": ["calls"],
        })
    }

    fn callers(peers: &[Value]) -> Value {
        json!({
            "symbol": "run", "targets": [], "ambiguous": false,
            "callers": peers, "total": peers.len(), "truncated": false,
            "limit": 200, "definitions": [],
        })
    }

    /// The file `lib/graph.txt` was modified at 1_700_000_000 s.
    const BEFORE_FILE_MS: u64 = 1_600_000_000_000;
    const AFTER_FILE_MS: u64 = 1_800_000_000_000;

    #[test]
    fn a_node_older_than_its_file_is_stale_one_newer_is_not_one_without_a_time_has_no_field() {
        let fixture = Fixture::new("stale-cg-def");
        fixture.says(
            &json!([
                node("dispatch", "lib/graph.txt", 3, Some(BEFORE_FILE_MS)),
                node("dispatch", "lib/second.txt", 3, Some(AFTER_FILE_MS)),
            ]),
            None,
        );
        let mut session = fixture.session();
        let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        assert_eq!(result["source"], "codegraph", "{result}");
        assert_eq!(
            stale_by_file(&result["candidates"]),
            BTreeMap::from([
                ("graph.txt".to_owned(), Some(true)),
                ("second.txt".to_owned(), Some(false))
            ])
        );
        let shown = lines(&mut session);
        assert!(shown[0].ends_with("(stale)"), "{shown:?}");
        assert!(!shown[1].ends_with("(stale)"), "{shown:?}");

        fixture.says(
            &json!([node("dispatch", "lib/graph.txt", 3, None)]),
            Some("2030-01-01T00:00:00.000Z"),
        );
        let mut session = fixture.session();
        let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        assert_eq!(
            stale_by_file(&result["candidates"]),
            BTreeMap::from([("graph.txt".to_owned(), None)]),
            "a definition has its own time or none: status is not asked"
        );
    }

    #[test]
    fn callers_are_stale_by_the_last_indexed_of_status_json() {
        let fixture = Fixture::new("stale-cg-callers");
        fixture.says(
            &callers(&[
                peer("dispatch", "lib/graph.txt", 3),
                peer("dispatcher", "lib/second.txt", 4),
            ]),
            Some("2020-01-01T00:00:00.000Z"),
        );
        let mut session = fixture.session();
        let result = call(&mut session, "sym.callers", json!({"name": "run"}));
        assert_eq!(result["source"], "codegraph", "{result}");
        assert_eq!(
            lines(&mut session),
            [
                "lib/graph.txt:3: pub fn dispatch(&self) {} (stale)",
                "lib/second.txt:4: pub fn dispatcher(&self) {} (stale)"
            ]
        );
        let calls = fixture.calls();
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert_eq!(calls[0][0], "callers");
        assert_eq!(
            calls[1],
            ["status", "--json", fixture.scratch.root().to_str().unwrap()]
        );
    }

    #[test]
    fn callers_indexed_after_their_files_are_not_stale() {
        let fixture = Fixture::new("stale-cg-fresh");
        fixture.says(
            &callers(&[peer("dispatch", "lib/graph.txt", 3)]),
            Some("2030-01-01T00:00:00.000Z"),
        );
        let mut session = fixture.session();
        call(&mut session, "sym.callers", json!({"name": "run"}));
        assert_eq!(
            lines(&mut session),
            ["lib/graph.txt:3: pub fn dispatch(&self) {}"]
        );
    }

    #[test]
    fn when_status_fails_a_caller_has_no_flag_and_is_still_listed() {
        let fixture = Fixture::new("stale-cg-nostatus");
        fixture.says(&callers(&[peer("dispatch", "lib/graph.txt", 3)]), None);
        let mut session = fixture.session();
        let result = call(&mut session, "sym.callers", json!({"name": "run"}));
        assert_eq!(result["source"], "codegraph", "{result}");
        assert_eq!(
            lines(&mut session),
            ["lib/graph.txt:3: pub fn dispatch(&self) {}"]
        );
        assert_eq!(fixture.calls().len(), 2);
    }

    #[test]
    fn callees_are_flagged_the_same_way() {
        let fixture = Fixture::new("stale-cg-callees");
        let mut answer = callers(&[]);
        answer["callees"] = json!([peer("dispatch", "lib/graph.txt", 3)]);
        fixture.says(&answer, Some("2020-01-01T00:00:00Z"));
        let mut session = fixture.session();
        call(&mut session, "sym.callees", json!({"name": "run"}));
        assert_eq!(
            lines(&mut session),
            ["lib/graph.txt:3: pub fn dispatch(&self) {} (stale)"]
        );
    }
}
