//! `git.diff` and the change marks of a renamed file show that file
//! only, as a black box: a `pathlamp` session asked over its socket, with
//! a home and a reader's git configuration of its own.
//!
//! git is asked about the old path beside the new one, so that it finds
//! the rename, and takes each path for everything below it too.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

mod git_safe_support;

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use git_safe_support::*;
use serde_json::{Value, json};

/// The renamed file as committed, long enough for git to find it again
/// with its second line changed, and as it is in the work tree.
const COMMITTED: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\n";
const CHANGED: &str = "one\nTWO\nthree\nfour\nfive\nsix\nseven\neight\n";

/// The text of every file that is not the asked one.
const OTHER: &str = "another file's line\n";

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

/// A repository `name` of the sandbox with `files` committed.
fn repository(sandbox: &Sandbox, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = sandbox.base().join(name);
    fs::create_dir_all(&root).unwrap();
    for (file, content) in files {
        write(&root.join(file), content);
    }
    sandbox.commit_all("Alice", &root);
    root
}

/// `git mv from to` in `root`, and the second line of `to` changed.
fn rename(sandbox: &Sandbox, root: &Path, from: &str, to: &str) {
    fs::create_dir_all(root.join(to).parent().unwrap()).unwrap();
    sandbox.git(root, &["mv", from, to]);
    write(&root.join(to), CHANGED);
}

/// A repository with `old` renamed to `new` and changed there.
fn renamed(sandbox: &Sandbox, name: &str) -> PathBuf {
    let root = repository(sandbox, name, &[("old", COMMITTED)]);
    rename(sandbox, &root, "old", "new");
    root
}

/// Writes `files` below `root` and stages them.
fn stage(sandbox: &Sandbox, root: &Path, files: &[&[u8]]) {
    for file in files {
        let path = root.join(OsStr::from_bytes(file));
        // macOS refuses a name that is not UTF-8.
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        if fs::write(path, OTHER).is_err() {
            assert!(std::str::from_utf8(file).is_err(), "{file:?}");
        }
    }
    sandbox.git(root, &["add", "-A"]);
}

/// The diff of one file: one section, and no line of another file.
#[track_caller]
fn assert_one_file(diff: &str) {
    let sections = diff.lines().filter(|l| l.starts_with("diff ")).count();
    assert_eq!(sections, 1, "{diff}");
    assert!(!diff.contains("another file's line"), "{diff}");
    assert!(!diff.contains("Subproject"), "{diff}");
}

/// The diff of `new`, renamed from `from` with its second line changed.
#[track_caller]
fn assert_renamed(diff: &str, from: &str, to: &str) {
    assert_one_file(diff);
    for line in [
        format!("rename from {from}"),
        format!("rename to {to}"),
        "-two".to_owned(),
        "+TWO".to_owned(),
    ] {
        assert!(diff.lines().any(|l| l == line), "no {line:?} in {diff}");
    }
}

#[track_caller]
fn diff(session: &Session<'_>, path: &Path) -> String {
    session.diff(&text(path)).unwrap()
}

/// The change marks of the file `path`, in a session that has them.
fn marks(session: &Session<'_>, path: &Path) -> Value {
    let job = session.marks_after(|| {
        session.status(&text(path)).unwrap();
    });
    assert_eq!(job["result"]["path"], text(path), "{job}");
    job["result"]["marks"].clone()
}

/// Untracked files are no part of a diff against `HEAD`.
#[test]
fn ordinary_files_in_a_directory_of_the_old_name_are_not_shown() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = renamed(&sandbox, "r");
    write(&root.join("old/a"), OTHER);
    write(&root.join("old/deeper/b"), OTHER);
    assert_renamed(&diff(&session, &root.join("new")), "old", "new");
}

#[test]
fn staged_files_in_a_directory_of_the_old_name_are_not_shown() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = renamed(&sandbox, "r");
    stage(
        &sandbox,
        &root,
        &[b"old/a", b"old/deeper/b", b"old/new", b"old/x new"],
    );
    write(&root.join("old/a"), "another file's line\nand more\n");
    assert_renamed(&diff(&session, &root.join("new")), "old", "new");
}

#[test]
fn a_submodule_in_a_directory_of_the_old_name_is_not_shown() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = renamed(&sandbox, "r");
    repository(&sandbox, "r/old/sub", &[("f", OTHER)]);
    sandbox.git(&root, &["add", "old/sub"]);
    assert_renamed(&diff(&session, &root.join("new")), "old", "new");
}

#[test]
fn the_marks_are_those_of_the_file_s_own_changes() {
    let sandbox = Sandbox::new();
    let session = Session::with_marks(&sandbox, &[]);
    let root = renamed(&sandbox, "r");
    stage(&sandbox, &root, &[b"old/a"]);
    assert_eq!(marks(&session, &root.join("new")), second_line_changed());
}

/// git writes some names between quotes, with escapes, and a name with a
/// space makes the line that starts a file's part ambiguous.
#[test]
fn names_that_git_quotes_or_that_hold_blanks_are_told_apart() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let names = [
        "a b",
        "q\"uote",
        "ta\tb",
        "back\\slash",
        "sp ace ",
        "b\u{e4}r",
    ];
    for (number, name) in names.iter().enumerate() {
        let root = repository(&sandbox, &format!("r{number}"), &[("old", COMMITTED)]);
        rename(&sandbox, &root, "old", name);
        stage(
            &sandbox,
            &root,
            &[
                format!("old/{name}").as_bytes(),
                b"old/q\"uote",
                b"old/ta\tb",
                b"old/a b",
                b"old/no\xfftext",
                b"old/line\nbreak",
            ],
        );
        let diff = diff(&session, &root.join(name));
        assert_one_file(&diff);
        assert!(diff.contains("+TWO"), "{name:?}: {diff}");
    }
}

/// The reader's settings say what git puts before a name, and how it
/// writes one. A file below the old directory that ends as the asked file
/// is named is another one with each of them.
#[test]
fn the_reader_s_prefixes_and_quoting_make_no_difference() {
    let settings = [
        "[diff]\n\tnoprefix = true\n",
        "[diff]\n\tmnemonicPrefix = true\n",
        "[diff]\n\tsrcPrefix = old/\n\tdstPrefix = old/\n",
        "[core]\n\tquotePath = true\n",
    ];
    for setting in settings {
        let sandbox = Sandbox::new();
        fs::write(sandbox.reader_config(), setting).unwrap();
        let session = Session::start(&sandbox);
        for name in ["new", "b\u{e4}r"] {
            let root = repository(&sandbox, &format!("r-{name}"), &[("old", COMMITTED)]);
            rename(&sandbox, &root, "old", name);
            stage(
                &sandbox,
                &root,
                &[format!("old/{name}").as_bytes(), b"old/a"],
            );
            let diff = diff(&session, &root.join(name));
            assert_one_file(&diff);
            assert!(diff.contains("+TWO"), "{setting}: {diff}");
        }
    }
}

#[test]
fn a_rename_across_directories_shows_that_file_only() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("one/old", COMMITTED)]);
    rename(&sandbox, &root, "one/old", "two/new");
    stage(&sandbox, &root, &[b"one/old/a", b"one/old/two/new"]);
    assert_renamed(&diff(&session, &root.join("two/new")), "one/old", "two/new");
}

/// `diff.relative` would have git name the files from the directory it
/// is asked in, and leave out those above it.
#[test]
fn a_reader_s_diff_relative_does_not_hide_the_rename() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.reader_config(), "[diff]\n\trelative = true\n").unwrap();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("one/old", COMMITTED)]);
    rename(&sandbox, &root, "one/old", "two/new");
    assert_renamed(&diff(&session, &root.join("two/new")), "one/old", "two/new");
}

#[test]
fn a_rename_and_a_change_of_the_mode_only_shows_that_file_only() {
    let sandbox = Sandbox::new();
    let session = Session::with_marks(&sandbox, &[]);
    let root = repository(&sandbox, "r", &[("old", COMMITTED)]);
    sandbox.git(&root, &["mv", "old", "new"]);
    fs::set_permissions(root.join("new"), fs::Permissions::from_mode(0o755)).unwrap();
    stage(&sandbox, &root, &[b"old/a"]);
    let diff = diff(&session, &root.join("new"));
    assert_one_file(&diff);
    for line in ["old mode 100644", "new mode 100755", "rename to new"] {
        assert!(diff.lines().any(|l| l == line), "no {line:?} in {diff}");
    }
    assert_eq!(marks(&session, &root.join("new")), json!([]));
}

/// The new path covers others too, when the commit has a directory of
/// its name.
#[test]
fn a_file_where_the_commit_has_a_directory_shows_that_file_only() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("old", COMMITTED), ("new/a", OTHER)]);
    sandbox.git(&root, &["rm", "-q", "-r", "new"]);
    rename(&sandbox, &root, "old", "new");
    assert_renamed(&diff(&session, &root.join("new")), "old", "new");

    // Without a rename.
    let root = repository(&sandbox, "s", &[("new/a", OTHER)]);
    sandbox.git(&root, &["rm", "-q", "-r", "new"]);
    write(&root.join("new"), "mine\n");
    stage(&sandbox, &root, &[]);
    let diff = diff(&session, &root.join("new"));
    assert_one_file(&diff);
    assert!(diff.lines().any(|l| l == "+mine"), "{diff}");
}

/// The answer for a file renamed and then removed has the old name only:
/// its removed lines are the file's.
#[test]
fn a_file_renamed_and_then_removed_shows_the_removed_lines() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = renamed(&sandbox, "r");
    stage(&sandbox, &root, &[b"old/a"]);
    fs::remove_file(root.join("new")).unwrap();
    let diff = diff(&session, &root.join("new"));
    assert_one_file(&diff);
    for line in ["deleted file mode 100644", "-one", "-eight"] {
        assert!(diff.lines().any(|l| l == line), "no {line:?} in {diff}");
    }
}

/// Another file at the old name is not shown as the asked one.
#[test]
fn when_nothing_of_the_answer_is_the_file_s_it_is_as_unchanged() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = renamed(&sandbox, "r");
    fs::remove_file(root.join("new")).unwrap();
    write(&root.join("old"), OTHER);
    stage(&sandbox, &root, &[]);
    // git pairs nothing with the new name, and the old one is there again.
    write(&root.join("new"), COMMITTED);
    sandbox.git(&root, &["add", "new"]);
    fs::remove_file(root.join("new")).unwrap();
    assert_eq!(diff(&session, &root.join("new")), "no changes\n");
}

/// Both prefixes end in the old name, so that the asked file's line reads
/// as that of a file below it.
#[test]
fn prefixes_that_end_in_the_old_name_do_not_lose_the_file_s_change() {
    let sandbox = Sandbox::new();
    let config = "[diff]\n\tsrcPrefix = old/\n\tdstPrefix = old/\n";
    fs::write(sandbox.reader_config(), config).unwrap();
    let session = Session::start(&sandbox);
    let root = renamed(&sandbox, "r");
    stage(&sandbox, &root, &[b"old/new"]);
    write(&root.join("new"), "all\nother\n");
    let diff = diff(&session, &root.join("new"));
    assert_one_file(&diff);
    assert!(diff.lines().any(|l| l == "+all"), "{diff}");
}

/// Long names with many blanks, which git writes as they are. The limit
/// is far above what an answer takes whose cost grows with its size.
#[test]
fn long_names_with_blanks_do_not_hold_the_answer_up() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = renamed(&sandbox, "r");
    let part = format!("a{}a", " ".repeat(240));
    // macOS takes no path of more than 1024 bytes.
    let levels = if cfg!(target_os = "macos") { 3 } else { 8 };
    let deep = vec![part.as_str(); levels].join("/");
    let files: Vec<String> = (0..20).map(|n| format!("old/{deep}/{n}")).collect();
    let files: Vec<&[u8]> = files.iter().map(String::as_bytes).collect();
    stage(&sandbox, &root, &files);
    let path = format!("path={}", text(&root.join("new")));
    let handle = session.ctl(&["git.diff", &path]).unwrap();
    let job = format!("job={}", handle["job"].as_str().unwrap());
    let started = Instant::now();
    let result = loop {
        let status = session.ctl(&["job.status", &job]).unwrap();
        if status["state"] != "running" {
            break status["result"].clone();
        }
        assert!(started.elapsed() < Duration::from_secs(60), "still running");
        std::thread::sleep(Duration::from_millis(50));
    };
    let shown = result["path"].as_str().unwrap();
    let shown = session
        .ctl(&["doc.text", &format!("path={shown}")])
        .unwrap();
    assert_renamed(shown["text"].as_str().unwrap(), "old", "new");
}

/// The repository's `.git` is below the top of its work tree: git's names
/// are from that top, not from the directory that holds `.git`, so the
/// file asked about is `inner/new` and not `new`.
#[test]
fn a_repository_below_its_work_tree_shows_that_file_only() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let top = sandbox.base().join("w");
    let inner = top.join("inner");
    write(&inner.join("old"), COMMITTED);
    write(&top.join("new/a"), "a line\n");
    sandbox.git(&inner, &["init", "-q", "-b", "main"]);
    sandbox.git(&inner, &["config", "core.worktree", "../.."]);
    sandbox.git(&top.join("inner"), &["add", "-A", ":/"]);
    sandbox.git(&inner, &["commit", "-q", "-m", "All of it"]);
    write(&top.join("new/a"), OTHER);
    // A plain change first.
    write(&inner.join("old"), CHANGED);
    let plain = diff(&session, &inner.join("old"));
    assert_one_file(&plain);
    assert!(plain.contains("+TWO"), "{plain}");
    sandbox.git(&inner, &["mv", "old", "new"]);
    assert_renamed(
        &diff(&session, &inner.join("new")),
        "inner/old",
        "inner/new",
    );
}

#[test]
fn a_linked_work_tree_shows_that_file_only() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let main = repository(&sandbox, "r", &[("old", COMMITTED)]);
    let linked = sandbox.base().join("linked");
    sandbox.git(
        &main,
        &["worktree", "add", "-q", "-b", "side", &text(&linked)],
    );
    rename(&sandbox, &linked, "old", "new");
    stage(&sandbox, &linked, &[b"old/a"]);
    assert_renamed(&diff(&session, &linked.join("new")), "old", "new");
}

#[test]
fn a_document_opened_through_a_symbolic_link_shows_that_file_only() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("below/old", COMMITTED)]);
    rename(&sandbox, &root, "below/old", "below/new");
    stage(&sandbox, &root, &[b"below/old/a"]);
    symlink(root.join("below"), sandbox.base().join("link")).unwrap();
    assert_renamed(
        &diff(&session, &sandbox.base().join("link/new")),
        "below/old",
        "below/new",
    );
}

/// A rename without a directory of the old name, a plain change, a new
/// file, a deleted one and a merge conflict.
#[test]
fn what_has_no_other_file_in_the_answer_is_shown_as_before() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = renamed(&sandbox, "r");
    assert_renamed(&diff(&session, &root.join("new")), "old", "new");

    let root = repository(&sandbox, "s", &[("f", COMMITTED), ("gone", "gone\n")]);
    write(&root.join("f"), CHANGED);
    write(&root.join("added"), "added\n");
    sandbox.git(&root, &["add", "added"]);
    fs::remove_file(root.join("gone")).unwrap();
    for (file, line) in [("f", "+TWO"), ("added", "+added"), ("gone", "-gone")] {
        let diff = diff(&session, &root.join(file));
        assert_one_file(&diff);
        assert!(diff.lines().any(|l| l == line), "{file}: {diff}");
    }

    let root = repository(&sandbox, "m", &[("f", "base\n")]);
    sandbox.git(&root, &["checkout", "-q", "-b", "side"]);
    write(&root.join("f"), "theirs\n");
    sandbox.commit_all("Alice", &root);
    sandbox.git(&root, &["checkout", "-q", "main"]);
    write(&root.join("f"), "ours\n");
    sandbox.commit_all("Alice", &root);
    let merged = std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["merge", "-q", "side"])
        .env("HOME", sandbox.base().join("home"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_COMMITTER_NAME", "Alice")
        .env("GIT_COMMITTER_EMAIL", "alice@example.com")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .unwrap();
    assert!(!merged.status.success(), "{merged:?}");
    let diff = diff(&session, &root.join("f"));
    for line in ["+<<<<<<< HEAD", "+theirs", "+>>>>>>> side"] {
        assert!(diff.lines().any(|l| l == line), "no {line:?} in {diff}");
    }
}

/// `old` is now a directory that holds the renamed file itself.
#[test]
fn a_rename_to_below_the_old_name_shows_that_file_only() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("old", COMMITTED)]);
    sandbox.git(&root, &["mv", "old", "kept"]);
    fs::create_dir(root.join("old")).unwrap();
    sandbox.git(&root, &["mv", "kept", "old/new"]);
    write(&root.join("old/new"), CHANGED);
    stage(&sandbox, &root, &[b"old/a"]);
    assert_renamed(&diff(&session, &root.join("old/new")), "old", "old/new");
}

/// git's status pairs the old name with the asked file, from what is
/// staged; its diff, which looks at the work tree, with another one.
#[test]
fn a_file_that_the_diff_pairs_with_the_old_name_is_not_shown_as_the_asked_one() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("old", COMMITTED)]);
    sandbox.git(&root, &["mv", "old", "new"]);
    write(&root.join("old/x"), "staged so\n");
    stage(&sandbox, &root, &[]);
    write(&root.join("old/x"), COMMITTED);
    write(&root.join("new"), "all\nof it\nis mine\n");
    let diff = diff(&session, &root.join("new"));
    assert_one_file(&diff);
    assert!(diff.lines().any(|l| l == "+is mine"), "{diff}");
    assert!(!diff.contains("old/x"), "{diff}");
}

/// The asked file's name ends as another one's: `d/old/a` and `old/a`.
#[test]
fn a_file_whose_name_ends_as_another_s_shows_that_file_only() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("old", COMMITTED)]);
    fs::create_dir_all(root.join("d/old")).unwrap();
    rename(&sandbox, &root, "old", "d/old/a");
    stage(&sandbox, &root, &[b"old/a"]);
    assert_renamed(&diff(&session, &root.join("d/old/a")), "old", "d/old/a");
}

/// A file of a type that changed is shown as removed and added: here a
/// link that is now a file. git names it once and shows it in two parts.
#[test]
fn a_change_of_the_type_is_shown_whole() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = sandbox.base().join("r");
    write(&root.join("g"), "g\n");
    symlink("g", root.join("f")).unwrap();
    sandbox.commit_all("Alice", &root);
    fs::remove_file(root.join("f")).unwrap();
    write(&root.join("f"), "a file now\n");
    let shown = diff(&session, &root.join("f"));
    for line in ["deleted file mode 120000", "-g", "+a file now"] {
        assert!(shown.lines().any(|l| l == line), "no {line:?} in {shown}");
    }
}

#[test]
fn a_file_outside_the_work_tree_that_the_repository_names_is_as_unchanged() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("f", COMMITTED)]);
    write(&sandbox.base().join("tree/f"), CHANGED);
    sandbox.git(&root, &["config", "core.worktree", "../../tree"]);
    write(&root.join("f"), "mine\n");
    assert_eq!(diff(&session, &root.join("f")), "no changes\n");
}

/// The result of `git.diff` of `path`.
fn result(session: &Session<'_>, path: &Path) -> Value {
    let path = format!("path={}", text(path));
    session.ctl(&["git.diff", &path, "--wait"]).unwrap()
}

#[test]
fn the_old_path_is_where_the_file_was_also_through_a_link() {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let root = repository(&sandbox, "r", &[("below/old", COMMITTED)]);
    rename(&sandbox, &root, "below/old", "below/new");
    let was = text(&root.join("below/old"));
    let written = result(&session, &root.join("below/new"));
    assert_eq!(written["old_path"], was, "{written}");
    symlink(root.join("below"), sandbox.base().join("link")).unwrap();
    let linked = result(&session, &sandbox.base().join("link/new"));
    assert_eq!(linked["old_path"], was, "{linked}");
}
