//! `sym.references` under `codeless run`, as a black box: a process
//! that shares only the cache an earlier `sym.index` left.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

use serde_json::Value;

struct Sandbox {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let dir = tempfile::Builder::new()
            .prefix("codeless-ref-")
            .tempdir()
            .unwrap();
        for sub in ["project/.git", "home", "run"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    fn root(&self) -> PathBuf {
        self.root.join("project")
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn run(&self, args: &[&str]) -> Value {
        let output = common::codeless()
            .arg("run")
            .args(args)
            .current_dir(self.root())
            .env("XDG_CACHE_HOME", self.root.join("xdg-cache"))
            .env("XDG_CONFIG_HOME", self.root.join("xdg-config"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env("HOME", self.root.join("home"))
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null())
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
}

#[test]
fn run_sym_references_returns_the_results_document_from_the_cache() {
    let sandbox = Sandbox::new();
    sandbox.write(
        "src/main.rs",
        "fn dispatch() {}\n\nfn main() {\n    dispatch();\n}\n",
    );
    sandbox.write("src/other.rs", "fn other() {\n    dispatch();\n}\n");
    sandbox.run(&["sym.index", "--wait"]);
    let result = sandbox.run(&["sym.references", "name=dispatch"]);
    assert_eq!(result["name"], "dispatch");
    assert_eq!(result["complete"], true);
    let document = &result["document"];
    assert_eq!(document["kind"], "results");
    assert_eq!(document["path"], "results:sym.references:dispatch");
    let blocks = document["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 2, "{result}");
    let root = sandbox.root();
    let target = |block: &Value| {
        block["spans"][0]["link"]["target"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        target(&blocks[0]),
        format!("{}:4:5", root.join("src/main.rs").display())
    );
    assert_eq!(
        target(&blocks[1]),
        format!("{}:2:5", root.join("src/other.rs").display())
    );
    assert_eq!(
        document["text"]["text"],
        "src/main.rs:4: dispatch();\nsrc/other.rs:2: dispatch();"
    );
}
