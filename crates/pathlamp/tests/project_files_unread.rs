//! An ignore file or an `.editorconfig` that is there and may not be read is named as left
//! out, with the reason: what it says does not hold. What does not exist, and
//! what cannot be known to, is as no file. Story
//! tags-and-ignores-in-bounds.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use project_files_common::{Behind, Project};
use serde_json::json;

const COMMANDS: [&[&str]; 4] = [
    &["run", "--wait", "search.tree", "pattern=main"],
    &["run", "--wait", "search.files", "pattern="],
    &["run", "--wait", "sym.index"],
    &["run", "--wait", "fs.list", "path=.", "ignore=true"],
];

/// The file or directory at the path has other permissions until dropped,
/// so that the project can be removed.
struct Mode(PathBuf, Permissions);

impl Mode {
    fn of(path: PathBuf, mode: u32) -> Mode {
        let before = fs::metadata(&path).unwrap().permissions();
        fs::set_permissions(&path, Permissions::from_mode(mode)).unwrap();
        Mode(path, before)
    }
}

impl Drop for Mode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, self.1.clone());
    }
}

/// Whether permissions hold for this user, which they do not for root.
fn permissions_hold(unreadable: &Path) -> bool {
    let hold = fs::File::open(unreadable).is_err();
    if !hold {
        eprintln!("skipped: this user may read everything");
    }
    hold
}

/// A project with `a.rs`, `sub/b.rs`, and no ignore file.
fn project() -> Project {
    let project = Project::new();
    project.write("project/a.rs", "fn main() {}\n");
    project.write("project/sub/b.rs", "fn main() {}\n");
    project
}

#[test]
fn an_ignore_file_that_may_not_be_read_is_named_with_the_reason() {
    for file in [
        ".gitignore",
        "project/.gitignore",
        "project/.ignore",
        "project/.git/info/exclude",
    ] {
        let project = project();
        project.write(file, "a.rs\n");
        let path = project.up.join(file);
        let _mode = Mode::of(path.clone(), 0o000);
        if !permissions_hold(&path) {
            return;
        }
        for args in COMMANDS {
            let ended = project.pathlamp(args, "");
            assert!(ended.result().is_object(), "{args:?}");
            ended.assert_names_once(&path);
            let said = ended.stderr.to_lowercase();
            assert!(said.contains("permission"), "{file}, {args:?}: {said}");
        }
    }
}

const RENDER: [&str; 2] = ["render", "a.rs"];

#[test]
fn an_editorconfig_that_may_not_be_read_is_named_with_the_reason() {
    let project = project();
    project.write("project/a.rs", "\tx\n");
    project.write(".editorconfig", "[*]\ntab_width = 3\n");
    project.write("project/.editorconfig", "[*]\ntab_width = 7\n");
    let path = project.root.join(".editorconfig");
    let _mode = Mode::of(path.clone(), 0o000);
    if !permissions_hold(&path) {
        return;
    }
    let ended = project.pathlamp(&RENDER, "");
    // The width that the next file up gives.
    assert_eq!(ended.stdout, "   x\n", "{}", ended.stderr);
    ended.assert_names_once(&path);
    let said = ended.stderr.to_lowercase();
    assert!(said.contains("permission"), "{said}");
}

#[test]
fn guard_an_editorconfig_that_does_not_exist_is_silent() {
    let ended = project().pathlamp(&RENDER, "");
    assert_eq!(ended.code, Some(0), "{}", ended.stderr);
    assert_eq!(ended.stderr, "");
}

/// `args` answer and say nothing.
#[track_caller]
fn silent(project: &Project, args: &[&str]) {
    let ended = project.pathlamp(args, "");
    assert!(ended.result().is_object(), "{args:?}");
    assert_eq!(ended.stderr, "", "{args:?}");
}

#[test]
fn guard_ignore_files_that_do_not_exist_are_silent() {
    let project = project();
    for args in COMMANDS {
        silent(&project, args);
    }
}

/// The names in it are seen, but not whether an ignore file is there.
#[test]
fn guard_a_directory_that_cannot_be_looked_into_is_silent() {
    let project = project();
    for (dir, mode) in [("sub", 0o444), ("sub", 0o000), (".git", 0o000)] {
        let _mode = Mode::of(project.root.join(dir), mode);
        if !permissions_hold(&project.root.join(dir).join("b.rs")) {
            return;
        }
        for args in COMMANDS {
            silent(&project, args);
        }
    }
}

/// As in a worktree or a submodule: there is no `.git/info`.
#[test]
fn guard_a_git_file_is_silent() {
    let project = project();
    fs::remove_dir_all(project.root.join(".git")).unwrap();
    project.write("project/.git", "gitdir: /nowhere\n");
    for args in COMMANDS {
        silent(&project, args);
    }
}

fn definition(project: &Project) -> String {
    let ask = ("sym.definition", json!({"name": "main"}));
    let (_, ended) = project.batch(&[ask.clone(), ask]);
    ended.stderr
}

#[test]
fn a_tags_file_that_may_not_be_read_is_named_with_the_reason() {
    let project = project();
    project.write("project/tags", "main\ta.rs\t1;\"\tf\n");
    let path = project.root.join("tags");
    let _mode = Mode::of(path.clone(), 0o000);
    if !permissions_hold(&path) {
        return;
    }
    let said = definition(&project);
    let named: Vec<&str> = said
        .lines()
        .filter(|line| line.contains(path.to_str().unwrap()))
        .collect();
    assert_eq!(named.len(), 1, "{said:?}");
    assert!(named[0].to_lowercase().contains("permission"), "{said}");
}

#[test]
fn guard_a_tags_file_that_is_none_is_silent() {
    assert_eq!(definition(&project()), "");
    for &behind in Behind::NOTHING {
        let mut project = project();
        project.put("project/tags", behind);
        assert_eq!(definition(&project), "", "{behind:?}");
    }
}
