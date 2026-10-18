//! `xtask publish-check --metadata-only` against a minimal workspace in a
//! temporary directory: two published crates (`alpha`, `beta` depends on
//! `alpha`) and an unpublished `helper` that `beta` uses as a
//! dev-dependency, the shape of the real workspace in small.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const ROOT: &str = "[workspace]\nmembers = [\"alpha\", \"beta\", \"helper\"]\nresolver = \"3\"\n\n\
    [workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\nlicense = \"MIT\"\n\
    repository = \"https://example.invalid/repo\"\n\n\
    [workspace.dependencies]\n\
    alpha = { path = \"alpha\", version = \"=0.1.0\" }\n\
    helper = { path = \"helper\" }\n";

const ALPHA: &str = "[package]\nname = \"alpha\"\nversion.workspace = true\nedition.workspace = true\n\
    license.workspace = true\nrepository.workspace = true\ndescription = \"The first.\"\n";

const BETA: &str = "[package]\nname = \"beta\"\nversion.workspace = true\nedition.workspace = true\n\
    license.workspace = true\nrepository.workspace = true\ndescription = \"The second.\"\n\n\
    [dependencies]\nalpha.workspace = true\n\n[dev-dependencies]\nhelper.workspace = true\n";

const HELPER: &str = "[package]\nname = \"helper\"\nversion.workspace = true\nedition.workspace = true\n\
    license.workspace = true\npublish = false\n";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("xtask-publish-{}-{n}", std::process::id()));
        for name in ["alpha", "beta", "helper"] {
            fs::create_dir_all(dir.join(name).join("src")).unwrap();
            fs::write(dir.join(name).join("src/lib.rs"), "").unwrap();
        }
        let scratch = Scratch(dir);
        scratch.write("Cargo.toml", ROOT);
        scratch.write("alpha/Cargo.toml", ALPHA);
        scratch.write("beta/Cargo.toml", BETA);
        scratch.write("helper/Cargo.toml", HELPER);
        scratch
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }

    /// Replaces `from` with `to` in a manifest; the text must be there.
    fn edit(&self, path: &str, from: &str, to: &str) {
        let text = fs::read_to_string(self.0.join(path)).unwrap();
        assert!(text.contains(from), "{from:?} not in {path}");
        self.write(path, &text.replace(from, to));
    }

    fn check(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["publish-check", "--metadata-only", "--root"])
            .arg(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_fails_naming(scratch: &Scratch, words: &[&str]) {
    let output = scratch.check();
    let err = stderr(&output);
    assert!(!output.status.success(), "should fail: {err}");
    for word in words {
        assert!(err.contains(word), "{word:?} missing from: {err}");
    }
}

#[test]
fn a_well_formed_workspace_passes() {
    let scratch = Scratch::new();
    let output = scratch.check();
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn a_missing_description_is_named_with_its_crate() {
    let scratch = Scratch::new();
    scratch.edit("beta/Cargo.toml", "description = \"The second.\"\n", "");
    assert_fails_naming(&scratch, &["beta", "description"]);
}

#[test]
fn a_missing_repository_is_named_with_its_crate() {
    let scratch = Scratch::new();
    scratch.edit("alpha/Cargo.toml", "repository.workspace = true\n", "");
    assert_fails_naming(&scratch, &["alpha", "repository"]);
}

#[test]
fn a_caret_requirement_between_internal_crates_is_named() {
    let scratch = Scratch::new();
    scratch.edit("Cargo.toml", "version = \"=0.1.0\"", "version = \"0.1.0\"");
    assert_fails_naming(&scratch, &["beta", "alpha", "=0.1.0"]);
}

#[test]
fn a_version_on_an_unpublished_crate_is_named() {
    let scratch = Scratch::new();
    scratch.edit(
        "Cargo.toml",
        "helper = { path = \"helper\" }",
        "helper = { path = \"helper\", version = \"0.1.0\" }",
    );
    assert_fails_naming(&scratch, &["beta", "helper", "version"]);
}

#[test]
fn an_unpublished_crate_as_a_normal_dependency_is_named() {
    let scratch = Scratch::new();
    scratch.edit(
        "beta/Cargo.toml",
        "[dev-dependencies]\nhelper.workspace = true\n",
        "helper.workspace = true\n",
    );
    assert_fails_naming(&scratch, &["beta", "helper", "published"]);
}

#[test]
fn a_crate_version_that_differs_from_the_workspace_is_named() {
    let scratch = Scratch::new();
    scratch.edit(
        "alpha/Cargo.toml",
        "version.workspace = true",
        "version = \"0.2.0\"",
    );
    assert_fails_naming(&scratch, &["alpha", "0.2.0", "0.1.0"]);
}
