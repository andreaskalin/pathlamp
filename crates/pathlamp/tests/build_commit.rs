//! The commit that a release build from the repository says: what the
//! build script asks git (`build_commit.rs`, included here), and the
//! script itself in a tiny crate built by the real cargo.

#[path = "../build_commit.rs"]
mod build_commit;

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use build_commit::{Answer, Build, ask};

const VERSION: &str = "0.1.0";

/// A git repository in a temporary directory, made with a git
/// environment of its own: no user or system configuration, a fixed
/// author and fixed dates.
struct Repo {
    tmp: tempfile::TempDir,
    dir: PathBuf,
}

/// `program` without the git environment of whoever runs the tests.
fn clean(program: &str, home: &Path) -> Command {
    let mut command = Command::new(program);
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
    ] {
        command.env_remove(name);
    }
    command
        .env("GIT_CONFIG_GLOBAL", home.join("gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_AUTHOR_DATE", "2026-01-02T03:04:05Z")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_DATE", "2026-01-02T03:04:05Z");
    command
}

fn git_in(home: &Path, dir: &Path, args: &[&str]) -> String {
    let out = clean("git", home)
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

impl Repo {
    /// A repository on `main` with no commit, holding `crates/pathlamp/`.
    fn unborn() -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-build-commit-")
            .tempdir()
            .unwrap();
        fs::write(tmp.path().join("gitconfig"), "").unwrap();
        let dir = tmp.path().join("repo");
        fs::create_dir_all(dir.join("crates/pathlamp")).unwrap();
        fs::write(dir.join(".gitignore"), "target\n").unwrap();
        let repo = Repo { tmp, dir };
        repo.git(&["init", "-q"]);
        repo.git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
        repo
    }

    /// The same with one commit.
    fn new() -> Self {
        let repo = Repo::unborn();
        repo.commit("base");
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        git_in(self.tmp.path(), &self.dir, args)
    }

    /// Commits a change of a file outside the crate.
    fn commit(&self, subject: &str) {
        fs::write(self.dir.join("notes.txt"), subject).unwrap();
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", subject]);
    }

    fn crate_dir(&self) -> PathBuf {
        self.dir.join("crates/pathlamp")
    }

    /// A linked worktree on a new branch, with a commit of its own.
    fn worktree(&self) -> PathBuf {
        let linked = self.tmp.path().join("linked");
        self.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            linked.to_str().unwrap(),
        ]);
        fs::write(linked.join("side.txt"), "side").unwrap();
        git_in(self.tmp.path(), &linked, &["add", "-A"]);
        git_in(self.tmp.path(), &linked, &["commit", "-q", "-m", "side"]);
        assert!(linked.join(".git").is_file());
        linked
    }
}

fn ask_with(profile: &str, manifest_dir: &Path, version: &str, git: &str) -> Answer {
    ask(&Build {
        profile,
        manifest_dir,
        version,
        git: OsStr::new(git),
    })
}

/// A release build of the crate in `manifest_dir`.
fn release(manifest_dir: &Path) -> Answer {
    ask_with("release", manifest_dir, VERSION, "git")
}

/// `answer` names the `HEAD` of `dir`, in seven characters or more,
/// and watches paths that are there: cargo runs a script again at
/// every build when a path it watches is missing.
#[track_caller]
fn assert_says_head(repo: &Repo, dir: &Path, answer: &Answer) {
    let head = git_in(repo.tmp.path(), dir, &["rev-parse", "HEAD"]);
    let said = answer.commit.as_deref().expect("a commit is said");
    assert!(
        said.len() >= 7 && head.starts_with(said),
        "said {said:?}, HEAD is {head}"
    );
    assert!(!answer.watch.is_empty(), "nothing is watched");
    for path in &answer.watch {
        assert!(path.exists(), "watched and not there: {}", path.display());
    }
}

#[test]
fn a_clone_says_its_commit() {
    let origin = Repo::new();
    let clone = origin.tmp.path().join("clone");
    origin.git(&["clone", "-q", ".", clone.to_str().unwrap()]);
    fs::create_dir_all(clone.join("crates/pathlamp")).unwrap();
    assert_says_head(&origin, &clone, &release(&clone.join("crates/pathlamp")));
}

#[test]
fn a_tree_with_changes_not_committed_says_the_commit_alone() {
    let repo = Repo::new();
    fs::write(repo.dir.join("notes.txt"), "changed").unwrap();
    fs::write(repo.crate_dir().join("new.rs"), "").unwrap();
    assert_says_head(&repo, &repo.dir, &release(&repo.crate_dir()));
}

#[test]
fn a_worktree_says_the_commit_of_its_own_head() {
    let repo = Repo::new();
    let linked = repo.worktree();
    fs::create_dir_all(linked.join("crates/pathlamp")).unwrap();
    assert_says_head(&repo, &linked, &release(&linked.join("crates/pathlamp")));
}

#[test]
fn a_detached_head_says_its_commit() {
    let repo = Repo::new();
    repo.commit("second");
    repo.git(&["checkout", "-q", "--detach", "HEAD~1"]);
    assert_says_head(&repo, &repo.dir, &release(&repo.crate_dir()));
}

#[test]
fn a_branch_that_is_only_in_the_packed_refs_says_its_commit() {
    let repo = Repo::new();
    repo.git(&["pack-refs", "--all"]);
    assert!(!repo.dir.join(".git/refs/heads/main").exists());
    assert_says_head(&repo, &repo.dir, &release(&repo.crate_dir()));
}

#[test]
fn a_tag_of_another_version_does_not_hide_the_commit() {
    let repo = Repo::new();
    repo.git(&["tag", "v0.2.0"]);
    repo.git(&["tag", "v0.1.0-rc1"]);
    repo.git(&["tag", "0.1.0"]);
    assert_says_head(&repo, &repo.dir, &release(&repo.crate_dir()));
}

#[test]
fn the_tag_of_the_version_on_an_earlier_commit_does_not_hide_the_commit() {
    let repo = Repo::new();
    repo.git(&["tag", "v0.1.0"]);
    repo.commit("after the release");
    assert_says_head(&repo, &repo.dir, &release(&repo.crate_dir()));
}

#[test]
fn at_the_tag_of_its_version_it_says_the_version_alone() {
    for tag in [
        &["tag", "v0.1.0"][..],
        &["tag", "-a", "-m", "release", "v0.1.0"][..],
    ] {
        let repo = Repo::new();
        repo.git(tag);
        assert_eq!(release(&repo.crate_dir()).commit, None, "{tag:?}");
        repo.git(&["pack-refs", "--all"]);
        assert_eq!(release(&repo.crate_dir()).commit, None, "{tag:?}, packed");
    }
}

#[test]
fn a_debug_build_says_nothing_and_watches_nothing_of_git() {
    let repo = Repo::new();
    let answer = ask_with("debug", &repo.crate_dir(), VERSION, "git");
    assert_eq!(answer, Answer::default());
}

#[test]
fn a_packaged_crate_says_nothing_even_where_the_crate_is() {
    let repo = Repo::new();
    fs::write(repo.crate_dir().join(".cargo_vcs_info.json"), "{}").unwrap();
    assert_eq!(release(&repo.crate_dir()).commit, None);
}

#[test]
fn a_crate_elsewhere_in_a_repository_says_nothing() {
    let repo = Repo::new();
    for place in [
        ".",
        "pathlamp-0.1.0",
        "vendor/crates/pathlamp",
        "crates/pathlamp-0.1.0",
        "crates/pathlamp/inner",
    ] {
        let dir = repo.dir.join(place);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(release(&dir).commit, None, "{place}");
    }
}

#[test]
fn outside_a_repository_it_says_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("crates/pathlamp");
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(release(&dir).commit, None);
}

#[test]
fn before_the_first_commit_it_says_nothing() {
    let repo = Repo::unborn();
    assert_eq!(release(&repo.crate_dir()).commit, None);
}

#[test]
fn without_git_or_with_a_git_that_fails_it_says_nothing() {
    let repo = Repo::new();
    for git in ["pathlamp-there-is-no-such-git", "false"] {
        let answer = ask_with("release", &repo.crate_dir(), VERSION, git);
        assert_eq!(answer.commit, None, "{git}");
    }
}

/// A crate at `crates/pathlamp/` of a repository, with the real build
/// script and a binary that prints what the script told it, or `-`.
struct Fixture {
    repo: Repo,
}

/// One `cargo build` of the fixture.
struct Built {
    /// What the binary printed.
    said: String,
    /// The build script ran.
    asked: bool,
    /// Something was compiled.
    compiled: bool,
    log: String,
}

impl Fixture {
    fn new() -> Self {
        let repo = Repo::unborn();
        let dir = repo.crate_dir();
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"pathlamp\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
        )
        .unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("src/main.rs"),
            "fn main() {\n    println!(\"{}\", option_env!(\"PATHLAMP_BUILD_COMMIT\").unwrap_or(\"-\"));\n}\n",
        )
        .unwrap();
        let real = Path::new(env!("CARGO_MANIFEST_DIR"));
        for name in ["build.rs", "build_commit.rs"] {
            fs::copy(real.join(name), dir.join(name)).unwrap();
        }
        fs::write(repo.dir.join(".gitignore"), "target\nCargo.lock\n").unwrap();
        repo.commit("base");
        Fixture { repo }
    }

    /// Builds the crate in `dir`, a fixture's crate directory.
    fn build(&self, dir: &Path, profile: &str) -> Built {
        let target = dir.join("target");
        let mut cargo = clean(env!("CARGO"), self.repo.tmp.path());
        cargo
            .current_dir(dir)
            .args(["build", "--offline", "-v", "--color", "never"])
            .env("CARGO_TARGET_DIR", &target)
            .env("CARGO_INCREMENTAL", "0")
            .env_remove("CARGO_BUILD_TARGET")
            .env_remove("PATHLAMP_BUILD_COMMIT");
        if profile == "release" {
            cargo.arg("--release");
        }
        let out = cargo.output().unwrap();
        let log = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{log}");
        let binary = target
            .join(profile)
            .join(format!("pathlamp{}", std::env::consts::EXE_SUFFIX));
        let said = Command::new(binary).output().unwrap();
        Built {
            said: String::from_utf8(said.stdout).unwrap().trim().to_string(),
            asked: log.contains("build-script-build`"),
            compiled: log.contains("Compiling "),
            log,
        }
    }
}

/// Builds in release, builds again with nothing that matters changed,
/// commits in `dir`, and builds again.
#[track_caller]
fn follows_the_commits(fixture: &Fixture, dir: &Path) {
    let home = fixture.repo.tmp.path();
    let crate_dir = dir.join("crates/pathlamp");
    let head = || git_in(home, dir, &["rev-parse", "HEAD"]);
    let says_head = |built: &Built| built.said.len() >= 7 && head().starts_with(&built.said);

    let first = fixture.build(&crate_dir, "release");
    assert!(
        says_head(&first),
        "said {:?}, HEAD is {}",
        first.said,
        head()
    );

    // Neither a file of the repository nor the index is the commit.
    fs::write(dir.join("other.txt"), "not committed").unwrap();
    git_in(home, dir, &["add", "other.txt"]);
    let again = fixture.build(&crate_dir, "release");
    assert!(
        !again.asked && !again.compiled,
        "built again:\n{}",
        again.log
    );
    assert_eq!(again.said, first.said);

    git_in(home, dir, &["commit", "-q", "-m", "more"]);
    let after = fixture.build(&crate_dir, "release");
    assert!(
        after.asked && says_head(&after),
        "said {:?}, HEAD is {}:\n{}",
        after.said,
        head(),
        after.log
    );
    let settled = fixture.build(&crate_dir, "release");
    assert!(
        !settled.asked && !settled.compiled,
        "built again:\n{}",
        settled.log
    );
}

#[test]
fn a_release_build_follows_the_commits_of_the_branch() {
    let fixture = Fixture::new();
    follows_the_commits(&fixture, &fixture.repo.dir);
}

#[test]
fn a_release_build_follows_a_branch_that_was_only_in_the_packed_refs() {
    let fixture = Fixture::new();
    fixture.repo.git(&["pack-refs", "--all"]);
    follows_the_commits(&fixture, &fixture.repo.dir);
}

#[test]
fn a_release_build_in_a_worktree_follows_its_commits() {
    let fixture = Fixture::new();
    let linked = fixture.repo.worktree();
    follows_the_commits(&fixture, &linked);
}

#[test]
fn a_release_build_follows_a_detached_head() {
    let fixture = Fixture::new();
    fixture.repo.commit("second");
    fixture.repo.git(&["checkout", "-q", "--detach"]);
    follows_the_commits(&fixture, &fixture.repo.dir);

    fixture.repo.git(&["reset", "-q", "--hard"]);
    fixture.repo.git(&["checkout", "-q", "HEAD~1"]);
    let back = fixture.build(&fixture.repo.crate_dir(), "release");
    let head = fixture.repo.git(&["rev-parse", "HEAD"]);
    assert!(
        back.said.len() >= 7 && head.starts_with(&back.said),
        "said {:?}, HEAD is {head}:\n{}",
        back.said,
        back.log
    );
}

#[test]
fn a_debug_build_says_nothing_and_a_commit_builds_nothing_again() {
    let fixture = Fixture::new();
    let dir = fixture.repo.crate_dir();
    assert_eq!(fixture.build(&dir, "debug").said, "-");
    fixture.repo.commit("more");
    let after = fixture.build(&dir, "debug");
    assert!(
        !after.asked && !after.compiled,
        "built again:\n{}",
        after.log
    );
    assert_eq!(after.said, "-");
}
