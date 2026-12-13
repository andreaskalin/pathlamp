//! A project with a `.codegraph/` directory and a `codegraph` program on
//! `PATH` answers `sym.definition` as the provider `codegraph` (P82):
//! the program is a stub of this test, which records how it was called,
//! never the real one. A served session runs it as a job, a session with
//! no loop in the calling thread, and a stub that fails, prints what is
//! not an answer or runs too long leaves the files' own answer.

#![cfg(unix)]

mod sym_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use serde_json::{Value, json};

use sym_support::{Scratch, call, index_root, project, write};

/// The stub `codegraph`: it records its arguments and two variables of
/// its environment in `calls.log` beside the project, then runs
/// `body.sh` from the same directory. The directory of a test is
/// `<scratch>/stub`.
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
    printf 'SOCKET=%s\n' "${CODELESS_SOCKET-unset}"
    printf 'FILE=%s\n' "${CODELESS_FILE-unset}"
    printf 'DO_NOT_TRACK=%s\n' "${DO_NOT_TRACK-unset}"
} >> "$dir/calls.log"
exec /bin/sh "$dir/body.sh" "$@"
"#;

/// Puts the stub first on this process's `PATH`, once, before any
/// session of this binary looks at it. Nothing else of the real `PATH`
/// stays but the system directories, so no real `codegraph` is found.
fn stub_on_path() {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        // A static is never dropped, so no `TempDir`: a fixed directory
        // of this binary under the target directory, which `cargo clean`
        // removes. The program is renamed into place, so two runs at
        // once are safe.
        let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pathlamp-cgstub-stub");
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

/// The graph file the stub's answers point into: the line `3` has a
/// method called `dispatch` after four spaces.
const GRAPH_RS: &str =
    "// graph\nimpl Graph {\n    pub fn dispatch(&self) {}\n    pub fn dispatcher(&self) {}\n}\n";

/// A node of `codegraph query --json`.
fn node(name: &str, kind: &str, file: &str, line: u64) -> Value {
    json!({
        "node": {
            "id": format!("{kind}:{name}:{line}"), "kind": kind, "name": name,
            "qualifiedName": format!("Graph::{name}"), "filePath": file,
            "language": "rust", "startLine": line, "endLine": line,
            "startColumn": 4, "endColumn": 40, "updatedAt": 1_700_000_000_000_u64,
        },
        "score": 99.0,
    })
}

/// What the stub prints for `dispatch`: the method, a fuzzy neighbour
/// of another name, a file node and an import, which are no definitions.
fn answer() -> String {
    json!([
        node("dispatch", "method", "lib/graph.txt", 3),
        node("dispatcher", "method", "lib/graph.txt", 4),
        node("graph.txt", "file", "lib/graph.txt", 1),
        node("dispatch", "import", "lib/graph.txt", 1),
    ])
    .to_string()
}

/// The fixture project with `lib/graph.txt`, and the stub of the test
/// ready in `<scratch>/stub`; with `.codegraph/` when `indexed_by`.
struct Fixture {
    scratch: Scratch,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        stub_on_path();
        let scratch = Scratch::new(name);
        let root = project(&scratch);
        write(&root, "lib/graph.txt", GRAPH_RS);
        fs::create_dir_all(root.join(".codegraph")).unwrap();
        fs::create_dir_all(Self::stub_dir_of(&scratch)).unwrap();
        let fixture = Fixture { scratch };
        fixture.body(&format!("cat <<'EOF'\n{}\nEOF", answer()));
        fixture
    }

    fn stub_dir_of(scratch: &Scratch) -> PathBuf {
        scratch.root().parent().unwrap().join("stub")
    }

    fn stub_dir(&self) -> PathBuf {
        Self::stub_dir_of(&self.scratch)
    }

    fn root(&self) -> PathBuf {
        self.scratch.root()
    }

    /// Makes `script` what the stub does after it has recorded the call.
    fn body(&self, script: &str) {
        fs::write(self.stub_dir().join("body.sh"), script).unwrap();
    }

    /// Without the `.codegraph/` directory.
    fn without_index(self) -> Fixture {
        fs::remove_dir_all(self.root().join(".codegraph")).unwrap();
        self
    }

    /// The calls the stub recorded, each as the arguments after the
    /// program's name; `SOCKET`, `FILE` and `DO_NOT_TRACK` lines are
    /// kept apart in [`environment`](Self::environment).
    fn calls(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.stub_dir().join("calls.log"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.strip_prefix("ARGS"))
            .map(|args| args.split('\t').skip(1).map(str::to_owned).collect())
            .collect()
    }

    /// The recorded `NAME=value` lines of the environment.
    fn environment(&self) -> Vec<String> {
        fs::read_to_string(self.stub_dir().join("calls.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.starts_with("ARGS"))
            .map(str::to_owned)
            .collect()
    }

    /// A session of the project, indexed, with a main loop when `served`.
    fn session(&self, served: bool) -> Session {
        let mut session = self.scratch.session();
        if served {
            session.set_job_waker(|| {});
        }
        index_root(&mut session, &self.root());
        session
    }
}

/// The word tier 1 gives in `source` for the fixture's Rust and Python.
fn tier_one() -> &'static str {
    if cfg!(feature = "tree-sitter") {
        "tree-sitter"
    } else {
        "scopes"
    }
}

/// Each candidate as `file:line:col`, the file relative to `root`.
fn places(root: &Path, result: &Value) -> Vec<String> {
    result["candidates"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|symbol| {
            let at = &symbol["location"];
            format!(
                "{}:{}:{}",
                Path::new(at["path"].as_str().unwrap())
                    .strip_prefix(root)
                    .unwrap()
                    .display(),
                at["pos"]["line"],
                at["pos"]["col"]
            )
        })
        .collect()
}

fn job_of(result: &Value) -> String {
    result["job"]
        .as_str()
        .unwrap_or_else(|| panic!("no job in {result}"))
        .to_owned()
}

fn expected_args(root: &Path, name: &str) -> Vec<String> {
    [
        "query",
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

#[test]
fn the_stub_s_nodes_are_located_in_their_files_as_source_codegraph() {
    let fixture = Fixture::new("cg-run");
    let mut session = fixture.session(false);
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(places(&fixture.root(), &result), ["lib/graph.txt:3:12"]);
    assert_eq!(result["source"], "codegraph", "{result}");
    assert_eq!(result["candidates"][0]["kind"], "method", "{result}");
    assert_eq!(result["complete"], true, "{result}");
    assert!(result.get("job").is_none(), "{result}");
}

#[test]
fn the_stub_is_called_with_the_fixed_arguments_and_nothing_else() {
    let fixture = Fixture::new("cg-args");
    let mut session = fixture.session(false);
    call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(
        fixture.calls(),
        [expected_args(&fixture.root(), "dispatch")],
        "{:?}",
        fixture.calls()
    );
}

#[test]
fn the_stub_has_no_session_socket_or_context_and_is_asked_not_to_track() {
    let fixture = Fixture::new("cg-env");
    let mut session = fixture.session(false);
    call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(
        fixture.environment(),
        ["SOCKET=unset", "FILE=unset", "DO_NOT_TRACK=1"]
    );
}

#[test]
fn a_name_that_is_not_an_identifier_never_reaches_the_stub() {
    let fixture = Fixture::new("cg-ident");
    let mut session = fixture.session(false);
    for name in ["--json", "a b", "x;y", "dispatch.run", "$(touch x)", "a-b"] {
        let _ = session.dispatch("sym.definition", json!({"name": name}));
    }
    assert!(fixture.calls().is_empty(), "{:?}", fixture.calls());
    call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(fixture.calls().len(), 1, "an identifier does reach it");
}

#[test]
fn a_served_session_starts_no_job_for_a_name_that_is_not_an_identifier() {
    let fixture = Fixture::new("cg-ident-served");
    let mut session = fixture.session(true);
    for name in ["a-b", "dispatch.run"] {
        let error = session
            .dispatch("sym.definition", json!({"name": name}))
            .unwrap_err();
        assert_eq!((error.code(), error.kind()), (1001, "sym.not_found"));
        assert_eq!(error.data("complete"), Some(&json!(true)), "{name}");
        assert!(error.data("job").is_none(), "{name}: {error:?}");
    }
    let jobs = call(&mut session, "job.list", json!({}))["jobs"].clone();
    let running = jobs
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["state"] == "running")
        .count();
    assert_eq!(running, 0, "{jobs}");
    assert!(fixture.calls().is_empty(), "{:?}", fixture.calls());
}

#[test]
fn a_project_with_no_codegraph_directory_answers_from_tier_one_and_runs_nothing() {
    let fixture = Fixture::new("cg-absent").without_index();
    let mut session = fixture.session(false);
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["source"], tier_one(), "{result}");
    assert_eq!(
        places(&fixture.root(), &result),
        ["src/main.rs:1:4", "tools/run.py:1:5"]
    );
    assert!(fixture.calls().is_empty(), "{:?}", fixture.calls());

    // The directory is looked for at every question, not once.
    fs::create_dir_all(fixture.root().join(".codegraph")).unwrap();
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["source"], "codegraph", "{result}");
    assert_eq!(fixture.calls().len(), 1);
}

#[test]
fn a_served_session_runs_the_stub_as_a_job_and_publishes_the_upgrade() {
    let fixture = Fixture::new("cg-served");
    let mut session = fixture.session(true);
    let root = fixture.root();
    let upgraded = session.registry().bus().subscribe("sym.upgraded");

    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(first["state"], "running", "{first}");
    assert_eq!(first["complete"], false, "{first}");
    assert_eq!(first["source"], tier_one(), "{first}");
    let job = job_of(&first);

    let finished = session.wait_job(&job, None).unwrap();
    assert_eq!(places(&root, &finished), ["lib/graph.txt:3:12"]);
    assert_eq!(finished["source"], "codegraph", "{finished}");
    assert_eq!(finished["complete"], true, "{finished}");

    let events: Vec<_> = upgraded.try_iter().collect();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].data["result"], finished);
    assert_eq!(fixture.calls().len(), 1);
}

/// The process ids the stub recorded in `pids`, one per line.
fn recorded_pids(fixture: &Fixture) -> Vec<String> {
    fs::read_to_string(fixture.stub_dir().join("pids"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn alive(pid: &str) -> bool {
    Command::new("sh")
        .args(["-c", "kill -0 \"$0\" 2>/dev/null", pid])
        .status()
        .unwrap()
        .success()
}

/// What each way of failing is called in `failed`, in the order of
/// [`failing`].
fn failing() -> Vec<(&'static str, String)> {
    vec![
        ("not JSON", "echo 'this is not json'".to_owned()),
        (
            "not initialized",
            "echo '✗ CodeGraph not initialized in /somewhere'".to_owned(),
        ),
        ("another shape", "echo '{\"nodes\": []}'".to_owned()),
        (
            "a non-zero exit",
            format!("cat <<'EOF'\n{}\nEOF\nexit 3", answer()),
        ),
    ]
}

#[test]
fn output_that_is_no_answer_and_a_failing_exit_leave_tier_one_with_the_reason() {
    for (what, script) in failing() {
        let fixture = Fixture::new("cg-fail");
        fixture.body(&script);
        let mut session = fixture.session(true);
        let root = fixture.root();
        let upgraded = session.registry().bus().subscribe("sym.upgraded");
        let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        let job = job_of(&first);
        let finished = session.wait_job(&job, None).unwrap();
        assert_eq!(
            places(&root, &finished),
            ["src/main.rs:1:4", "tools/run.py:1:5"],
            "{what}: {finished}"
        );
        assert_eq!(finished["source"], tier_one(), "{what}: {finished}");
        let failed = finished["failed"]
            .as_str()
            .unwrap_or_else(|| panic!("{what}: {finished}"));
        assert!(failed.starts_with("codegraph: "), "{what}: {failed}");
        assert!(failed.len() > "codegraph: ".len(), "{what}: {failed}");
        let status = call(&mut session, "job.status", json!({"job": job}));
        assert_eq!(status["state"], "done", "{what}: {status}");
        assert_eq!(upgraded.try_iter().count(), 0, "{what}");
    }
}

#[test]
fn a_failing_stub_without_a_loop_leaves_tier_one_without_an_error() {
    for (what, script) in failing() {
        let fixture = Fixture::new("cg-fail-run");
        fixture.body(&script);
        let mut session = fixture.session(false);
        let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        assert_eq!(fixture.calls().len(), 1, "{what}: the stub ran");
        assert_eq!(result["source"], tier_one(), "{what}: {result}");
        assert_eq!(
            places(&fixture.root(), &result),
            ["src/main.rs:1:4", "tools/run.py:1:5"],
            "{what}"
        );
    }
}

#[test]
fn a_stub_that_sleeps_past_the_timeout_is_killed_and_nothing_of_it_remains() {
    let fixture = Fixture::new("cg-sleep");
    fixture.body(&format!(
        "echo $$ >> '{pids}'\nsleep 60 &\necho $! >> '{pids}'\nwait",
        pids = fixture.stub_dir().join("pids").display()
    ));
    let mut session = fixture.session(true);
    let started = Instant::now();
    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let finished = session.wait_job(&job_of(&first), None).unwrap();
    let took = started.elapsed();
    assert!(took >= Duration::from_secs(5), "{took:?}");
    assert!(took < Duration::from_secs(15), "{took:?}");
    assert_eq!(finished["source"], tier_one(), "{finished}");
    let failed = finished["failed"].as_str().unwrap();
    assert!(failed.starts_with("codegraph: "), "{failed}");
    assert!(
        failed.contains("timed out") || failed.contains("5 s"),
        "{failed}"
    );

    let pids = recorded_pids(&fixture);
    assert_eq!(pids.len(), 2, "{pids:?}");
    let deadline = Instant::now() + Duration::from_secs(3);
    while pids.iter().any(|pid| alive(pid)) {
        assert!(Instant::now() < deadline, "still running: {pids:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn one_invocation_takes_this_long_on_average() {
    const RUNS: usize = 20;
    let fixture = Fixture::new("cg-timing");
    let mut session = fixture.session(false);
    let mut seconds = Vec::new();
    for _ in 0..RUNS {
        let started = Instant::now();
        let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        seconds.push(started.elapsed().as_secs_f64());
        assert_eq!(result["source"], "codegraph", "{result}");
    }
    assert_eq!(fixture.calls().len(), RUNS);
    let mean = seconds.iter().sum::<f64>() / RUNS as f64;
    let min = seconds.iter().copied().fold(f64::MAX, f64::min);
    let max = seconds.iter().copied().fold(0.0, f64::max);
    let spread = (seconds.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / RUNS as f64).sqrt();
    println!(
        "codegraph stub, {RUNS} invocations of sym.definition: mean {:.1} ms, \
         standard deviation {:.1} ms, min {:.1} ms, max {:.1} ms",
        mean * 1e3,
        spread * 1e3,
        min * 1e3,
        max * 1e3
    );
}
