//! What the git tests share: fixture repositories built with the real
//! `git` program in a temporary directory of their own, isolated from
//! the reader's git configuration (`GIT_CONFIG_GLOBAL=/dev/null`,
//! `GIT_CONFIG_NOSYSTEM=1`) and from any repository the tests run in
//! (`GIT_DIR` and its kin removed), with a fixed identity and fixed
//! dates, so that every commit id is the same on every machine.
//!
//! Only the standard library: the binary's tests include this file too
//! (`#[path]`).

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

/// The variables of the environment that would point git at another
/// repository or configuration than the fixture's.
const REMOVED: [&str; 9] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_CEILING_DIRECTORIES",
    "XDG_CONFIG_HOME",
];

/// Removes from `command`'s environment what would point a git it runs
/// at another repository, or at a configuration other than `HOME`'s:
/// `GIT_DIR` and its kin, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL`.
pub fn clear_git_variables(command: &mut Command) -> &mut Command {
    for name in REMOVED {
        command.env_remove(name);
    }
    command.env_remove("GIT_CONFIG_GLOBAL")
}

/// `git` with no configuration but its own, the fixture identity, and
/// nothing of the environment that would point it elsewhere.
pub fn git_command() -> Command {
    let mut command = Command::new("git");
    clear_git_variables(&mut command);
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Alice")
        .env("GIT_AUTHOR_EMAIL", "alice@example.com")
        .env("GIT_COMMITTER_NAME", "Alice")
        .env("GIT_COMMITTER_EMAIL", "alice@example.com")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C");
    command
}

/// A fresh directory of its own in the temp directory, created and
/// canonical; `name` is part of its name.
pub fn fresh_dir(name: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-git-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::canonicalize(dir).unwrap()
}

/// A git repository in a directory of its own (the work tree is
/// `<dir>/repo`), removed on drop. Commits get the dates
/// 1700000000, 1700000100, ... seconds, UTC, in order.
pub struct Repo {
    dir: PathBuf,
    commits: u32,
}

impl Repo {
    /// An empty repository on branch `main`.
    pub fn new(name: &str) -> Repo {
        let dir = fresh_dir(name);
        fs::create_dir_all(dir.join("repo")).unwrap();
        let repo = Repo { dir, commits: 0 };
        repo.git(&["init", "-q", "-b", "main", "."]);
        repo
    }

    /// The directory that holds the work tree and nothing else of the
    /// repository: a test may put more beside it (a home, a `bin`).
    pub fn base(&self) -> &Path {
        &self.dir
    }

    /// The work tree.
    pub fn root(&self) -> PathBuf {
        self.dir.join("repo")
    }

    /// The absolute path of `relative` in the work tree.
    pub fn path(&self, relative: &str) -> String {
        self.root().join(relative).display().to_string()
    }

    /// Writes `bytes` to `relative` in the work tree.
    pub fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.root().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// Runs git in the work tree, which must succeed; its stdout.
    pub fn git_bytes(&self, args: &[&str]) -> Vec<u8> {
        let date = format!("{} +0000", 1_700_000_000 + 100 * u64::from(self.commits));
        let output = git_command()
            .arg("-C")
            .arg(self.root())
            .args(args)
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .output()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    /// Runs git in the work tree, which must succeed; its stdout as
    /// text, without the final newline.
    pub fn git(&self, args: &[&str]) -> String {
        let stdout = self.git_bytes(args);
        String::from_utf8_lossy(&stdout)
            .trim_end_matches('\n')
            .to_owned()
    }

    /// Commits everything in the work tree with `message`, at the next
    /// date; the new commit's full id.
    pub fn commit(&mut self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        self.commits += 1;
        self.head()
    }

    /// The full id of `HEAD`.
    pub fn head(&self) -> String {
        self.rev_parse("HEAD")
    }

    /// The full id `rev` names.
    pub fn rev_parse(&self, rev: &str) -> String {
        self.git(&["rev-parse", "--verify", "--end-of-options", rev])
    }

    /// What `git show --format=raw --no-color <id>` prints in this
    /// repository, with no configuration: what a `git.show` document's
    /// text is expected to be.
    pub fn show(&self, id: &str) -> Vec<u8> {
        self.git_bytes(&["show", "--format=raw", "--no-color", id])
    }

    /// The full id of the commit `git blame` gives for `line` (1-based)
    /// of `file`.
    pub fn blame_line(&self, file: &str, line: usize) -> String {
        let range = format!("{line},{line}");
        let porcelain = self.git(&["blame", "--porcelain", "-L", &range, "--", file]);
        porcelain
            .split(' ')
            .next()
            .expect("a header line")
            .to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The text of `escape.txt` in [`Fixture::escape`]: a raw ESC byte
/// starts an SGR sequence on its only line.
pub const ESCAPE_LINE: &[u8] = b"red \x1b[31mALERT\x1b[0m done\n";

/// The fixture repository and the ids of its commits, oldest first:
///
/// * `root`: "Add notes", adds `notes.txt` (`one`, `two`); no parent.
/// * `second`: "Change two to three", whose diff has `-two` and
///   `+three`; parent `root`.
/// * `side`: "Side change" on branch `side`, adds `side.txt`; parent
///   `second`.
/// * `main_change`: "Main change" on `main`, adds the line `four` to
///   `notes.txt`; parent `second`.
/// * `merge`: "Merge side", a merge of `side` into `main`; parents
///   `main_change` and `side`, in that order.
/// * `escape`: "Add escape", adds `escape.txt` with [`ESCAPE_LINE`],
///   so that its diff has a raw ESC byte; parent `merge`. `HEAD`.
pub struct Fixture {
    pub repo: Repo,
    pub root: String,
    pub second: String,
    pub side: String,
    pub main_change: String,
    pub merge: String,
    pub escape: String,
}

impl Fixture {
    pub fn new(name: &str) -> Fixture {
        let mut repo = Repo::new(name);
        repo.write("notes.txt", b"one\ntwo\n");
        let root = repo.commit("Add notes");
        repo.write("notes.txt", b"one\nthree\n");
        let second = repo.commit("Change two to three");
        repo.git(&["checkout", "-q", "-b", "side"]);
        repo.write("side.txt", b"side\n");
        let side = repo.commit("Side change");
        repo.git(&["checkout", "-q", "main"]);
        repo.write("notes.txt", b"one\nthree\nfour\n");
        let main_change = repo.commit("Main change");
        repo.git(&["merge", "-q", "--no-ff", "side", "-m", "Merge side"]);
        repo.commits += 1;
        let merge = repo.head();
        repo.write("escape.txt", ESCAPE_LINE);
        let escape = repo.commit("Add escape");
        Fixture {
            repo,
            root,
            second,
            side,
            main_change,
            merge,
            escape,
        }
    }
}
