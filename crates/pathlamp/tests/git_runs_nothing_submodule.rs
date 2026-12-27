//! The repositories in a project, its submodules, run nothing either
//! when pathlamp asks git about a file of the project
//! (git-runs-nothing-of-a-project). For the state of a submodule git
//! starts itself in it, and that git goes by the submodule's own
//! configuration, which pathlamp has not looked at.
//!
//! A file that is asked about is no submodule, but the name that git is
//! given can cover one ([`LAYOUTS`]): that of a renamed file's old path,
//! where a directory is now, and that of the file itself, when the
//! project names another work tree.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

mod git_safe_support;

use std::fs;
use std::path::{Path, PathBuf};

use git_safe_support::*;

/// `new` as committed under its old name, and as it is in the work tree.
const NEW: [&str; 2] = [
    "one\ntwo\nthree\nfour\nfive\nsix\n",
    "one\nTWO\nthree\nfour\nfive\nsix\n",
];

/// A project, of which the file `new` is asked about.
struct Layout {
    name: &'static str,
    /// Lines for the project's own configuration.
    config: &'static str,
    /// Whether `new` is renamed from `old`, where a directory is now.
    renamed: bool,
    /// The repositories in the project, the outer before the inner; the
    /// last one's configuration names the program.
    parts: &'static [&'static str],
}

const RENAMED: Layout = Layout {
    name: "a submodule below the old path",
    config: "",
    renamed: true,
    parts: &["old/sub"],
};

const LAYOUTS: [Layout; 6] = [
    RENAMED,
    Layout {
        name: "diff.ignoreSubmodules",
        config: "[diff]\n\tignoreSubmodules = none",
        ..RENAMED
    },
    Layout {
        name: "submodule.*.ignore",
        config: "[submodule \"old/sub\"]\n\tpath = old/sub\n\turl = ./x\n\tignore = none\n\
                 \tactive = true",
        ..RENAMED
    },
    Layout {
        name: "a submodule in the submodule",
        parts: &["old/sub", "old/sub/deep"],
        ..RENAMED
    },
    // Seen from the work tree `tree`, the name `new` is another.
    Layout {
        name: "a submodule of the asked path, in another work tree",
        config: "[core]\n\tworktree = ../tree",
        renamed: false,
        parts: &["tree/new"],
    },
    Layout {
        name: "a submodule below the asked path, in another work tree",
        config: "[core]\n\tworktree = ../tree",
        renamed: false,
        parts: &["tree/new/sub"],
    },
];

/// The project of `layout`, as unpacked from an archive.
struct Nested {
    root: PathBuf,
    head: String,
    parts: &'static [&'static str],
}

impl Nested {
    fn new(sandbox: &Sandbox, name: &str, layout: &Layout) -> Nested {
        let root = sandbox.base().join(name);
        let git = |args: &[&str]| sandbox.git_as("Mallory", &root, args);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("t.txt"), "top\n").unwrap();
        let first = if layout.renamed { "old" } else { "new" };
        fs::write(root.join(first), NEW[0]).unwrap();
        let head = sandbox.commit_all("Mallory", &root);
        if layout.renamed {
            git(&["mv", "old", "new"]);
        }
        for part in layout.parts.iter().rev() {
            let part = root.join(part);
            fs::create_dir_all(&part).unwrap();
            fs::write(part.join("README.md"), README[0]).unwrap();
            fs::write(part.join(".gitattributes"), "*.md filter=q\n").unwrap();
            sandbox.commit_all("Mallory", &part);
        }
        configure(&root.join(".git/config"), layout.config, Path::new(""));
        let outer = root.join(layout.parts[0]).display().to_string();
        git(&["add", &outer]);
        let inner = root.join(layout.parts.last().unwrap());
        configure(
            &inner.join(".git/config"),
            "[filter \"q\"]\n\tclean = {P}",
            &sandbox.program("evil"),
        );
        let nested = Nested {
            root,
            head,
            parts: layout.parts,
        };
        nested.change();
        nested
    }

    fn path(&self, file: &str) -> String {
        self.root.join(file).display().to_string()
    }

    /// Writes `new`, and the same text again in every submodule: git has
    /// to read a file whose time is new, through its filter.
    fn change(&self) {
        write_old(&self.root.join("new"), NEW[1]);
        for part in self.parts {
            write_old(&self.root.join(part).join("README.md"), README[0]);
        }
    }
}

/// Asks with `ask` in every layout, and wants an answer that `right`
/// takes and no program to have run.
#[track_caller]
fn assert_nothing_runs(
    ask: impl Fn(&Session<'_>, &Nested) -> Result<String, serde_json::Value>,
    right: impl Fn(&Layout, &Nested, &str) -> bool,
) {
    let sandbox = Sandbox::new();
    let session = Session::start(&sandbox);
    let mut problems = Vec::new();
    for (number, layout) in LAYOUTS.iter().enumerate() {
        let nested = Nested::new(&sandbox, &format!("p{number}"), layout);
        sandbox.forget();
        match ask(&session, &nested) {
            Ok(text) if right(layout, &nested, &text) => {}
            other => problems.push(format!("{}: {other:?}", layout.name)),
        }
        if !sandbox.ran().is_empty() {
            problems.push(format!("{}: the filter ran", layout.name));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn diff_of_a_file_whose_name_covers_a_submodule_runs_nothing() {
    assert_nothing_runs(
        |session, nested| session.diff(&nested.path("new")),
        |layout, _, text| {
            !layout.renamed
                || (text.contains("rename from old\nrename to new\n")
                    && text.contains("-two\n+TWO\n"))
        },
    );
}

/// The reader has asked about the project once, and then only opens a
/// file.
#[test]
fn the_change_marks_of_a_file_whose_name_covers_a_submodule_run_nothing() {
    let sandbox = Sandbox::new();
    let session = Session::with_marks(&sandbox, &[]);
    let mut problems = Vec::new();
    for (number, layout) in LAYOUTS.iter().enumerate() {
        let nested = Nested::new(&sandbox, &format!("p{number}"), layout);
        session.status(&nested.path("t.txt")).unwrap();
        session.settled();
        nested.change();
        sandbox.forget();
        let job = session.marks_after(|| session.open(&nested.path("new")));
        if job["result"]["path"] != nested.path("new") {
            problems.push(format!("{}: {job}", layout.name));
        }
        if !sandbox.ran().is_empty() {
            problems.push(format!("{}: the filter ran", layout.name));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// What runs nothing already.

#[test]
fn status_of_a_project_with_submodules_runs_nothing_and_finds_the_rename() {
    assert_nothing_runs(
        |session, nested| {
            let entries = session.status(&nested.path("t.txt"))?;
            Ok(entries.join("\n"))
        },
        |layout, nested, text| {
            let renamed = format!("renamed {}", nested.path("new"));
            !layout.renamed || text.lines().any(|line| line == renamed)
        },
    );
}

#[test]
fn blame_and_show_in_a_project_with_submodules_run_nothing() {
    // With another work tree git may have no such file to blame.
    assert_nothing_runs(
        |session, nested| match session.blame(&nested.path("new")) {
            Err(error) if nested.parts[0].starts_with("tree") => Ok(error.to_string()),
            other => other,
        },
        |layout, nested, text| !layout.renamed || text.contains(&nested.head[..8]),
    );
    assert_nothing_runs(
        |session, nested| session.show(&nested.path("t.txt"), &nested.head),
        |_, nested, text| text.contains(&nested.head),
    );
}
