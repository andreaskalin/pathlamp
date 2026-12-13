//! `resolve` on real files in a temporary project.

use std::fs;
use std::path::{Path, PathBuf};

use pathlamp_fs::{LinePos, resolve};

/// A project with a `.git` directory, `docs/README.md`, `docs/architecture.md`,
/// `src/main.rs` and `a b.md`, plus a sibling directory outside it.
struct Project {
    _dir: tempfile::TempDir,
    base: PathBuf,
    root: PathBuf,
}

impl Project {
    fn new(name: &str) -> Self {
        let dir = tempfile::Builder::new()
            .prefix(&format!("pathlamp-fs-{name}-"))
            .tempdir()
            .unwrap();
        let base = dir.path().to_owned();
        let root = base.join("project");
        for dir in [".git", "docs", "src", "../outside"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        for file in [
            "docs/README.md",
            "docs/architecture.md",
            "src/main.rs",
            "a b.md",
            "file.md",
            "file.rs",
            "../outside/o.md",
        ] {
            fs::write(root.join(file), "x\n").unwrap();
        }
        Project {
            _dir: dir,
            base,
            root,
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn from(p: &Project, rel: &str) -> PathBuf {
    p.root.join(rel)
}

/// A fallback root that is not the project, to show `.git` wins.
fn elsewhere() -> PathBuf {
    PathBuf::from("/nonexistent/fallback-root")
}

#[test]
fn resolves_against_the_documents_own_directory_first() {
    let p = Project::new("own");
    // `architecture.md` exists in docs/ and not in the root.
    let r = resolve("architecture.md", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.path, p.root.join("docs/architecture.md"));
    assert!(r.exists);
    assert!(!r.outside_root);
}

#[test]
fn the_documents_directory_wins_over_the_root() {
    let p = Project::new("wins");
    fs::write(p.root.join("docs/file.md"), "y").unwrap();
    let r = resolve("file.md", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.path, p.root.join("docs/file.md"));
}

#[test]
fn falls_back_to_the_project_root() {
    let p = Project::new("root");
    let r = resolve(
        "docs/architecture.md",
        &from(&p, "src/main.rs"),
        &elsewhere(),
    );
    assert_eq!(r.path, p.root.join("docs/architecture.md"));
    assert!(r.exists);
}

#[test]
fn without_a_git_directory_the_fallback_root_is_used() {
    let p = Project::new("nogit");
    fs::remove_dir_all(p.root.join(".git")).unwrap();
    let r = resolve("docs/architecture.md", &from(&p, "src/main.rs"), &p.root);
    assert_eq!(r.path, p.root.join("docs/architecture.md"));
    assert!(r.exists);
}

#[test]
fn a_git_file_marks_the_root_too() {
    let p = Project::new("gitfile");
    fs::remove_dir_all(p.root.join(".git")).unwrap();
    fs::write(p.root.join(".git"), "gitdir: elsewhere").unwrap();
    let r = resolve(
        "docs/architecture.md",
        &from(&p, "src/main.rs"),
        &elsewhere(),
    );
    assert!(r.exists);
}

#[test]
fn a_line_suffix_with_hash_l() {
    let p = Project::new("hashl");
    let r = resolve("file.md#L10", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.path, p.root.join("file.md"));
    assert!(r.exists);
    assert_eq!(r.anchor, None);
    assert_eq!(r.pos, Some(LinePos { line: 10, col: 1 }));
}

#[test]
fn a_heading_anchor() {
    let p = Project::new("anchor");
    let r = resolve("file.md#usage", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.anchor.as_deref(), Some("usage"));
    assert_eq!(r.pos, None);
    assert!(r.exists);
}

#[test]
fn hash_l_with_other_text_is_an_anchor() {
    let p = Project::new("hashlx");
    let r = resolve("file.md#Lx", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.anchor.as_deref(), Some("Lx"));
    assert_eq!(r.pos, None);
}

#[test]
fn an_anchor_alone_refers_to_the_document_itself() {
    let p = Project::new("self");
    let doc = from(&p, "docs/README.md");
    let r = resolve("#usage", &doc, &elsewhere());
    assert_eq!(r.path, doc);
    assert!(r.exists);
    assert_eq!(r.anchor.as_deref(), Some("usage"));
}

#[test]
fn line_and_column_suffixes() {
    let p = Project::new("linecol");
    let r = resolve("file.rs:12:5", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.path, p.root.join("file.rs"));
    assert!(r.exists);
    assert_eq!(r.pos, Some(LinePos { line: 12, col: 5 }));
    assert_eq!(r.anchor, None);
    let r = resolve("file.rs:12", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.pos, Some(LinePos { line: 12, col: 1 }));
}

#[test]
fn a_drive_prefix_is_not_a_line() {
    let p = Project::new("drive");
    let r = resolve(r"C:\x.md", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.pos, None);
    assert!(!r.exists);
}

#[test]
fn percent_decoding_matches_a_file_with_a_space() {
    let p = Project::new("percent");
    let r = resolve("a%20b.md", &from(&p, "docs/README.md"), &elsewhere());
    assert_eq!(r.path, p.root.join("a b.md"));
    assert!(r.exists);
}

#[test]
fn a_target_outside_the_root_is_resolved_and_reported() {
    let p = Project::new("outside");
    let r = resolve(
        "../../outside/o.md",
        &from(&p, "docs/README.md"),
        &elsewhere(),
    );
    assert!(r.exists);
    assert!(r.outside_root);
    assert_eq!(r.path, p.root.join("docs/../../outside/o.md"));
}

#[test]
fn an_absolute_target_outside_the_root() {
    let p = Project::new("absolute");
    let target = p.base.join("outside/o.md");
    let r = resolve(
        target.to_str().unwrap(),
        &from(&p, "docs/README.md"),
        &elsewhere(),
    );
    assert_eq!(r.path, target);
    assert!(r.exists && r.outside_root);
}

#[test]
fn a_missing_target_is_not_an_error() {
    let p = Project::new("missing");
    let r = resolve("nope.md", &from(&p, "docs/README.md"), &elsewhere());
    assert!(!r.exists);
    assert!(!r.outside_root);
    assert_eq!(r.path, p.root.join("docs/nope.md"));
}

#[test]
fn a_missing_target_above_the_root_is_outside() {
    let p = Project::new("missing-outside");
    let r = resolve("../../nope.md", &from(&p, "docs/README.md"), &elsewhere());
    assert!(!r.exists);
    assert!(r.outside_root);
}

#[cfg(unix)]
#[test]
fn a_symlink_out_of_the_root_is_outside_but_path_is_not_canonicalised() {
    let p = Project::new("symlink");
    std::os::unix::fs::symlink(p.base.join("outside"), p.root.join("link")).unwrap();
    let r = resolve("link/o.md", &from(&p, "docs/README.md"), &elsewhere());
    assert!(r.exists);
    assert!(r.outside_root);
    assert_eq!(r.path, p.root.join("link/o.md"));
}

#[test]
fn a_relative_from_is_made_absolute_to_find_the_root() {
    let p = Project::new("relative");
    // Relative `from` paths are taken relative to the process's directory.
    let cwd = std::env::current_dir().unwrap();
    let relative = pathdiff(&from(&p, "src/main.rs"), &cwd);
    let r = resolve("docs/architecture.md", &relative, &elsewhere());
    assert!(r.exists);
    assert!(!r.outside_root);
}

fn pathdiff(path: &Path, base: &Path) -> PathBuf {
    let up = base.components().count();
    let mut out = PathBuf::new();
    for _ in 0..up {
        out.push("..");
    }
    out.join(path.strip_prefix("/").unwrap())
}
