//! `sym.callers` and `sym.callees`: who calls a function and what it
//! calls, as a `results` document like `sym.references`'. Tier 1 reads
//! them off the extents of the definitions of each file, and so needs
//! the tree-sitter source; a project with a `.codegraph/` directory
//! and a `codegraph` program on `PATH` answers precisely (P82). The
//! program is a stub of this test, which records how it was called,
//! never the real one.

#![cfg(unix)]

mod sym_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use pathlamp_core::Session;
use serde_json::{Value, json};

use sym_support::{Instrumented, Scratch, call, finish_index, index_root, project, write};

/// The stub `codegraph`: it records its arguments in `calls.log`
/// beside the project, then runs `body.sh` from the same directory.
const STUB: &str = r#"#!/bin/sh
root=
prev=
for arg in "$@"; do
    if [ "$prev" = --path ]; then root=$arg; fi
    prev=$arg
done
dir=$(dirname "$root")/stub
{
    printf 'ARGS'
    for arg in "$@"; do printf '\t%s' "$arg"; done
    printf '\n'
} >> "$dir/calls.log"
exec /bin/sh "$dir/body.sh" "$@"
"#;

/// Puts the stub first on this process's `PATH`, once; nothing else of
/// the real `PATH` stays but the system directories, so no real
/// `codegraph` is found.
fn stub_on_path() {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        // A static is never dropped, so no `TempDir`: a fixed directory
        // of this binary under the target directory, which `cargo clean`
        // removes. The program is renamed into place, so two runs at
        // once are safe.
        let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pathlamp-cgcalls-stub");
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

/// A method called from another method and from a module function.
/// Line 9 and line 13 call `bump`; `run` (line 12 to 14) calls `bump`
/// and `helper`.
const COUNTER_PY: &str = "\
class Counter:
    def __init__(self):
        self.n = 0

    def bump(self):
        self.n += 1

    def twice(self):
        self.bump()


def run(counter):
    counter.bump()
    helper(counter)


def helper(counter):
    return counter
";

/// The same shape in a language with no grammar: the scope tier reads
/// it, and has no extents.
const COUNTER_JL: &str = "\
function jbump(c)
    c.n += 1
end

function jrun(c)
    jbump(c)
end
";

struct Fixture {
    scratch: Scratch,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        stub_on_path();
        let scratch = Scratch::new(name);
        let root = project(&scratch);
        write(&root, "tools/counter.py", COUNTER_PY);
        write(&root, "tools/counter.jl", COUNTER_JL);
        fs::create_dir_all(Self::stub_dir_of(&scratch)).unwrap();
        Fixture { scratch }
    }

    fn stub_dir_of(scratch: &Scratch) -> PathBuf {
        scratch.root().parent().unwrap().join("stub")
    }

    fn root(&self) -> PathBuf {
        self.scratch.root()
    }

    /// With a `.codegraph/` directory, and the stub printing `script`.
    fn indexed_by_codegraph(self, script: &str) -> Fixture {
        fs::create_dir_all(self.root().join(".codegraph")).unwrap();
        self.body(script);
        self
    }

    /// Makes `script` what the stub does after it has recorded the call.
    fn body(&self, script: &str) {
        fs::write(Self::stub_dir_of(&self.scratch).join("body.sh"), script).unwrap();
    }

    /// The stub printing `json`.
    fn prints(&self, json: &Value) {
        self.body(&format!("cat <<'EOF'\n{json}\nEOF"));
    }

    fn calls(&self) -> Vec<Vec<String>> {
        fs::read_to_string(Self::stub_dir_of(&self.scratch).join("calls.log"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.strip_prefix("ARGS"))
            .map(|args| args.split('\t').skip(1).map(str::to_owned).collect())
            .collect()
    }

    /// An indexed session, with a main loop when `served`, and the
    /// project's `counter.py` open so that results can be read.
    fn session(&self, served: bool) -> Session {
        let mut session = self.scratch.session();
        if served {
            session.set_job_waker(|| {});
        }
        index_root(&mut session, &self.root());
        call(
            &mut session,
            "doc.open",
            json!({"path": self.scratch.path("tools/counter.py")}),
        );
        session
    }
}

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

fn targets(result: &Value) -> Vec<Option<String>> {
    result["document"]["blocks"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|block| {
            block["spans"][0]["link"]["target"]
                .as_str()
                .map(str::to_owned)
        })
        .collect()
}

/// What `codegraph callers|callees --json` prints for `peers`.
fn graph_output(key: &str, peers: &[Value], total: usize, truncated: bool) -> Value {
    json!({
        "symbol": "bump", "targets": [], "ambiguous": false,
        key: peers, "total": total, "truncated": truncated, "limit": 200,
        "definitions": [],
    })
}

fn peer(name: &str, kind: &str, line: u64) -> Value {
    json!({
        "id": format!("{kind}:{name}"), "name": name, "kind": kind,
        "filePath": "tools/counter.py", "startLine": line, "relationships": ["calls"],
    })
}

/// The `source` of an answer from codegraph: with the tree-sitter
/// source, its callers and callees are shown as the call lines the
/// files have of them, which tree-sitter read.
fn from_codegraph() -> &'static str {
    if cfg!(feature = "tree-sitter") {
        "codegraph+tree-sitter"
    } else {
        "codegraph"
    }
}

fn expected_args(root: &std::path::Path, word: &str, name: &str) -> Vec<String> {
    [
        word,
        name,
        "--json",
        "--path",
        root.to_str().unwrap(),
        "--limit",
        "200",
    ]
    .map(str::to_owned)
    .to_vec()
}

#[cfg(feature = "tree-sitter")]
mod tier_one_from_extents {
    use super::*;

    #[test]
    fn the_calls_of_a_method_are_listed_with_the_function_around_each() {
        let fixture = Fixture::new("calls-callers");
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_eq!(result["name"], "bump");
        assert_eq!(result["source"], "tree-sitter", "{result}");
        assert_eq!(result["complete"], true, "{result}");
        assert_eq!(result["document"]["kind"], "results");
        assert_eq!(
            lines(&mut session),
            [
                "tools/counter.py:9: in twice: self.bump()",
                "tools/counter.py:13: in run: counter.bump()",
            ]
        );
        let python = fixture.scratch.path("tools/counter.py");
        assert_eq!(
            targets(&result),
            [
                Some(format!("{python}:9:14")),
                Some(format!("{python}:13:13"))
            ]
        );
        let info = call(&mut session, "doc.info", json!({}));
        assert_eq!(info["path"], "results:sym.callers:bump");
        let followed = call(&mut session, "nav.follow", json!({"link": "l2"}));
        assert_eq!(followed["location"]["pos"]["line"], 13);
    }

    #[test]
    fn the_callees_of_a_function_are_the_calls_in_its_extent_not_its_callers() {
        let fixture = Fixture::new("calls-callees");
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callees", json!({"name": "run"}));
        assert_eq!(result["source"], "tree-sitter", "{result}");
        assert_eq!(
            lines(&mut session),
            [
                "tools/counter.py:13: counter.bump()",
                "tools/counter.py:14: helper(counter)"
            ]
        );
        let info = call(&mut session, "doc.info", json!({}));
        assert_eq!(info["path"], "results:sym.callees:run");
        // `bump` has callees of its own, none of them `run`'s.
        call(&mut session, "sym.callers", json!({"name": "run"}));
        assert_eq!(lines(&mut session), ["no callers of run"]);
    }

    #[test]
    fn two_calls_on_one_line_are_two_entries() {
        let fixture = Fixture::new("calls-same-line");
        write(
            &fixture.root(),
            "tools/two.py",
            "def a():\n    b(); b()\n\n\ndef b():\n    pass\n",
        );
        let mut session = fixture.session(false);
        index_root(&mut session, &fixture.root());
        call(&mut session, "sym.callers", json!({"name": "b"}));
        assert_eq!(
            lines(&mut session),
            [
                "tools/two.py:2: in a: b(); b()",
                "tools/two.py:2: in a: b(); b()"
            ]
        );
    }

    #[test]
    fn a_name_nothing_calls_is_one_notice_and_no_link_not_an_error() {
        let fixture = Fixture::new("calls-none");
        let mut session = fixture.session(false);
        let callers = call(&mut session, "sym.callers", json!({"name": "zzz"}));
        assert_eq!(targets(&callers), [None]);
        assert_eq!(lines(&mut session), ["no callers of zzz"]);
        assert_eq!(callers["source"], "none", "{callers}");
        let callees = call(&mut session, "sym.callees", json!({"name": "zzz"}));
        assert_eq!(targets(&callees), [None]);
        assert_eq!(lines(&mut session), ["no callees of zzz"]);
        let info = call(&mut session, "doc.info", json!({}));
        assert_eq!(info["kind"], "results");
        assert_eq!(
            call(&mut session, "doc.links", json!({}))["links"],
            json!([])
        );
    }

    #[test]
    fn no_name_reads_the_identifier_at_the_position_and_none_there_is_1002() {
        let fixture = Fixture::new("calls-position");
        let mut session = fixture.session(false);
        // Line 9, column 14: the `bump` of `self.bump()`.
        let result = call(
            &mut session,
            "sym.callers",
            json!({"path": fixture.scratch.path("tools/counter.py"), "line": 9, "col": 14}),
        );
        assert_eq!(result["name"], "bump");
        // Line 3 column 1 is white space.
        let error = session
            .dispatch(
                "sym.callees",
                json!({"path": fixture.scratch.path("tools/counter.py"), "line": 3, "col": 1}),
            )
            .unwrap_err();
        assert_eq!((error.code(), error.kind()), (1002, "sym.no_identifier"));
    }

    #[test]
    fn a_name_that_is_no_identifier_is_a_notice_and_never_reaches_the_program() {
        let fixture = Fixture::new("calls-ident").indexed_by_codegraph("echo '{}'");
        let mut session = fixture.session(false);
        for name in ["--json", "a b", "x;y", "$(touch x)"] {
            let result = call(&mut session, "sym.callers", json!({"name": name}));
            assert_eq!(result["document"]["kind"], "results", "{name}");
        }
        assert!(fixture.calls().is_empty(), "{:?}", fixture.calls());
    }
}

#[test]
fn a_language_the_scope_tier_reads_has_no_extents_and_so_no_callers() {
    let fixture = Fixture::new("calls-jl");
    let mut session = fixture.session(false);
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture.scratch.path("tools/counter.jl")}),
    );
    let result = call(&mut session, "sym.callers", json!({"name": "jbump"}));
    assert_eq!(targets(&result), [None], "{result}");
    assert_eq!(lines(&mut session), ["no callers of jbump"]);
    assert_eq!(result["source"], "none", "{result}");
    let result = call(&mut session, "sym.callees", json!({"name": "jrun"}));
    assert_eq!(targets(&result), [None], "{result}");
    assert_eq!(result["source"], "none", "{result}");
}

mod from_codegraph {
    use super::*;

    fn callers_stub(fixture: &Fixture) {
        fixture.prints(&graph_output(
            "callers",
            &[peer("twice", "method", 8), peer("run", "function", 12)],
            2,
            false,
        ));
    }

    #[test]
    fn the_two_callers_the_stub_names_are_the_entries_located_as_source_codegraph() {
        let fixture = Fixture::new("calls-cg").indexed_by_codegraph("");
        callers_stub(&fixture);
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_eq!(result["source"], from_codegraph(), "{result}");
        assert_eq!(result["complete"], true, "{result}");
        assert!(result.get("job").is_none(), "{result}");
        let python = fixture.scratch.path("tools/counter.py");
        if cfg!(feature = "tree-sitter") {
            assert_eq!(
                targets(&result),
                [
                    Some(format!("{python}:9:14")),
                    Some(format!("{python}:13:13"))
                ]
            );
            assert_eq!(
                lines(&mut session),
                [
                    "tools/counter.py:9: in twice: self.bump()",
                    "tools/counter.py:13: in run: counter.bump()",
                ]
            );
        } else {
            assert_eq!(
                targets(&result),
                [
                    Some(format!("{python}:8:9")),
                    Some(format!("{python}:12:5"))
                ]
            );
            assert_eq!(
                lines(&mut session),
                [
                    "tools/counter.py:8: def twice(self):",
                    "tools/counter.py:12: def run(counter):"
                ]
            );
        }
        assert_eq!(
            fixture.calls(),
            [expected_args(&fixture.root(), "callers", "bump")]
        );
    }

    #[test]
    fn the_callees_ask_the_callees_subcommand() {
        let fixture = Fixture::new("calls-cg-callees").indexed_by_codegraph("");
        fixture.prints(&graph_output(
            "callees",
            &[peer("helper", "function", 17)],
            1,
            false,
        ));
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callees", json!({"name": "run"}));
        assert_eq!(result["source"], from_codegraph(), "{result}");
        let expected = if cfg!(feature = "tree-sitter") {
            "tools/counter.py:14: helper(counter)"
        } else {
            "tools/counter.py:17: def helper(counter):"
        };
        assert_eq!(lines(&mut session), [expected]);
        assert_eq!(
            fixture.calls(),
            [expected_args(&fixture.root(), "callees", "run")]
        );
    }

    #[test]
    fn a_cut_off_answer_ends_with_the_count_of_the_rest_and_no_link() {
        let fixture = Fixture::new("calls-cg-cut").indexed_by_codegraph("");
        fixture.prints(&graph_output(
            "callers",
            &[peer("twice", "method", 8), peer("run", "function", 12)],
            5,
            true,
        ));
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callers", json!({"name": "bump"}));
        let shown = lines(&mut session);
        assert_eq!(shown.len(), 3, "{shown:?}");
        assert_eq!(shown[2], "not listed: 3 more");
        assert_eq!(targets(&result)[2], None);
    }

    #[test]
    fn the_not_found_text_is_no_answer_and_leaves_what_the_files_have() {
        let fixture = Fixture::new("calls-cg-missing")
            .indexed_by_codegraph("echo 'ℹ Symbol \"bump\" not found'");
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_ne!(result["source"], "codegraph", "{result}");
        assert_eq!(fixture.calls().len(), 1);
        if cfg!(feature = "tree-sitter") {
            assert_eq!(result["source"], "tree-sitter", "{result}");
            assert_eq!(lines(&mut session).len(), 2);
        }
    }

    #[cfg(feature = "tree-sitter")]
    #[test]
    fn an_answer_with_no_entries_leaves_the_list_of_tier_one() {
        let fixture = Fixture::new("calls-cg-empty").indexed_by_codegraph("");
        fixture.prints(&graph_output("callers", &[], 0, false));
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_eq!(result["source"], "tree-sitter", "{result}");
        assert_eq!(
            lines(&mut session),
            [
                "tools/counter.py:9: in twice: self.bump()",
                "tools/counter.py:13: in run: counter.bump()",
            ]
        );
    }

    /// codegraph says which functions call; the files say where. A
    /// call the files have in a function codegraph does not name is
    /// not listed, and a function codegraph names that the files have
    /// no call in is listed as its definition.
    #[cfg(feature = "tree-sitter")]
    #[test]
    fn codegraph_s_callers_are_listed_as_the_call_lines_the_files_have_in_them() {
        let fixture = Fixture::new("calls-cg-both").indexed_by_codegraph("");
        fixture.prints(&graph_output(
            "callers",
            &[peer("run", "function", 12), peer("helper", "function", 17)],
            2,
            false,
        ));
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_eq!(result["source"], "codegraph+tree-sitter", "{result}");
        assert_eq!(
            lines(&mut session),
            [
                "tools/counter.py:13: in run: counter.bump()",
                "tools/counter.py:17: def helper(counter):",
            ]
        );
    }

    #[cfg(feature = "tree-sitter")]
    #[test]
    fn codegraph_s_callees_are_listed_as_the_call_lines_of_the_function() {
        let fixture = Fixture::new("calls-cg-both-callees").indexed_by_codegraph("");
        fixture.prints(&graph_output(
            "callees",
            &[peer("helper", "function", 17)],
            1,
            false,
        ));
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.callees", json!({"name": "run"}));
        assert_eq!(result["source"], "codegraph+tree-sitter", "{result}");
        assert_eq!(
            lines(&mut session),
            ["tools/counter.py:14: helper(counter)"]
        );
    }

    /// Callees are matched to call lines by name alone: of two
    /// functions codegraph names alike, the first takes the calls, and
    /// the second, with none left, keeps its definition line.
    #[cfg(feature = "tree-sitter")]
    #[test]
    fn a_callee_whose_calls_another_took_keeps_its_definition() {
        let fixture = Fixture::new("calls-cg-alike").indexed_by_codegraph("");
        write(
            &fixture.root(),
            "tools/other.py",
            "def helper(x):\n    return x\n",
        );
        let mut elsewhere = peer("helper", "function", 1);
        elsewhere["filePath"] = json!("tools/other.py");
        fixture.prints(&graph_output(
            "callees",
            &[peer("helper", "function", 17), elsewhere],
            2,
            false,
        ));
        let mut session = fixture.session(false);
        call(&mut session, "sym.callees", json!({"name": "run"}));
        let mut shown = lines(&mut session);
        shown.sort();
        assert_eq!(
            shown,
            [
                "tools/counter.py:14: helper(counter)",
                "tools/other.py:1: def helper(x):"
            ]
        );
    }

    #[test]
    fn a_node_whose_name_is_not_on_its_line_is_dropped() {
        let fixture = Fixture::new("calls-cg-liar").indexed_by_codegraph("");
        fixture.prints(&graph_output(
            "callers",
            &[peer("twice", "method", 12), peer("run", "function", 12)],
            2,
            false,
        ));
        let mut session = fixture.session(false);
        call(&mut session, "sym.callers", json!({"name": "bump"}));
        let expected = if cfg!(feature = "tree-sitter") {
            "tools/counter.py:13: in run: counter.bump()"
        } else {
            "tools/counter.py:12: def run(counter):"
        };
        assert_eq!(lines(&mut session), [expected]);
    }

    #[test]
    fn a_served_session_asks_in_a_job_and_publishes_the_upgrade() {
        let fixture = Fixture::new("calls-cg-served").indexed_by_codegraph("");
        callers_stub(&fixture);
        let mut session = fixture.session(true);
        let upgraded = session.registry().bus().subscribe("sym.upgraded");

        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_eq!(first["state"], "running", "{first}");
        assert_eq!(first["complete"], false, "{first}");
        assert_ne!(first["source"], "codegraph", "{first}");
        let job = first["job"].as_str().unwrap().to_owned();

        let finished = session.wait_job(&job, None).unwrap();
        assert_eq!(finished["source"], from_codegraph(), "{finished}");
        assert_eq!(finished["complete"], true, "{finished}");
        assert_eq!(targets(&finished).len(), 2, "{finished}");

        let events: Vec<_> = upgraded.try_iter().collect();
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].data["command"], "sym.callers");
        assert_eq!(events[0].data["result"], finished);

        // The same question takes the kept answer: no second run.
        let again = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_eq!(again["source"], from_codegraph(), "{again}");
        assert!(again.get("job").is_none(), "{again}");
        assert_eq!(fixture.calls().len(), 1);
    }

    #[test]
    fn a_callers_job_does_not_answer_a_callees_question() {
        let fixture = Fixture::new("calls-cg-kinds").indexed_by_codegraph("");
        callers_stub(&fixture);
        let mut session = fixture.session(true);
        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        let job = first["job"].as_str().unwrap().to_owned();
        session.wait_job(&job, None).unwrap();
        fixture.prints(&graph_output(
            "callees",
            &[peer("helper", "function", 17)],
            1,
            false,
        ));
        let other = call(&mut session, "sym.callees", json!({"name": "bump"}));
        assert_eq!(other["state"], "running", "{other}");
        let job = other["job"].as_str().unwrap().to_owned();
        let finished = session.wait_job(&job, None).unwrap();
        assert_eq!(finished["source"], "codegraph", "{finished}");
        assert_eq!(fixture.calls().len(), 2);
    }
    #[test]
    fn a_served_callees_job_is_a_callees_job_and_its_upgrade_a_callees_one() {
        let fixture = Fixture::new("calls-cg-callees-served").indexed_by_codegraph("");
        fixture.prints(&graph_output(
            "callees",
            &[peer("helper", "function", 17)],
            1,
            false,
        ));
        let mut session = fixture.session(true);
        let upgraded = session.registry().bus().subscribe("sym.upgraded");

        let first = call(&mut session, "sym.callees", json!({"name": "run"}));
        let job = first["job"].as_str().unwrap().to_owned();
        let status = call(&mut session, "job.status", json!({"job": job}));
        assert_eq!(status["command"], "sym.callees", "{status}");

        let finished = session.wait_job(&job, None).unwrap();
        assert_eq!(finished["source"], from_codegraph(), "{finished}");
        let events: Vec<_> = upgraded.try_iter().collect();
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].data["command"], "sym.callees");
        assert_eq!(events[0].data["result"], finished);
        assert_eq!(
            finished["document"]["id"], "results:sym.callees:run",
            "{finished}"
        );
        assert_eq!(targets(&finished).len(), 1, "{finished}");
    }

    #[test]
    fn a_served_callers_job_that_finds_nothing_upgrades_with_the_callers_of_the_files() {
        let fixture = Fixture::new("calls-cg-callers-none").indexed_by_codegraph("");
        fixture.prints(&graph_output("callers", &[], 0, false));
        let mut session = fixture.session(true);
        let upgraded = session.registry().bus().subscribe("sym.upgraded");

        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        let job = first["job"].as_str().unwrap().to_owned();
        let status = call(&mut session, "job.status", json!({"job": job}));
        assert_eq!(status["command"], "sym.callers", "{status}");

        let finished = session.wait_job(&job, None).unwrap();
        assert_eq!(
            finished["document"]["id"], "results:sym.callers:bump",
            "{finished}"
        );
        assert_eq!(finished["complete"], true, "{finished}");
        if cfg!(feature = "tree-sitter") {
            assert_eq!(finished["source"], "tree-sitter", "{finished}");
            assert_eq!(targets(&finished).len(), 2, "{finished}");
        }
        let events: Vec<_> = upgraded.try_iter().collect();
        assert_eq!(events.len(), 1, "an empty answer is an answer: {events:?}");
        assert_eq!(events[0].data["command"], "sym.callers");

        let again = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert!(again.get("job").is_none(), "kept: {again}");
        assert_eq!(fixture.calls().len(), 1);
    }
}

/// The fixture project, not indexed, in a served session whose index
/// job the returned source holds.
fn unindexed(fixture: &Fixture) -> (Session, std::sync::Arc<Instrumented>) {
    let mut session = fixture.scratch.session();
    session.set_job_waker(|| {});
    let source = Instrumented::held();
    session.set_symbol_source(source.clone());
    (session, source)
}

#[test]
fn before_the_index_exists_callers_say_so_and_start_the_index_job() {
    let fixture = Fixture::new("calls-unindexed");
    let (mut session, source) = unindexed(&fixture);
    let result = call(&mut session, "sym.callers", json!({"name": "bump"}));
    assert_eq!(result["complete"], false, "{result}");
    assert_eq!(result["waiting_for"], json!(["index"]), "{result}");
    assert_eq!(lines(&mut session), ["no callers of bump yet (indexing)"]);
    let jobs = call(&mut session, "job.list", json!({}))["jobs"].clone();
    let commands: Vec<&str> = jobs
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["state"] == "running")
        .map(|job| job["command"].as_str().unwrap())
        .collect();
    assert_eq!(commands, ["sym.index"], "{jobs}");
    finish_index(&mut session, &source);
}

/// The text of the `results` document a result carries, line by line.
fn document_lines(result: &Value) -> Vec<String> {
    result["document"]["text"]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("{result}"))
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// Asks `method` about `name` and, when the answer names a job, waits
/// for it: what a reader gets from `pathlamp ctl ... --wait`. The
/// session's results document, read after, is the answer's own, and a
/// complete answer has its whole list there.
fn asked_and_waited(session: &mut Session, method: &str, name: &str) -> (Value, Vec<String>) {
    let mut result = call(session, method, json!({"name": name}));
    if let Some(job) = result["job"].as_str().map(str::to_owned) {
        result = session.wait_job(&job, None).unwrap();
    }
    let shown = lines(session);
    assert_eq!(shown, document_lines(&result), "{result}");
    if result["complete"] == true {
        assert!(
            shown.iter().all(|line| !line.contains("indexing")),
            "complete, yet {shown:?}"
        );
    } else {
        assert_ne!(result["waiting_for"], json!(null), "{result}");
    }
    (result, shown)
}

mod asked_again {
    use super::*;

    /// The code 3 demo of 2026-12-08, section 1, on the fixture: a
    /// served session with codegraph, the same question four times.
    #[test]
    fn four_times_in_a_row_the_callers_and_the_callees_are_the_same_lines() {
        let fixture = Fixture::new("calls-again").indexed_by_codegraph(
            "case \"$1\" in callers) cat <<'EOF'\n\
             {\"callers\":[{\"name\":\"twice\",\"kind\":\"method\",\"filePath\":\"tools/counter.py\",\"startLine\":8},\
             {\"name\":\"run\",\"kind\":\"function\",\"filePath\":\"tools/counter.py\",\"startLine\":12}],\"total\":2,\"truncated\":false}\n\
             EOF\n;; *) cat <<'EOF'\n\
             {\"callees\":[{\"name\":\"helper\",\"kind\":\"function\",\"filePath\":\"tools/counter.py\",\"startLine\":17}],\"total\":1,\"truncated\":false}\n\
             EOF\n;; esac",
        );
        let mut session = fixture.session(true);
        for (method, name) in [("sym.callers", "bump"), ("sym.callees", "run")] {
            let mut seen = Vec::new();
            for _ in 0..4 {
                let (result, shown) = asked_and_waited(&mut session, method, name);
                assert_eq!(result["complete"], true, "{result}");
                seen.push(shown);
            }
            assert!(
                seen.iter().all(|shown| *shown == seen[0]),
                "{method}: {seen:#?}"
            );
            if cfg!(feature = "tree-sitter") {
                let call_lines: &[&str] = if method == "sym.callers" {
                    &[
                        "tools/counter.py:9: in twice: self.bump()",
                        "tools/counter.py:13: in run: counter.bump()",
                    ]
                } else {
                    &["tools/counter.py:14: helper(counter)"]
                };
                assert_eq!(seen[0], call_lines, "{method}");
            }
        }
    }

    /// The demo's first answer: the index is built while codegraph
    /// runs, and codegraph's answer comes after it. The list the
    /// session shows is that answer's, not the one asked before the
    /// index was there.
    #[test]
    fn an_answer_that_comes_after_the_index_shows_its_own_list() {
        let fixture = Fixture::new("calls-after-index").indexed_by_codegraph("");
        let output = graph_output(
            "callers",
            &[peer("twice", "method", 8), peer("run", "function", 12)],
            2,
            false,
        );
        fixture.body(&format!(
            "while [ ! -e \"$(dirname \"$0\")/go\" ]; do sleep 0.02; done\ncat <<'EOF'\n{output}\nEOF"
        ));
        let (mut session, source) = unindexed(&fixture);
        session.set_codegraph_limit(HELD_LIMIT);
        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_eq!(first["complete"], false, "{first}");
        assert_eq!(
            first["waiting_for"],
            json!(["index", "codegraph"]),
            "{first}"
        );
        let job = first["job"].as_str().unwrap().to_owned();
        finish_index(&mut session, &source);
        fs::write(Fixture::stub_dir_of(&fixture.scratch).join("go"), "").unwrap();
        let finished = session.wait_job(&job, None).unwrap();
        assert_eq!(finished["complete"], true, "{finished}");
        assert_eq!(finished["source"], from_codegraph(), "{finished}");
        let shown = lines(&mut session);
        assert_eq!(shown, document_lines(&finished), "{finished}");
        assert_eq!(shown.len(), 2, "{shown:?}");
    }

    /// The limit of a codegraph that a test holds: a loaded machine
    /// takes more than the default for what the test does meanwhile.
    const HELD_LIMIT: Duration = Duration::from_secs(60);

    /// The session of a fixture that holds codegraph.
    fn held_session(fixture: &Fixture) -> Session {
        let mut session = fixture.session(true);
        session.set_codegraph_limit(HELD_LIMIT);
        session
    }

    /// The fixture with codegraph's answer held until the test lets it
    /// through ([`let_through`]).
    fn held_codegraph(name: &str) -> Fixture {
        held_with(
            name,
            &[peer("twice", "method", 8), peer("run", "function", 12)],
        )
    }

    /// Like [`held_codegraph`], codegraph naming `peers`.
    fn held_with(name: &str, peers: &[Value]) -> Fixture {
        let fixture = Fixture::new(name).indexed_by_codegraph("");
        let output = graph_output("callers", peers, peers.len(), false);
        fixture.body(&format!(
            "while [ ! -e \"$(dirname \"$0\")/go\" ]; do sleep 0.02; done\ncat <<'EOF'\n{output}\nEOF"
        ));
        fixture
    }

    fn let_through(fixture: &Fixture) {
        fs::write(Fixture::stub_dir_of(&fixture.scratch).join("go"), "").unwrap();
    }

    /// The list of a question asked in another project, where nothing
    /// is asked later, is not replaced by the answer of a job of the
    /// first project's question, though both lists have one name.
    #[test]
    fn a_job_of_another_project_s_question_leaves_the_list_shown() {
        let fixture = held_codegraph("calls-other-project");
        let other = fixture.scratch.other_root();
        write(&other, "lib/use.py", "def caller(c):\n    c.bump()\n");
        let mut session = held_session(&fixture);
        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        let job = first["job"].as_str().unwrap().to_owned();
        index_root(&mut session, &other);
        let elsewhere = call(
            &mut session,
            "sym.callers",
            json!({"name": "bump", "path": other.join("lib/use.py").to_str().unwrap()}),
        );
        assert!(elsewhere.get("job").is_none(), "{elsewhere}");
        let shown = lines(&mut session);
        assert_eq!(shown, document_lines(&elsewhere), "{elsewhere}");
        let_through(&fixture);
        let finished = session.wait_job(&job, None).unwrap();
        // The session indexes one project at a time: project A's own
        // calls are not known any more, codegraph's answer still is.
        assert_eq!(finished["source"], "codegraph", "{finished}");
        assert_eq!(lines(&mut session), shown);
    }

    /// The same question from another place joins the running job, but
    /// that job ranks its answer from the first place: the list of the
    /// second question stays until it is asked again.
    #[test]
    fn a_job_asked_from_another_place_leaves_the_list_of_the_later_question() {
        let fixture = held_codegraph("calls-other-from");
        write(
            &fixture.root(),
            "lib/use.py",
            "def caller(c):\n    c.bump()\n",
        );
        let mut session = held_session(&fixture);
        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        let job = first["job"].as_str().unwrap().to_owned();
        let again = call(
            &mut session,
            "sym.callers",
            json!({"name": "bump", "path": fixture.scratch.path("lib/use.py")}),
        );
        assert_eq!(again["job"], first["job"], "{again}");
        let shown = lines(&mut session);
        assert_eq!(shown, document_lines(&again), "{again}");
        let_through(&fixture);
        session.wait_job(&job, None).unwrap();
        assert_eq!(lines(&mut session), shown);
    }

    /// A reader who left the first list before the later answer came
    /// finds the later answer's list when going back.
    #[test]
    fn a_list_reached_back_in_history_is_the_later_answer_s() {
        let fixture = held_with("calls-back", &[peer("twice", "method", 8)]);
        let mut session = held_session(&fixture);
        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        let job = first["job"].as_str().unwrap().to_owned();
        let before = lines(&mut session);
        call(
            &mut session,
            "nav.goto",
            json!({"path": fixture.scratch.path("tools/counter.py"), "line": 9}),
        );
        let_through(&fixture);
        let finished = session.wait_job(&job, None).unwrap();
        assert_ne!(before, document_lines(&finished), "{finished}");
        call(&mut session, "nav.back", json!({}));
        assert_eq!(lines(&mut session), document_lines(&finished), "{finished}");
        let again = call(&mut session, "sym.callers", json!({"name": "bump"}));
        assert_eq!(document_lines(&again), document_lines(&finished));
    }

    /// The question asked again since, or asked in another project,
    /// made the list left: the old job's answer is not put in its place.
    #[test]
    fn an_answer_to_another_question_replaces_no_list_left_behind() {
        let fixture = held_codegraph("calls-back-other");
        let other = fixture.scratch.other_root();
        write(&other, "lib/use.py", "def caller(c):\n    c.bump()\n");
        let mut session = held_session(&fixture);
        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        let job = first["job"].as_str().unwrap().to_owned();
        index_root(&mut session, &other);
        let elsewhere = call(
            &mut session,
            "sym.callers",
            json!({"name": "bump", "path": other.join("lib/use.py").to_str().unwrap()}),
        );
        assert!(elsewhere.get("job").is_none(), "{elsewhere}");
        call(
            &mut session,
            "nav.goto",
            json!({"path": other.join("lib/use.py").to_str().unwrap(), "line": 1}),
        );
        let_through(&fixture);
        session.wait_job(&job, None).unwrap();
        call(&mut session, "nav.back", json!({}));
        assert_eq!(lines(&mut session), document_lines(&elsewhere));
    }

    /// A codegraph answer that comes while the index is still built is
    /// not complete, and its list says so.
    #[test]
    fn an_answer_that_comes_before_the_index_is_not_complete() {
        let fixture = Fixture::new("calls-before-index").indexed_by_codegraph("");
        fixture.prints(&graph_output(
            "callers",
            &[peer("twice", "method", 8), peer("run", "function", 12)],
            2,
            false,
        ));
        let (mut session, source) = unindexed(&fixture);
        let first = call(&mut session, "sym.callers", json!({"name": "bump"}));
        let job = first["job"].as_str().unwrap().to_owned();
        let finished = session.wait_job(&job, None).unwrap();
        assert_eq!(finished["complete"], false, "{finished}");
        assert_eq!(finished["waiting_for"], json!(["index"]), "{finished}");
        let shown = lines(&mut session);
        assert_eq!(shown, document_lines(&finished), "{finished}");
        assert!(shown.last().unwrap().contains("indexing"), "{shown:?}");
        finish_index(&mut session, &source);
    }
}
