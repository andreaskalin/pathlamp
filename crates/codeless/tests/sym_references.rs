//! `sym.references` under `codeless run`, as a black box: a process
//! that shares only the cache an earlier `sym.index` left.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-ref-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["project/.git", "home", "run"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        Sandbox(fs::canonicalize(dir).unwrap())
    }

    fn root(&self) -> PathBuf {
        self.0.join("project")
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn run(&self, args: &[&str]) -> Value {
        let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
            .arg("run")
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

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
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
