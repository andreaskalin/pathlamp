//! `walk` on real trees in a temporary directory.

use std::fs;
use std::path::{Path, PathBuf};

use std::cell::Cell;

use tempfile::TempDir;

use pathlamp_fs::{FileTypes, WalkOptions, walk, walk_typed_while, walk_while};

fn dir(name: &str) -> (TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("pathlamp-fs-walk-{name}-"))
        .tempdir()
        .unwrap();
    let base = handle.path().to_owned();
    (handle, base)
}

fn write(root: &Path, file: &str, content: &[u8]) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// The walked files, relative to `root`, with `/` between components.
fn walked(root: &Path, options: WalkOptions) -> Vec<String> {
    walk(root, options)
        .into_iter()
        .map(|path| {
            path.strip_prefix(root)
                .unwrap_or_else(|_| panic!("{} is not under the root", path.display()))
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

/// A tree with a file of every sort the walk tells apart.
fn tree(name: &str) -> (TempDir, PathBuf) {
    let (handle, root) = dir(name);
    write(&root, ".gitignore", b"build/\n*.log\n");
    write(&root, ".ignore", b"vendor/\n");
    write(&root, "src/main.rs", b"fn main() {}\n");
    write(&root, "src/deep/er/util.py", b"def f(): pass\n");
    write(&root, "README.md", b"# Readme\n");
    write(&root, "notes.txt", b"notes\n");
    write(&root, "Makefile", b"all:\n");
    write(&root, "build/gen.rs", b"fn gen() {}\n");
    write(&root, "vendor/lib.go", b"package lib\n");
    write(&root, "trace.log", b"log\n");
    write(&root, ".hidden/secret.rs", b"fn secret() {}\n");
    write(&root, ".env", b"A=1\n");
    write(&root, "logo.png", b"\x89PNG\r\n");
    write(&root, "blob", b"a\0b");
    write(&root, ".git/config", b"[core]\n");
    (handle, root)
}

#[test]
fn by_default_the_text_files_that_are_neither_ignored_nor_hidden_in_path_order() {
    let (_dir, root) = tree("default");
    assert_eq!(
        walked(&root, WalkOptions::default()),
        [
            "Makefile",
            "README.md",
            "notes.txt",
            "src/deep/er/util.py",
            "src/main.rs"
        ]
    );
}

#[test]
fn without_the_ignore_rules_ignored_files_are_walked_too() {
    let (_dir, root) = tree("unignored");
    let options = WalkOptions {
        ignore: false,
        ..WalkOptions::default()
    };
    assert_eq!(
        walked(&root, options),
        [
            "Makefile",
            "README.md",
            "build/gen.rs",
            "notes.txt",
            "src/deep/er/util.py",
            "src/main.rs",
            "trace.log",
            "vendor/lib.go"
        ]
    );
}

#[test]
fn with_hidden_files_dotfiles_are_walked_and_the_git_directory_never_is() {
    let (_dir, root) = tree("hidden");
    let options = WalkOptions {
        hidden: true,
        ..WalkOptions::default()
    };
    assert_eq!(
        walked(&root, options),
        [
            ".env",
            ".gitignore",
            ".hidden/secret.rs",
            ".ignore",
            "Makefile",
            "README.md",
            "notes.txt",
            "src/deep/er/util.py",
            "src/main.rs"
        ]
    );
}

#[test]
fn a_binary_file_is_never_walked_by_extension_or_by_content() {
    let (_dir, root) = tree("binary");
    let options = WalkOptions {
        ignore: false,
        hidden: true,
    };
    let walked = walked(&root, options);
    assert!(!walked.iter().any(|file| file == "logo.png"), "{walked:?}");
    assert!(!walked.iter().any(|file| file == "blob"), "{walked:?}");
}

#[test]
fn a_root_that_does_not_exist_walks_nothing() {
    let (_dir, base) = dir("missing");
    let root = base.join("gone");
    assert_eq!(walked(&root, WalkOptions::default()), [] as [&str; 0]);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_not_followed() {
    let (_dir, root) = dir("link");
    let (_outside_dir, outside) = dir("link-outside");
    write(&outside, "far.rs", b"fn far() {}\n");
    write(&root, "near.rs", b"fn near() {}\n");
    std::os::unix::fs::symlink(&outside, root.join("out")).unwrap();
    std::os::unix::fs::symlink(root.join("near.rs"), root.join("alias.rs")).unwrap();
    assert_eq!(walked(&root, WalkOptions::default()), ["near.rs"]);
}

/// The files of `walk_while`, relative to `root`.
fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}

#[test]
fn a_walk_that_is_never_stopped_lists_the_files_walk_lists() {
    for options in [
        WalkOptions::default(),
        WalkOptions {
            ignore: false,
            hidden: true,
        },
    ] {
        let (_dir, root) = tree("while-all");
        let mut one_by_one: Vec<String> = walk_while(&root, options, || true)
            .map(|path| relative(&root, &path))
            .collect();
        one_by_one.sort();
        assert_eq!(one_by_one, walked(&root, options));
    }
}

#[test]
fn a_walk_gives_each_directorys_entries_in_name_order() {
    let (_dir, root) = dir("while-order");
    for file in ["b.rs", "a/z.rs", "a/y.rs", "a.rs", "c/d/e.rs"] {
        write(&root, file, b"fn f() {}\n");
    }
    let files: Vec<String> = walk_while(&root, WalkOptions::default(), || true)
        .map(|path| relative(&root, &path))
        .collect();
    assert_eq!(files, ["a/y.rs", "a/z.rs", "a.rs", "b.rs", "c/d/e.rs"]);
}

#[test]
fn a_walk_told_to_stop_gives_no_further_file() {
    let (_dir, root) = dir("while-stop");
    for file in ["a.rs", "b.rs", "c/d.rs", "e.rs"] {
        write(&root, file, b"fn f() {}\n");
    }
    let stop = Cell::new(false);
    let mut files = Vec::new();
    for path in walk_while(&root, WalkOptions::default(), || !stop.get()) {
        files.push(relative(&root, &path));
        stop.set(files.len() == 2);
    }
    assert_eq!(files, ["a.rs", "b.rs"]);
    let none: Vec<PathBuf> = walk_while(&root, WalkOptions::default(), || false).collect();
    assert_eq!(none, [] as [PathBuf; 0]);
}

#[test]
fn a_walk_reads_a_directory_only_when_it_comes_to_it() {
    let (_dir, root) = dir("while-lazy");
    write(&root, "a/first.rs", b"fn f() {}\n");
    write(&root, "z/last.rs", b"fn f() {}\n");
    let mut files = Vec::new();
    for path in walk_while(&root, WalkOptions::default(), || true) {
        if files.is_empty() {
            // Not read yet: a walk that listed the tree before giving
            // its first file would not see this one.
            write(&root, "z/added.rs", b"fn f() {}\n");
        }
        files.push(relative(&root, &path));
    }
    assert_eq!(files, ["a/first.rs", "z/added.rs", "z/last.rs"]);
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

fn typed(root: &Path, options: WalkOptions, types: &[&str]) -> Vec<String> {
    let types = FileTypes::new(&names(types)).unwrap();
    walk_typed_while(root, options, Some(&types), || true)
        .map(|path| relative(root, &path))
        .collect()
}

#[test]
fn a_typed_walk_lists_the_files_of_the_selected_types_only() {
    let (_dir, root) = tree("typed");
    assert_eq!(
        typed(&root, WalkOptions::default(), &["rust", "markdown"]),
        ["README.md", "src/main.rs"]
    );
    assert_eq!(
        typed(&root, WalkOptions::default(), &["py"]),
        ["src/deep/er/util.py"]
    );
}

#[test]
fn a_typed_walk_keeps_the_ignore_rules_and_can_switch_them_off() {
    let (_dir, root) = tree("typed-ignore");
    let off = WalkOptions {
        ignore: false,
        hidden: true,
    };
    assert_eq!(
        typed(&root, off, &["rust"]),
        [".hidden/secret.rs", "build/gen.rs", "src/main.rs"]
    );
    assert_eq!(
        typed(&root, WalkOptions::default(), &["rust"]),
        ["src/main.rs"]
    );
}

#[test]
fn a_walk_without_types_is_the_plain_walk() {
    let (_dir, root) = tree("typed-none");
    let plain: Vec<String> = walk_while(&root, WalkOptions::default(), || true)
        .map(|path| relative(&root, &path))
        .collect();
    let none: Vec<String> = walk_typed_while(&root, WalkOptions::default(), None, || true)
        .map(|path| relative(&root, &path))
        .collect();
    assert_eq!(plain, none);
}

#[test]
fn unknown_type_names_are_the_error_in_the_order_given() {
    let error = FileTypes::new(&names(&["rust", "nosuch", "markdown", "alsonot"])).unwrap_err();
    assert_eq!(error, ["nosuch", "alsonot"]);
    assert!(FileTypes::new(&names(&["rust", "markdown"])).is_ok());
}

/// A `.git` file comes with a tree somebody else made. Its `gitdir:` is not
/// followed: what it leads to may be a pipe, or on another server.
#[cfg(unix)]
#[test]
fn a_git_file_that_leads_to_a_pipe_does_not_hold_a_walk_or_a_listing() {
    let (_dir, root) = dir("git-file");
    let (_elsewhere, gitdir) = dir("git-file-pipe");
    let pipe = gitdir.join("commondir");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    write(&root, "a.md", b"a\n");
    let line = format!("gitdir: {}\n", gitdir.display());
    write(&root, ".git", line.as_bytes());
    let (send, done) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let options = pathlamp_fs::ListOptions {
            ignore: true,
            ..Default::default()
        };
        let listed = pathlamp_fs::list(&root, options).unwrap().len();
        let _ = send.send((walked(&root, WalkOptions::default()), listed));
    });
    let found = done.recv_timeout(std::time::Duration::from_secs(20));
    assert_eq!(found, Ok((vec!["a.md".to_owned()], 1)));
}

/// A tree with `count` files and as many directories that the ignore rules
/// leave out, and one file that they do not.
fn left_out(count: usize) -> (TempDir, PathBuf) {
    let (temp, root) = dir("left-out");
    write(&root, ".gitignore", b"left*\n");
    for n in 0..count {
        write(&root, &format!("left{n}.md"), b"x\n");
        write(&root, &format!("left{n}/a.md"), b"x\n");
    }
    write(&root, "z.md", b"x\n");
    (temp, root)
}

#[test]
fn a_walk_asks_whether_to_go_on_at_every_entry_also_those_left_out() {
    let (_temp, root) = left_out(20);
    let mut asked = 0;
    let found: Vec<PathBuf> = walk_while(&root, WalkOptions::default(), || {
        asked += 1;
        true
    })
    .collect();
    assert_eq!(found, [root.join("z.md")]);
    // The root, its ignore file, both of each number and the last file.
    assert_eq!(asked, 1 + 1 + 40 + 1);
}

#[test]
fn a_walk_told_to_stop_among_what_is_left_out_looks_at_no_more() {
    let (_temp, root) = left_out(20);
    let mut asked = 0;
    let mut files = walk_while(&root, WalkOptions::default(), || {
        asked += 1;
        asked < 5
    });
    assert_eq!(files.next(), None);
    assert_eq!(files.next(), None);
    drop(files);
    assert_eq!(asked, 5);
}
