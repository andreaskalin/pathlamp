//! Runs the built xtask binary against a throwaway workspace.
//! Never runs `ci` or `test` against the real workspace: that would recurse.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CLEAN: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n";
const MISFORMATTED: &str = "pub fn add(a:i32,b:i32)->i32{a+b}\n";
const CLIPPY_WARNING: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    return a + b;\n}\n";

struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new(lib_rs: &str) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-scratch-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\nedition = \"2024\"\nlicense = \"MIT\"\npublish = false\n",
        )
        .unwrap();
        fs::write(dir.join("src/lib.rs"), lib_rs).unwrap();
        let real_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        fs::copy(real_root.join("deny.toml"), dir.join("deny.toml")).unwrap();
        fs::write(
            dir.join("THIRD-PARTY.md"),
            "# Third-party\n\n| Crate | Version | Licence |\n|---|---|---|\n",
        )
        .unwrap();
        Scratch(tmp)
    }

    fn xtask(&self, args: &[&str]) -> Output {
        run_xtask(self.0.path(), args)
    }
}

fn run_xtask(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .arg("--root")
        .arg(root)
        // Each scratch workspace builds into its own target, even when the
        // caller shares one: the scratch crates all have the same name.
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn ci_on_clean_workspace_passes_and_names_every_sub_task() {
    let scratch = Scratch::new(CLEAN);
    // Advisories need the RustSec database (network); the licence tests cover the rest.
    let out = scratch.xtask(&["ci", "--deny-checks", "licenses,bans"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    let positions: Vec<_> = [
        "fmt",
        "clippy",
        "windows-lint",
        "mac-lint",
        "test",
        "temp-grep",
        "canonicalize-grep",
        "opened-files",
        "deny",
        "no-c",
        "rust-version",
        "third-party",
        "publish-metadata",
        "scripts",
        "docs",
    ]
    .iter()
    .map(|name| {
        text.find(&format!("xtask: {name}"))
            .unwrap_or_else(|| panic!("{name} not printed in {text}"))
    })
    .collect();
    assert!(positions.is_sorted(), "sub-tasks out of order: {text}");
}

#[test]
fn rust_version_alone_passes_on_a_clean_workspace_without_running_others() {
    let scratch = Scratch::new(CLEAN);
    lock(&scratch);
    let out = scratch.xtask(&["rust-version"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(text.contains("xtask: rust-version"), "{text}");
    assert!(!text.contains("xtask: fmt"), "{text}");
    assert!(!text.contains("xtask: no-c"), "{text}");
}

/// A published crate that says Rust 1.86, with a dependency, outside the
/// workspace, that says 1.90. The second value holds the dependency's
/// directory until the test ends.
fn needs_a_newer_rust() -> (Scratch, tempfile::TempDir) {
    let dep = tempfile::Builder::new()
        .prefix("xtask-newer-")
        .tempdir()
        .unwrap();
    fs::create_dir_all(dep.path().join("src")).unwrap();
    fs::write(
        dep.path().join("Cargo.toml"),
        "[package]\nname = \"newer\"\nversion = \"3.1.4\"\nedition = \"2024\"\n\
         rust-version = \"1.90\"\nlicense = \"MIT\"\n",
    )
    .unwrap();
    fs::write(dep.path().join("src/lib.rs"), CLEAN).unwrap();
    let scratch = Scratch::new(CLEAN);
    fs::write(
        scratch.0.path().join("Cargo.toml"),
        format!(
            "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
             rust-version = \"1.86\"\nlicense = \"MIT\"\n\n\
             [dependencies]\nnewer = {{ path = '{}', version = \"3.1.4\" }}\n",
            dep.path().display()
        ),
    )
    .unwrap();
    lock(&scratch);
    (scratch, dep)
}

#[test]
fn rust_version_names_a_dependency_that_needs_a_newer_rust() {
    let (scratch, _dep) = needs_a_newer_rust();
    let out = scratch.xtask(&["rust-version"]);
    assert!(!out.status.success(), "{out:?}");
    let errors = stderr(&out);
    for part in ["`newer`", "3.1.4", "1.90", "1.86", "rust-version failed"] {
        assert!(errors.contains(part), "{part}: {errors}");
    }
}

#[test]
fn ci_fails_when_a_dependency_needs_a_newer_rust_and_names_it() {
    let (scratch, _dep) = needs_a_newer_rust();
    let out = scratch.xtask(&["ci", "--deny-checks", "licenses,bans"]);
    assert!(!out.status.success(), "{out:?}");
    let errors = stderr(&out);
    assert!(errors.contains("rust-version failed"), "{errors}");
    assert!(errors.contains("`newer`"), "{errors}");
}

#[test]
fn canonicalize_grep_alone_names_the_product_code_that_asks_the_standard_library() {
    let scratch = Scratch::new(CLEAN);
    let source = scratch.0.path().join("crates/demo/src");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("lib.rs"),
        "fn a() {\n    std::fs::canonicalize(\"a\").unwrap();\n}\n",
    )
    .unwrap();
    let out = scratch.xtask(&["canonicalize-grep"]);
    assert!(!out.status.success());
    assert!(stdout(&out).contains("xtask: canonicalize-grep"), "{out:?}");
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(errors.contains("crates/demo/src/lib.rs:2"), "{errors}");
}

#[test]
fn opened_files_alone_names_the_place_that_opens_a_file_itself() {
    let scratch = Scratch::new(CLEAN);
    let source = scratch.0.path().join("crates/pathlamp-fs/src");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("lib.rs"),
        "fn a() {\n    std::fs::read(\"a\").unwrap();\n}\n",
    )
    .unwrap();
    let out = scratch.xtask(&["opened-files"]);
    assert!(stdout(&out).contains("xtask: opened-files"), "{out:?}");
    assert!(!out.status.success(), "{out:?}");
    let errors = stderr(&out);
    assert!(
        errors.contains("crates/pathlamp-fs/src/lib.rs:2"),
        "{errors}"
    );
}

#[test]
fn fmt_alone_fails_on_misformatted_file_without_running_others() {
    let scratch = Scratch::new(MISFORMATTED);
    let out = scratch.xtask(&["fmt"]);
    assert!(!out.status.success());
    let text = stdout(&out);
    assert!(text.contains("xtask: fmt"));
    assert!(!text.contains("xtask: clippy"));
    assert!(!text.contains("xtask: test"));
}

#[test]
fn clippy_alone_fails_on_warning() {
    let scratch = Scratch::new(CLIPPY_WARNING);
    let out = scratch.xtask(&["clippy"]);
    assert!(!out.status.success());
    assert!(stdout(&out).contains("xtask: clippy"));
}

#[test]
fn ci_stops_at_broken_fmt_and_names_it() {
    let scratch = Scratch::new(MISFORMATTED);
    let out = scratch.xtask(&["ci"]);
    assert!(!out.status.success());
    let text = stdout(&out);
    assert!(text.contains("xtask: fmt"));
    assert!(!text.contains("xtask: clippy"));
    assert!(!text.contains("xtask: test"));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("fmt failed"), "{err}");
}

#[test]
fn unknown_sub_command_prints_usage_and_fails() {
    let scratch = Scratch::new(CLEAN);
    let out = scratch.xtask(&["frobnicate"]);
    assert!(!out.status.success());
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(errors.contains("usage"));
    assert!(errors.contains("|rust-version|"), "{errors}");
}

const PASSING_TEST: &str = "#[test]\nfn passes() {\n    assert_eq!(1 + 1, 2);\n}\n";
const FAILING_TEST: &str = "#[test]\nfn fails() {\n    assert_eq!(1 + 1, 3);\n}\n";

#[test]
fn stress_repeats_the_tests_and_passes_when_every_run_passes() {
    let scratch = Scratch::new(&format!("{CLEAN}{PASSING_TEST}"));
    let out = scratch.xtask(&["stress", "--runs", "3", "--packages", "scratch"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(text.contains("xtask: stress"), "{text}");
    assert!(text.contains("3 of 3 runs passed"), "{text}");
}

#[test]
fn stress_fails_and_counts_the_failed_runs() {
    let scratch = Scratch::new(&format!("{CLEAN}{FAILING_TEST}"));
    let out = scratch.xtask(&["stress", "--runs", "2", "--packages", "scratch"]);
    assert!(!out.status.success());
    assert!(stdout(&out).contains("0 of 2 runs passed"), "{out:?}");
}

/// An integration test of the scratch crate, in `tests/<name>.rs`. The
/// lock file `test` asks for (`cargo fetch --locked`) is made too.
fn add_test(scratch: &Scratch, name: &str, body: &str) {
    lock(scratch);
    let dir = scratch.0.path().join("tests");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{name}.rs")), body).unwrap();
}

const WHERE_CARGO_RUNS_IT: &str = "#[test]\nfn runs_where_cargo_would() {\n    \
    let dir = std::path::Path::new(env!(\"CARGO_MANIFEST_DIR\"));\n    \
    assert_eq!(std::env::current_dir().unwrap(), dir);\n    \
    assert_eq!(std::env::var(\"CARGO_MANIFEST_DIR\").unwrap(), dir.to_str().unwrap());\n    \
    assert_eq!(std::env::var(\"CARGO_PKG_NAME\").unwrap(), \"scratch\");\n}\n";

#[test]
fn test_runs_every_executable_where_cargo_would_and_passes() {
    let scratch = Scratch::new(&format!("{CLEAN}{PASSING_TEST}"));
    add_test(&scratch, "where_run", WHERE_CARGO_RUNS_IT);
    add_test(&scratch, "other_budget", PASSING_TEST);
    let out = scratch.xtask(&["test"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    for name in [
        "scratch scratch (lib)",
        "scratch where_run",
        "scratch other_budget",
        "doc tests",
    ] {
        assert!(text.contains(name), "{name}: {text}");
    }
    assert!(text.contains("runs_where_cargo_would ... ok"), "{text}");
}

#[test]
fn a_failing_test_executable_fails_the_step_and_is_listed_at_the_end_with_its_output() {
    let scratch = Scratch::new(&format!("{CLEAN}{PASSING_TEST}"));
    add_test(&scratch, "broken", FAILING_TEST);
    add_test(&scratch, "fine", PASSING_TEST);
    let out = scratch.xtask(&["test"]);
    assert!(!out.status.success(), "{out:?}");
    let text = format!("{}{}", stdout(&out), stderr(&out));
    let summary = text
        .rfind("failed:")
        .map(|at| &text[at..])
        .unwrap_or_else(|| panic!("{text}"));
    assert!(summary.contains("scratch broken"), "{summary}");
    assert!(
        summary.contains("assertion `left == right` failed"),
        "{summary}"
    );
    assert!(!summary.contains("scratch fine"), "{summary}");
}

/// Makes the scratch crate's lock file, as `ci`'s clippy step would.
fn lock(scratch: &Scratch) {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args(["generate-lockfile", "--offline"])
        .current_dir(scratch.0.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

const FAILING_DOC_TEST: &str =
    "/// ```\n/// assert_eq!(1 + 1, 3);\n/// ```\npub fn documented() {}\n";

#[test]
fn a_failing_doc_test_fails_the_step() {
    let scratch = Scratch::new(&format!("{CLEAN}{FAILING_DOC_TEST}"));
    lock(&scratch);
    let out = scratch.xtask(&["test"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(stdout(&out).contains("doc tests"), "{out:?}");
}

const LEAVES_A_FILE: &str = "#[test]\nfn leaves_a_file() {\n    \
    let dir = std::path::PathBuf::from(std::env::var_os(\"TMPDIR\").unwrap());\n    \
    std::fs::write(dir.join(\"left-by-a-test\"), \"x\").unwrap();\n}\n";

#[test]
fn ci_sees_what_a_test_executable_leaves_in_the_temp_directory() {
    let scratch = Scratch::new(CLEAN);
    add_test(&scratch, "litter", LEAVES_A_FILE);
    add_test(&scratch, "other", PASSING_TEST);
    let out = scratch.xtask(&["ci", "--deny-checks", "licenses,bans"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("left-by-a-test"), "{out:?}");
}

/// Adds a script and its expected output to the scratch workspace, plus a
/// stand-in for the `pathlamp` binary so `scripts` skips the build.
fn add_script(scratch: &Scratch, name: &str, body: &str, expected: &str) -> PathBuf {
    let dir = scratch.0.path().join("examples/scripts");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{name}.sh")), body).unwrap();
    fs::write(dir.join(format!("{name}.expected")), expected).unwrap();
    let bin = scratch.0.path().join("bin/pathlamp");
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    fs::write(&bin, "").unwrap();
    bin
}

fn scripts(scratch: &Scratch, bin: &Path, extra: &[&str]) -> Output {
    let mut args = vec!["scripts", "--bin", bin.to_str().unwrap()];
    args.extend(extra);
    scratch.xtask(&args)
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const HELLO: &str = "echo hello\n";

#[test]
fn scripts_pass_when_output_matches_and_no_script_is_pending() {
    let scratch = Scratch::new(CLEAN);
    let bin = add_script(&scratch, "greet", HELLO, "hello\n");
    let out = scripts(&scratch, &bin, &[]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(text.contains("xtask: scripts: greet passed"), "{text}");
    assert!(!text.contains("pending"), "{text}");
}

/// Writes a file into each of the reader's directories, says where they
/// are, and says what it was told of the toolchain and of pathlamp.
const WRITES_EVERYWHERE: &str = r#"
for name in HOME XDG_STATE_HOME XDG_CACHE_HOME XDG_CONFIG_HOME XDG_DATA_HOME XDG_RUNTIME_DIR; do
    mkdir -p "${!name}"
    echo x >"${!name}/written-by-a-script"
    printf '%s\n' "${!name}" >>"$SEEN"
done
echo "${CARGO_HOME#"$READER/"} ${RUSTUP_HOME#"$READER/"}"
echo "${PATHLAMP-unset} ${PATHLAMP_CONFIG-unset}"
"#;

/// The files and directories under `dir`.
fn under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(under(&path));
        }
        found.push(path);
    }
    found
}

#[test]
fn scripts_get_directories_of_their_own_which_are_removed_after() {
    let scratch = Scratch::new(CLEAN);
    let bin = add_script(
        &scratch,
        "writes",
        WRITES_EVERYWHERE,
        ".cargo .rustup\nunset unset\n",
    );
    // A stand-in for the reader's: never the real one.
    let reader = scratch.0.path().join("reader");
    let seen = scratch.0.path().join("seen");
    let dirs = [
        ("HOME", reader.clone()),
        ("XDG_STATE_HOME", reader.join("state")),
        ("XDG_CACHE_HOME", reader.join("cache")),
        ("XDG_CONFIG_HOME", reader.join("config")),
        ("XDG_DATA_HOME", reader.join("data")),
        ("XDG_RUNTIME_DIR", reader.join("runtime")),
    ];
    for (_, dir) in &dirs {
        fs::create_dir_all(dir).unwrap();
    }
    let before = under(&reader);

    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["scripts", "--bin", bin.to_str().unwrap(), "--root"])
        .arg(scratch.0.path())
        .envs(dirs.iter().map(|(name, dir)| (name, dir)))
        .env_remove("CARGO_HOME")
        .env_remove("RUSTUP_HOME")
        .env("PATHLAMP", "--no-query")
        .env("PATHLAMP_CONFIG", reader.join("config.toml"))
        .env("READER", &reader)
        .env("SEEN", &seen)
        .output()
        .unwrap();

    assert!(out.status.success(), "{}{}", stdout(&out), stderr(&out));
    assert_eq!(under(&reader), before);
    let seen = fs::read_to_string(seen).unwrap();
    assert_eq!(seen.lines().count(), dirs.len(), "{seen}");
    for dir in seen.lines() {
        assert!(!Path::new(dir).exists(), "left behind: {dir}");
    }
}

/// A directory that nobody may write in, with a file, cannot be removed:
/// the script passes, and the home left behind is named. (Root may remove
/// it, so the test says nothing when run by root.)
#[cfg(unix)]
#[test]
fn a_home_of_a_script_that_cannot_be_removed_is_said() {
    use std::os::unix::fs::PermissionsExt;

    let scratch = Scratch::new(CLEAN);
    let body = "mkdir \"$HOME/locked\"\n: >\"$HOME/locked/file\"\nchmod 500 \"$HOME/locked\"\n\
                printf '%s' \"$HOME\" >\"$SEEN\"\n";
    let bin = add_script(&scratch, "locks", body, "");
    let seen = scratch.0.path().join("seen");
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["scripts", "--bin", bin.to_str().unwrap(), "--root"])
        .arg(scratch.0.path())
        .env("TMPDIR", scratch.0.path())
        .env("SEEN", &seen)
        .output()
        .unwrap();
    let home = PathBuf::from(fs::read_to_string(seen).unwrap());
    let left = home.exists();
    // So that the scratch directory can be removed.
    if left {
        let locked = home.join("locked");
        fs::set_permissions(locked, fs::Permissions::from_mode(0o700)).unwrap();
    }

    assert!(out.status.success(), "{}{}", stdout(&out), stderr(&out));
    let said = stderr(&out);
    assert_eq!(said.contains(home.to_str().unwrap()), left, "{said}");
}

#[test]
fn scripts_run_with_the_given_binary_first_on_the_path() {
    let scratch = Scratch::new(CLEAN);
    let bin = add_script(
        &scratch,
        "which",
        "basename \"$(command -v pathlamp)\"\n",
        "pathlamp\n",
    );
    let out = scripts(&scratch, &bin, &[]);
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn a_wrong_expected_file_fails_naming_the_script() {
    let scratch = Scratch::new(CLEAN);
    let bin = add_script(&scratch, "greet", HELLO, "goodbye\n");
    add_script(&scratch, "fine", HELLO, "hello\n");
    let out = scripts(&scratch, &bin, &[]);
    assert!(!out.status.success());
    let text = stdout(&out);
    assert!(text.contains("xtask: scripts: greet FAILED"), "{text}");
    assert!(text.contains("xtask: scripts: fine passed"), "{text}");
    assert!(stderr(&out).contains("scripts failed"), "{}", stderr(&out));
}

#[test]
fn ci_fails_at_scripts_when_an_expected_file_is_wrong() {
    let scratch = Scratch::new(CLEAN);
    let bin = add_script(&scratch, "greet", HELLO, "goodbye\n");
    let out = scratch.xtask(&[
        "ci",
        "--deny-checks",
        "licenses,bans",
        "--bin",
        bin.to_str().unwrap(),
    ]);
    assert!(!out.status.success());
    assert!(stdout(&out).contains("greet FAILED"), "{out:?}");
    assert!(stderr(&out).contains("scripts failed"), "{}", stderr(&out));
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn a_hung_script_fails_by_timeout_and_leaves_no_process_behind() {
    let scratch = Scratch::new(CLEAN);
    let pidfile = scratch.0.path().join("child.pid");
    let body = format!("sleep 600 &\necho $! > '{}'\nwait\n", pidfile.display());
    let bin = add_script(&scratch, "hang", &body, "");
    let out = scripts(&scratch, &bin, &["--script-timeout", "1"]);
    assert!(!out.status.success());
    let text = stdout(&out);
    assert!(text.contains("xtask: scripts: hang FAILED"), "{text}");
    assert!(text.contains("timed out"), "{text}");
    let pid = fs::read_to_string(&pidfile).unwrap().trim().to_string();
    let give_up = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while alive(&pid) {
        assert!(std::time::Instant::now() < give_up, "child {pid} survived");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn a_script_that_leaves_a_socket_behind_fails() {
    let scratch = Scratch::new(CLEAN);
    let body = "mkdir -p \"$XDG_RUNTIME_DIR/pathlamp\"\n: > \"$XDG_RUNTIME_DIR/pathlamp/x.sock\"\n";
    let bin = add_script(&scratch, "leaky", body, "");
    let out = scripts(&scratch, &bin, &[]);
    assert!(!out.status.success());
    let text = stdout(&out);
    assert!(text.contains("xtask: scripts: leaky FAILED"), "{text}");
    assert!(text.contains("left behind"), "{text}");
}

#[test]
fn a_failing_script_fails_even_when_its_output_matches() {
    let scratch = Scratch::new(CLEAN);
    let bin = add_script(&scratch, "bad", "echo hello\nexit 3\n", "hello\n");
    let out = scripts(&scratch, &bin, &[]);
    assert!(!out.status.success());
    assert!(stdout(&out).contains("xtask: scripts: bad FAILED"));
}
