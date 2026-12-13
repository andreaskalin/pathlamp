//! `sym.callers` and `sym.callees` as a black box: under `pathlamp
//! run`, and through `pathlamp ctl --wait` against a served session.
//! The `codegraph` program is a stub of these tests, never the real
//! one, and `PATH` holds nothing but the stub's directory and the
//! system's.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

use serde_json::Value;

/// A method called from another method (line 9) and from a module
/// function (line 13).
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

/// A `PATH` with no `codegraph` in it.
const SYSTEM: &str = "/usr/bin:/bin";

struct Sandbox {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let dir = common::scratch("cl-cal-", "/run/pathlamp/t1.sock");
        for sub in ["project/.git", "home", "run"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        let sandbox = Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        };
        sandbox.write("tools/counter.py", COUNTER_PY);
        sandbox
    }

    fn root(&self) -> PathBuf {
        self.root.join("project")
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn pathlamp(&self, args: &[&str], path: Option<&str>) -> std::process::Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .current_dir(self.root())
            .env("XDG_CACHE_HOME", self.root.join("xdg-cache"))
            .env("XDG_CONFIG_HOME", self.root.join("xdg-config"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env("HOME", self.root.join("home"))
            .env_remove("PATHLAMP")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_CONFIG")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null());
        if let Some(path) = path {
            command.env("PATH", path);
        }
        command
    }

    /// The result `pathlamp run ARGS` prints, which must succeed.
    fn run(&self, args: &[&str], path: Option<&str>) -> Value {
        let output = self
            .pathlamp(&[&["run"], args].concat(), path)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
    }

    fn target(&self, line: usize, col: usize) -> String {
        format!("{}:{line}:{col}", self.path("tools/counter.py"))
    }

    fn path(&self, file: &str) -> String {
        self.root().join(file).to_string_lossy().into_owned()
    }
}

impl Sandbox {
    /// A stub `codegraph` that records each call in `stub/calls.log`
    /// and prints `answer`; returns the `PATH` that finds it.
    #[cfg(unix)]
    fn stub(&self, answer: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let stub = self.root.join("stub");
        fs::create_dir_all(stub.join("bin")).unwrap();
        let program = stub.join("bin/codegraph");
        fs::write(
            &program,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncat <<'EOF'\n{answer}\nEOF\n",
                stub.join("calls.log").display()
            ),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::create_dir_all(self.root().join(".codegraph")).unwrap();
        format!("{}:/usr/bin:/bin", stub.join("bin").display())
    }

    #[cfg(unix)]
    fn stub_calls(&self) -> Vec<String> {
        fs::read_to_string(self.root.join("stub/calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// What `codegraph callers --json` prints for the two callers of
/// `bump`, `total` counted by the program.
#[cfg(unix)]
fn callers_answer(total: usize, truncated: bool) -> String {
    format!(
        "{{\"symbol\": \"bump\", \"targets\": [], \"ambiguous\": false, \"callers\": [\
         {{\"id\": \"a\", \"name\": \"twice\", \"kind\": \"method\", \
         \"filePath\": \"tools/counter.py\", \"startLine\": 8, \"relationships\": [\"calls\"]}}, \
         {{\"id\": \"b\", \"name\": \"run\", \"kind\": \"function\", \
         \"filePath\": \"tools/counter.py\", \"startLine\": 12, \"relationships\": [\"calls\"]}}], \
         \"total\": {total}, \"truncated\": {truncated}, \"limit\": 200, \"definitions\": []}}"
    )
}

/// What a codegraph answer gives on this fixture: with the tree-sitter
/// source, the call lines the files have in the two callers codegraph
/// names, else the callers' definitions; and its `source`.
#[cfg(unix)]
fn from_codegraph(sandbox: &Sandbox) -> (Vec<Option<String>>, &'static str) {
    if cfg!(feature = "tree-sitter") {
        (
            vec![Some(sandbox.target(9, 14)), Some(sandbox.target(13, 13))],
            "codegraph+tree-sitter",
        )
    } else {
        (
            vec![Some(sandbox.target(8, 9)), Some(sandbox.target(12, 5))],
            "codegraph",
        )
    }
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

#[test]
fn run_sym_callers_lists_the_two_call_sites_from_extents() {
    let sandbox = Sandbox::new();
    sandbox.run(&["sym.index", "--wait"], Some(SYSTEM));
    let result = sandbox.run(&["sym.callers", "name=bump"], Some(SYSTEM));
    assert_eq!(result["name"], "bump");
    assert_eq!(result["document"]["kind"], "results");
    if !cfg!(feature = "tree-sitter") {
        // No extents without the tree-sitter source: nothing to list.
        assert_eq!(result["source"], "none", "{result}");
        assert_eq!(result["document"]["text"]["text"], "no callers of bump");
        return;
    }
    assert_eq!(result["source"], "tree-sitter", "{result}");
    assert_eq!(
        targets(&result),
        [Some(sandbox.target(9, 14)), Some(sandbox.target(13, 13))]
    );
}

#[test]
fn run_sym_callees_lists_the_calls_inside_the_function_not_its_callers() {
    let sandbox = Sandbox::new();
    sandbox.run(&["sym.index", "--wait"], Some(SYSTEM));
    let result = sandbox.run(&["sym.callees", "name=run"], Some(SYSTEM));
    if !cfg!(feature = "tree-sitter") {
        // No extents without the tree-sitter source: nothing to list.
        assert_eq!(result["source"], "none", "{result}");
        assert_eq!(result["document"]["text"]["text"], "no callees of run");
        return;
    }
    assert_eq!(result["source"], "tree-sitter", "{result}");
    assert_eq!(
        targets(&result),
        [Some(sandbox.target(13, 13)), Some(sandbox.target(14, 5))]
    );
    let none = sandbox.run(&["sym.callers", "name=run"], Some(SYSTEM));
    assert_eq!(targets(&none), [None]);
}

#[cfg(unix)]
#[test]
fn run_sym_callers_answers_from_codegraph_with_the_stub_on_path() {
    let sandbox = Sandbox::new();
    let path = sandbox.stub(&callers_answer(2, false));
    sandbox.run(&["sym.index", "--wait"], Some(&path));
    let result = sandbox.run(&["sym.callers", "name=bump"], Some(&path));
    let (expected, source) = from_codegraph(&sandbox);
    assert_eq!(result["source"], source, "{result}");
    assert_eq!(targets(&result), expected);
    assert_eq!(
        sandbox.stub_calls(),
        [
            format!(
                "callers bump --json --path {} --limit 200",
                sandbox.root().display()
            ),
            format!("status --json {}", sandbox.root().display())
        ]
    );
}

/// A running `pathlamp serve --headless`, killed on drop.
#[cfg(unix)]
struct Served(std::process::Child);

#[cfg(unix)]
impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
#[test]
fn ctl_sym_callers_wait_prints_the_codegraph_result_with_the_count_of_the_rest() {
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    let sandbox = Sandbox::new();
    let path = sandbox.stub(&callers_answer(5, true));
    let stderr = sandbox.root.join("run/server.stderr");
    let mut serve = sandbox.pathlamp(
        &["serve", "--headless", "--session", "t1", "--size", "100x30"],
        Some(&path),
    );
    let child = serve
        .stdout(Stdio::null())
        .stderr(common::stderr_to(&stderr))
        .spawn()
        .unwrap();
    let mut server = Served(child);
    let socket = sandbox.root.join("run/pathlamp/t1.sock");
    let give_up = Instant::now() + Duration::from_secs(20);
    while UnixStream::connect(&socket).is_err() {
        common::assert_running(&mut server.0, &socket, &stderr);
        assert!(Instant::now() < give_up, "timed out waiting for the socket");
        std::thread::sleep(Duration::from_millis(20));
    }
    let ctl = |args: &[&str]| {
        let output = sandbox
            .pathlamp(&[&["ctl", "--session", "t1"], args].concat(), Some(&path))
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    ctl(&["sym.index", "--wait"]);
    let result = ctl(&["sym.callers", "name=bump", "--wait"]);
    let (mut expected, source) = from_codegraph(&sandbox);
    expected.push(None);
    assert_eq!(result["source"], source, "{result}");
    assert_eq!(result["complete"], true, "{result}");
    assert_eq!(targets(&result), expected);
    let text = result["document"]["text"]["text"].as_str().unwrap();
    assert!(text.ends_with("\nnot listed: 3 more"), "{text}");
    assert_eq!(sandbox.stub_calls().len(), 2, "{:?}", sandbox.stub_calls());
}
