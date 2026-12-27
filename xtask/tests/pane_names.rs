//! What xtask starts does not get the names of the maintainer's own
//! panes: started in a terminal of zellij, tmux or kitty, `ci`, `red`,
//! `stress` and `scripts` take every `ZELLIJ*`, `TMUX*` and `KITTY_*`
//! variable away, so that no test can reach a pane somebody works in.
//!
//! Runs the built xtask binary, with invented names set, against
//! throwaway workspaces whose tests and script write down the names they
//! see. Nothing here starts a multiplexer.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The names set for xtask: those pathlamp reads, others the programs
/// themselves read, and one of each family that nobody has thought of.
const NAMES: [&str; 12] = [
    "ZELLIJ",
    "ZELLIJ_SESSION_NAME",
    "ZELLIJ_PANE_ID",
    "ZELLIJ_SOCKET_DIR",
    "ZELLIJ_OF_THE_FUTURE",
    "TMUX",
    "TMUX_PANE",
    "TMUX_TMPDIR",
    "TMUX_OF_THE_FUTURE",
    "KITTY_LISTEN_ON",
    "KITTY_WINDOW_ID",
    "KITTY_OF_THE_FUTURE",
];

/// What every name is set to: no session, no socket.
const INVENTED: &str = "/nonexistent/no-such-pane";

/// The variable that says where the witnesses write.
const SEEN: &str = "PANE_NAMES_SEEN";

/// The statements of a witness: they write a file named `who` in
/// [`SEEN`], with the names of panes in the environment, one a line. The
/// file is there, and empty, when there is none.
fn witness(who: &str) -> String {
    format!(
        "let names: Vec<String> = std::env::vars_os()\n        \
             .filter_map(|(name, _)| name.into_string().ok())\n        \
             .filter(|n| n.starts_with(\"ZELLIJ\") || n.starts_with(\"TMUX\") || n.starts_with(\"KITTY_\"))\n        \
             .collect();\n    \
         let dir = std::path::PathBuf::from(std::env::var_os(\"{SEEN}\").unwrap());\n    \
         std::fs::write(dir.join(\"{who}\"), names.join(\"\\n\")).unwrap();\n"
    )
}

fn witness_test(who: &str) -> String {
    format!("#[test]\nfn {who}() {{\n    {}}}\n", witness(who))
}

/// A scratch crate, and beside it the directory the witnesses write in.
struct Scratch {
    root: tempfile::TempDir,
    seen: tempfile::TempDir,
}

impl Scratch {
    fn new(lib_rs: &str) -> Scratch {
        let dir = |prefix| tempfile::Builder::new().prefix(prefix).tempdir().unwrap();
        let scratch = Scratch {
            root: dir("xtask-panes-"),
            seen: dir("xtask-panes-seen-"),
        };
        scratch.write(
            "Cargo.toml",
            "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        );
        scratch.write("src/lib.rs", lib_rs);
        scratch
    }

    fn path(&self) -> &Path {
        self.root.path()
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    /// Runs xtask as from a pane, with all of [`NAMES`] set.
    fn xtask(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .arg("--root")
            .arg(self.path())
            .current_dir(self.path())
            .env("CARGO_TARGET_DIR", self.path().join("target"))
            .env(SEEN, self.seen.path())
            .envs(NAMES.map(|name| (name, INVENTED)))
            .output()
            .unwrap()
    }

    /// Fails unless every one of `witnesses` ran and saw no name of a
    /// pane. `out`, xtask's, is for the message.
    fn assert_no_name_reached(&self, witnesses: &[&str], out: &Output) {
        let said: Vec<(&str, Vec<String>)> = witnesses
            .iter()
            .map(|who| {
                let names = fs::read_to_string(self.seen.path().join(who))
                    .unwrap_or_else(|e| panic!("{who} did not run: {e}\n{}", text(out)));
                let mut names: Vec<String> = names.lines().map(str::to_owned).collect();
                names.sort();
                (*who, names)
            })
            .collect();
        let reached: Vec<_> = said.iter().filter(|(_, names)| !names.is_empty()).collect();
        assert!(reached.is_empty(), "names of a pane reached: {reached:#?}");
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// The lock file the `test` step asks for.
fn lock(scratch: &Scratch) {
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["generate-lockfile", "--offline"])
        .current_dir(scratch.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

/// The test step of `ci`: the test programs, which xtask starts itself,
/// and the doc tests, which cargo starts.
#[test]
fn the_tests_and_the_doc_tests_of_ci_get_no_name_of_a_pane() {
    let doc: String = witness("a_doc_test")
        .lines()
        .map(|line| format!("/// {}\n", line.trim()))
        .collect();
    let scratch = Scratch::new(&format!(
        "/// ```\n{doc}/// ```\npub fn documented() {{}}\n\n{}",
        witness_test("a_unit_test")
    ));
    scratch.write("tests/outside.rs", &witness_test("an_integration_test"));
    lock(&scratch);

    let out = scratch.xtask(&["test"]);

    assert!(out.status.success(), "{}", text(&out));
    scratch.assert_no_name_reached(&["a_unit_test", "an_integration_test", "a_doc_test"], &out);
}

#[test]
fn the_tests_of_a_red_commit_get_no_name_of_a_pane() {
    let scratch = Scratch::new("");
    scratch.write(".gitignore", "target\n");
    git(scratch.path(), &["init", "-q"]);
    git(scratch.path(), &["add", "-A"]);
    git(scratch.path(), &["commit", "-q", "-m", "base"]);
    // A red commit has to fail; the witness writes before it does.
    let failing =
        witness_test("a_red_test").replace(".unwrap();\n}", ".unwrap();\n    panic!();\n}");
    assert!(failing.contains("panic!()"), "{failing}");
    scratch.write("src/lib.rs", &failing);
    git(
        scratch.path(),
        &["commit", "-q", "-a", "-m", "red: a witness"],
    );

    let out = scratch.xtask(&["red", "HEAD~1..HEAD"]);

    assert!(out.status.success(), "{}", text(&out));
    scratch.assert_no_name_reached(&["a_red_test"], &out);
}

#[test]
fn the_tests_of_a_stress_run_get_no_name_of_a_pane() {
    let scratch = Scratch::new(&witness_test("a_stressed_test"));

    let out = scratch.xtask(&["stress", "--runs", "1", "--packages", "scratch"]);

    assert!(out.status.success(), "{}", text(&out));
    scratch.assert_no_name_reached(&["a_stressed_test"], &out);
}

#[test]
fn the_example_scripts_get_no_name_of_a_pane() {
    let scratch = Scratch::new("");
    let bin = scratch.write("bin/pathlamp", "");
    scratch.write("examples/scripts/witness.expected", "");
    scratch.write(
        "examples/scripts/witness.sh",
        &format!(
            "env | sed -En 's/^((ZELLIJ|TMUX|KITTY_)[A-Za-z_]*)=.*/\\1/p' > \"${SEEN}/a_script\"\n"
        ),
    );

    let out = scratch.xtask(&["scripts", "--bin", bin.to_str().unwrap()]);

    assert!(out.status.success(), "{}", text(&out));
    scratch.assert_no_name_reached(&["a_script"], &out);
}
