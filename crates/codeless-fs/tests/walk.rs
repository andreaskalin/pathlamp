//! `walk` on real trees in a temporary directory.

use std::fs;
use std::path::{Path, PathBuf};

use codeless_fs::{WalkOptions, walk};

fn dir(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("codeless-fs-walk-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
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
fn tree(name: &str) -> PathBuf {
    let root = dir(name);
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
    root
}

#[test]
fn by_default_the_text_files_that_are_neither_ignored_nor_hidden_in_path_order() {
    let root = tree("default");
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
    let root = tree("unignored");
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
    let root = tree("hidden");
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
    let root = tree("binary");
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
    let root = dir("missing").join("gone");
    assert_eq!(walked(&root, WalkOptions::default()), [] as [&str; 0]);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_not_followed() {
    let root = dir("link");
    let outside = dir("link-outside");
    write(&outside, "far.rs", b"fn far() {}\n");
    write(&root, "near.rs", b"fn near() {}\n");
    std::os::unix::fs::symlink(&outside, root.join("out")).unwrap();
    std::os::unix::fs::symlink(root.join("near.rs"), root.join("alias.rs")).unwrap();
    assert_eq!(walked(&root, WalkOptions::default()), ["near.rs"]);
}
