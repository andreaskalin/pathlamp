//! `sym.definition` under `codeless run`, as a black box: processes
//! that share only the cache, which the user can write by hand. Each
//! test has a project, a cache directory and a home directory of its
//! own.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};

/// A project and everything a process is pointed at, in a fresh
/// directory that is removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-def-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["project/.git", "outside", "home", "run"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        Sandbox(fs::canonicalize(dir).unwrap())
    }

    fn root(&self) -> PathBuf {
        self.0.join("project")
    }

    fn path(&self, file: &str) -> String {
        self.root().join(file).to_string_lossy().into_owned()
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = common::codeless();
        command
            .args(args)
            .current_dir(self.root())
            .env("XDG_CACHE_HOME", self.0.join("xdg-cache"))
            .env("XDG_CONFIG_HOME", self.0.join("xdg-config"))
            .env("XDG_RUNTIME_DIR", self.0.join("run"))
            .env("HOME", self.0.join("home"))
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null());
        command
    }

    /// The whole output of `codeless run ARGS`.
    fn output(&self, args: &[&str]) -> Output {
        let mut all = vec!["run"];
        all.extend(args);
        self.codeless(&all).output().unwrap()
    }

    /// The result `codeless run ARGS` prints, which must succeed.
    fn run(&self, args: &[&str]) -> Value {
        let output = self.output(args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
    }

    /// The one cache file there is.
    fn cache_file(&self) -> PathBuf {
        let mut files: Vec<PathBuf> = fs::read_dir(self.0.join("xdg-cache/codeless/index"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1, "{files:?}");
        files.remove(0)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn project() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.write(
        "src/main.rs",
        "fn dispatch(command: &str) {\n    display(command);\n}\n\n\
         fn display(text: &str) {\n    let _ = text;\n}\n\n\
         fn main() {\n    dispatch(\"open\");\n}\n",
    );
    sandbox.write(
        "tools/run.py",
        "def dispatch(command):\n    return discard(command)\n\n\n\
         def discard(command):\n    return None\n",
    );
    sandbox.write("server.go", "package server\n\nfunc Serve() {\n}\n");
    sandbox
}

/// The candidates as `file:line`, files relative to the project.
fn candidates(sandbox: &Sandbox, result: &Value) -> Vec<String> {
    result["candidates"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|c| {
            let path = Path::new(c["location"]["path"].as_str().unwrap());
            format!(
                "{}:{}",
                path.strip_prefix(sandbox.root()).unwrap().display(),
                c["location"]["pos"]["line"]
            )
        })
        .collect()
}

#[test]
fn run_sym_definition_lists_both_definitions_by_path_and_opens_nothing() {
    let sandbox = project();
    sandbox.run(&["sym.index", "--wait"]);
    let result = sandbox.run(&["sym.definition", "name=dispatch"]);
    assert_eq!(result["name"], "dispatch");
    assert_eq!(result["followed"], false);
    assert_eq!(
        candidates(&sandbox, &result),
        ["src/main.rs:1", "tools/run.py:1"]
    );
    assert!(result.get("document").is_none(), "{result}");
}

#[test]
fn run_sym_definition_of_a_name_with_one_definition_is_one_candidate() {
    let sandbox = project();
    sandbox.write("lib/unique.rs", "// one\n\nfn unique_fn() {}\n");
    sandbox.run(&["sym.index", "--wait"]);
    let result = sandbox.run(&["sym.definition", "name=unique_fn"]);
    assert_eq!(candidates(&sandbox, &result), ["lib/unique.rs:3"]);
}

/// Replaces the files of the cache by `files(real)`, the entries the
/// real index wrote being `real`.
fn rewrite_cache(sandbox: &Sandbox, files: impl FnOnce(&serde_json::Map<String, Value>) -> Value) {
    let file = sandbox.cache_file();
    let mut cache: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let edited = files(cache["files"].as_object().unwrap());
    cache["files"] = edited;
    fs::write(&file, serde_json::to_vec(&cache).unwrap()).unwrap();
}

fn definition(name: &str, offset: u64, line: u64, col: u64) -> Value {
    json!({
        "name": name, "kind": "function", "role": "definition",
        "pos": {"offset": offset, "line": line, "col": col}, "level": 1,
    })
}

#[test]
fn run_sym_definition_leaves_out_what_a_hand_written_cache_puts_outside_or_beyond() {
    let sandbox = project();
    sandbox.run(&["sym.index", "--wait"]);
    let outside = sandbox.0.join("outside/evil.rs");
    fs::write(&outside, "fn dispatch() {}\n").unwrap();
    sandbox.write("src/short.rs", "fn short() {}\n");
    let main = sandbox.path("src/main.rs");
    rewrite_cache(&sandbox, |real| {
        let stamp = |size: u64| json!({"mtime": 1_700_000_000_000_000_000_u64, "size": size});
        let mut files = serde_json::Map::new();
        files.insert(main.clone(), real[&main].clone());
        let mut evil = stamp(17);
        evil["symbols"] = json!([definition("dispatch", 3, 1, 4)]);
        files.insert(outside.to_string_lossy().into_owned(), evil);
        let mut short = stamp(14);
        short["symbols"] = json!([definition("dispatch", 900, 50, 1)]);
        files.insert(sandbox.path("src/short.rs"), short);
        Value::Object(files)
    });
    let result = sandbox.run(&["sym.definition", "name=dispatch"]);
    assert_eq!(candidates(&sandbox, &result), ["src/main.rs:1"]);
}

#[test]
fn run_sym_definition_of_a_name_with_an_escape_and_a_bidi_control_prints_neither_raw() {
    const HOSTILE: &str = "evil\u{1b}[31m\u{202e}name";
    let sandbox = project();
    sandbox.run(&["sym.index", "--wait"]);
    let main = sandbox.path("src/main.rs");
    rewrite_cache(&sandbox, |real| {
        let mut entry = real[&main].clone();
        entry["symbols"]
            .as_array_mut()
            .unwrap()
            .push(definition(HOSTILE, 3, 1, 4));
        let mut files = serde_json::Map::new();
        files.insert(main.clone(), entry);
        Value::Object(files)
    });
    let honest = sandbox.run(&["sym.definition", "name=dispatch"]);
    assert_eq!(candidates(&sandbox, &honest), ["src/main.rs:1"]);

    let name = format!("name={HOSTILE}");
    let output = sandbox.output(&["sym.definition", &name]);
    for (stream, bytes) in [("stdout", &output.stdout), ("stderr", &output.stderr)] {
        let text = String::from_utf8_lossy(bytes);
        assert!(!bytes.contains(&0x1b), "{stream} has an ESC: {text:?}");
        assert!(
            !text.contains('\u{202e}'),
            "{stream} has a bidi control: {text:?}"
        );
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("unknown command"), "{stderr}");
}

fn symbol_targets(result: &Value) -> Vec<String> {
    result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "implicit-symbol")
        .map(|l| l["target"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn run_doc_links_lists_symbol_links_from_the_cache_and_none_without_one() {
    let sandbox = project();
    sandbox.write("notes.md", "See `dispatch`, `display` and `nonesuch`.\n");
    let without = sandbox.run(&["doc.links", "path=notes.md"]);
    assert_eq!(symbol_targets(&without), [] as [String; 0]);
    assert_eq!(without["complete"], true);

    sandbox.run(&["sym.index", "--wait"]);
    let with = sandbox.run(&["doc.links", "path=notes.md"]);
    assert_eq!(symbol_targets(&with), ["sym:dispatch", "sym:display"]);
    assert_eq!(with["complete"], true);
}

#[test]
fn run_sym_definition_answers_from_a_tags_file_in_the_root() {
    let sandbox = project();
    sandbox.write("lib/two.txt", "one\nfn sharper() {}\n");
    sandbox.write(
        "tags",
        "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n\
         dispatch\tlib/two.txt\t/^fn sharper() {}$/;\"\tf\n\
         sharper\tlib/two.txt\t/^fn sharper() {}$/;\"\tf\n",
    );
    let result = sandbox.run(&["sym.definition", "name=sharper"]);
    assert_eq!(result["source"], "tags", "{result}");
    assert_eq!(candidates(&sandbox, &result), ["lib/two.txt:2"]);
    // The entry of a name the line does not hold is no candidate: the
    // indexed answer of `dispatch` stays.
    sandbox.run(&["sym.index", "--wait"]);
    let result = sandbox.run(&["sym.definition", "name=dispatch"]);
    assert_ne!(result["source"], "tags", "{result}");
    assert_eq!(
        candidates(&sandbox, &result),
        ["src/main.rs:1", "tools/run.py:1"]
    );
    let references = sandbox.run(&["sym.references", "name=sharper"]);
    assert_ne!(references["source"], "tags", "{references}");
}

#[test]
fn run_sym_definition_flags_a_tags_candidate_whose_file_is_newer_than_the_tags_file() {
    use std::time::{Duration, SystemTime};
    let sandbox = project();
    sandbox.write("lib/new.txt", "fn sharper() {}\n");
    sandbox.write("lib/old.txt", "fn blunter() {}\n");
    sandbox.write(
        "tags",
        "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n\
         blunter\tlib/old.txt\t1;\"\tf\n\
         sharper\tlib/new.txt\t1;\"\tf\n",
    );
    let touch = |file: &str, time: SystemTime| {
        fs::File::options()
            .write(true)
            .open(sandbox.root().join(file))
            .unwrap()
            .set_modified(time)
            .unwrap();
    };
    touch(
        "lib/new.txt",
        SystemTime::now() + Duration::from_secs(86_400),
    );
    touch(
        "lib/old.txt",
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
    );
    let result = sandbox.run(&["sym.definition", "name=sharper"]);
    assert_eq!(result["source"], "tags", "{result}");
    assert_eq!(result["candidates"][0]["stale"], true, "{result}");
    let result = sandbox.run(&["sym.definition", "name=blunter"]);
    assert_eq!(result["candidates"][0]["stale"], false, "{result}");
    sandbox.run(&["sym.index", "--wait"]);
    let result = sandbox.run(&["sym.definition", "name=dispatch"]);
    assert!(result["candidates"][0].get("stale").is_none(), "{result}");
}

/// What `codegraph query --json` prints, as a stub of these tests:
/// the method `dispatch` on line 3 of `lib/graph.txt`, which tier 1 does
/// not index.
const GRAPH_ANSWER: &str = "[{\"node\": {\"id\": \"method:dispatch\", \"kind\": \"method\", \
    \"name\": \"dispatch\", \"qualifiedName\": \"Graph::dispatch\", \
    \"filePath\": \"lib/graph.txt\", \"language\": \"rust\", \"startLine\": 3, \
    \"endLine\": 3, \"startColumn\": 4, \"endColumn\": 40, \
    \"updatedAt\": 1700000000000}, \"score\": 99.0}]";

/// A stub `codegraph` that records each call in `<sandbox>/stub/calls.log`
/// and prints [`GRAPH_ANSWER`], with the project's `lib/graph.txt`; the
/// real program is never on its `PATH`, which is returned (the stub's
/// directory and the system's).
#[cfg(unix)]
fn graph_stub(sandbox: &Sandbox) -> String {
    use std::os::unix::fs::PermissionsExt;
    let stub = sandbox.0.join("stub");
    fs::create_dir_all(stub.join("bin")).unwrap();
    let program = stub.join("bin/codegraph");
    fs::write(
        &program,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncat <<'EOF'\n{GRAPH_ANSWER}\nEOF\n",
            stub.join("calls.log").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    sandbox.write(
        "lib/graph.txt",
        "// graph\nimpl Graph {\n    pub fn dispatch() {}\n}\n",
    );
    format!("{}:/usr/bin:/bin", stub.join("bin").display())
}

fn stub_calls(sandbox: &Sandbox) -> Vec<String> {
    fs::read_to_string(sandbox.0.join("stub/calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn run_with_path(sandbox: &Sandbox, path: &str, args: &[&str]) -> Value {
    let mut command = sandbox.codeless(&[&["run"], args].concat());
    let output = command.env("PATH", path).output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[cfg(unix)]
#[test]
fn run_sym_definition_answers_from_codegraph_with_the_stub_on_path_and_the_directory_in_the_root() {
    let sandbox = project();
    let path = graph_stub(&sandbox);
    fs::create_dir_all(sandbox.root().join(".codegraph")).unwrap();
    run_with_path(&sandbox, &path, &["sym.index", "--wait"]);
    let result = run_with_path(&sandbox, &path, &["sym.definition", "name=dispatch"]);
    assert_eq!(result["source"], "codegraph", "{result}");
    assert_eq!(result["complete"], true, "{result}");
    assert!(result.get("job").is_none(), "{result}");
    assert_eq!(candidates(&sandbox, &result), ["lib/graph.txt:3"]);
    assert_eq!(
        stub_calls(&sandbox),
        [format!(
            "query dispatch --json --path {} --limit 200",
            sandbox.root().display()
        )]
    );
}

#[cfg(unix)]
#[test]
fn run_sym_definition_runs_no_codegraph_without_the_directory_or_without_the_program() {
    let sandbox = project();
    let path = graph_stub(&sandbox);
    run_with_path(&sandbox, &path, &["sym.index", "--wait"]);
    // The program is there, the directory is not.
    let result = run_with_path(&sandbox, &path, &["sym.definition", "name=dispatch"]);
    assert_ne!(result["source"], "codegraph", "{result}");
    // The directory is there, the program is not on `PATH`.
    fs::create_dir_all(sandbox.root().join(".codegraph")).unwrap();
    let empty = sandbox.0.join("empty-bin");
    fs::create_dir_all(&empty).unwrap();
    let result = run_with_path(
        &sandbox,
        empty.to_str().unwrap(),
        &["sym.definition", "name=dispatch"],
    );
    assert_ne!(result["source"], "codegraph", "{result}");
    assert!(
        result["candidates"]
            .as_array()
            .is_some_and(|c| !c.is_empty())
    );
    assert!(
        stub_calls(&sandbox).is_empty(),
        "{:?}",
        stub_calls(&sandbox)
    );
}

/// A running `codeless serve --headless` with the stub first on its
/// `PATH`, killed on drop.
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
fn ctl_sym_definition_wait_prints_the_upgraded_result_of_a_served_session_with_the_stub() {
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    let sandbox = project();
    let path = graph_stub(&sandbox);
    fs::create_dir_all(sandbox.root().join(".codegraph")).unwrap();
    let mut serve =
        sandbox.codeless(&["serve", "--headless", "--session", "t1", "--size", "100x30"]);
    let child = serve
        .env("PATH", &path)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut server = Served(child);
    let socket = sandbox.0.join("run/codeless/t1.sock");
    let give_up = Instant::now() + Duration::from_secs(20);
    while UnixStream::connect(&socket).is_err() {
        assert!(server.0.try_wait().unwrap().is_none(), "exited early");
        assert!(Instant::now() < give_up, "timed out waiting for the socket");
        std::thread::sleep(Duration::from_millis(20));
    }
    let ctl = |args: &[&str]| {
        let mut command = sandbox.codeless(&[&["ctl", "--session", "t1"], args].concat());
        let output = command.env("PATH", &path).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    ctl(&["sym.index", "--wait"]);
    let result = ctl(&["sym.definition", "name=dispatch", "--wait"]);
    assert_eq!(result["source"], "codegraph", "{result}");
    assert_eq!(result["complete"], true, "{result}");
    assert_eq!(candidates(&sandbox, &result), ["lib/graph.txt:3"]);
    assert_eq!(stub_calls(&sandbox).len(), 1, "{:?}", stub_calls(&sandbox));
}
