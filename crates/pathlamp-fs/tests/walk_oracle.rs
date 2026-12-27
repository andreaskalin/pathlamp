//! Which files a walk and a listing give is what the `ignore` crate
//! finds when it reads the ignore files itself, for any tree and any
//! ignore files. The crate is the oracle, asked directly here with the
//! options that pathlamp used while the crate read the files, so that
//! pathlamp may read them in its place (story
//! project-files-looked-at-first) without a file found more or less.
//! On Windows the two write the paths in different forms.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::{Match, WalkBuilder};
use pathlamp_fs::{ListOptions, WalkOptions, ignored_ancestor, list, walk_while};
use proptest::prelude::*;

// The oracle.

fn oracle_walk(root: &Path, options: WalkOptions) -> Vec<PathBuf> {
    let mut walker = WalkBuilder::new(root);
    walker
        .standard_filters(options.ignore)
        .hidden(!options.hidden)
        .git_global(false)
        .require_git(false)
        .sort_by_file_name(Ord::cmp)
        .filter_entry(|entry| entry.file_name() != ".git");
    walker
        .build()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
        .map(ignore::DirEntry::into_path)
        .collect()
}

fn oracle_list(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = WalkBuilder::new(dir)
        .max_depth(Some(1))
        .hidden(false)
        .git_global(false)
        .require_git(false)
        .build()
        .filter_map(Result::ok)
        .filter(|entry| entry.depth() == 1)
        .map(ignore::DirEntry::into_path)
        .collect();
    found.sort();
    found
}

/// `ignored_ancestor` as it was when `GitignoreBuilder::add` opened the
/// files.
fn oracle_ancestor(root: &Path, file: &Path) -> Option<PathBuf> {
    let rules_in = |dir: &Path| {
        let mut builder = GitignoreBuilder::new(dir);
        if dir == root {
            builder.add(dir.join(".git/info/exclude"));
        }
        builder.add(dir.join(".gitignore"));
        builder.add(dir.join(".ignore"));
        builder.build().unwrap_or_else(|_| Gitignore::empty())
    };
    let left_out = |rules: &[Gitignore], path: &Path, is_dir: bool| {
        let name = path.file_name().unwrap().to_str().unwrap();
        name.starts_with('.')
            || rules
                .iter()
                .rev()
                .find_map(|rules| match rules.matched(path, is_dir) {
                    Match::None => None,
                    Match::Ignore(_) => Some(true),
                    Match::Whitelist(_) => Some(false),
                })
                .unwrap_or(false)
    };
    let mut rules = vec![rules_in(root)];
    let mut at = root.to_owned();
    for name in file.parent()?.strip_prefix(root).ok()? {
        at.push(name);
        if left_out(&rules, &at, true) {
            return Some(at);
        }
        rules.push(rules_in(&at));
    }
    (left_out(&rules, file, false) && at != root).then_some(at)
}

// The trees.

/// Directories of a tree: `up` is above the root that is walked, `up/r`.
const DIRECTORIES: [&str; 7] = [
    "up",
    "up/r",
    "up/r/a",
    "up/r/a/b",
    "up/r/a/b/a",
    "up/r/b",
    "up/r/.h",
];

/// The files in every directory. All are text by their extension.
const FILES: [&str; 5] = ["a.rs", "b.rs", "x y.md", ".d.rs", "b.txt"];

const IGNORE_FILES: [&str; 3] = [".gitignore", ".ignore", ".git/info/exclude"];

/// One line of an ignore file: of every form that the syntax has, and
/// some that it has not.
fn line() -> impl Strategy<Value = String> {
    let part = prop::sample::select(vec![
        "a", "b", "r", "a.rs", "b.rs", "b.txt", "*", "*.rs", "*.txt", "A.rs", "*.TXT", "?.rs",
        "[ab].rs", "[!a].rs", "**", "x y.md", "x\\ y.md", ".d.rs", ".h", "{a,b}.rs", "\\a.rs", "[",
    ]);
    let pattern = (
        prop::sample::select(vec!["", "", "", "!", "\\!", "\\#"]),
        prop::sample::select(vec!["", "", "/", "**/", "./"]),
        prop::collection::vec(part, 1..4),
        prop::sample::select(vec![
            "", "", "", "/", "/**", "/*", " ", "  ", "\\ ", "\t", "\r",
        ]),
    )
        .prop_map(|(sign, start, parts, end)| format!("{sign}{start}{}{end}", parts.join("/")));
    prop_oneof![
        12 => pattern,
        1 => Just(String::new()),
        1 => Just("# a comment".to_owned()),
        1 => Just(" # no comment".to_owned()),
        1 => Just("!".to_owned()),
        1 => Just("/".to_owned()),
    ]
}

/// An ignore file: its lines, how they are joined, and what is before
/// the first and in the middle.
fn ignore_file() -> impl Strategy<Value = Vec<u8>> {
    (
        prop::collection::vec(line(), 0..6),
        prop::sample::select(vec!["\n", "\n", "\r\n"]),
        prop::sample::select(vec!["", "", "", "\u{feff}", "\u{feff}\u{feff}"]),
        any::<bool>(),
        // A line that is not UTF-8, and where.
        prop::option::weighted(0.15, 0_usize..6),
    )
        .prop_map(|(lines, newline, start, ends, broken)| {
            let mut lines: Vec<Vec<u8>> = lines.into_iter().map(String::into_bytes).collect();
            if let Some(at) = broken {
                lines.insert(at.min(lines.len()), b"b\xff.rs".to_vec());
            }
            let mut text = start.as_bytes().to_vec();
            text.extend(lines.join(newline.as_bytes()));
            if ends {
                text.extend(newline.as_bytes());
            }
            text
        })
}

/// Ignore files by directory and name; at most a few of all there could
/// be. Without one in `.git/info` there is no `.git`: no repository.
fn ignore_files() -> impl Strategy<Value = Vec<(&'static str, &'static str, Vec<u8>)>> {
    prop::collection::vec(
        (
            prop::sample::select(DIRECTORIES.to_vec()),
            prop::sample::select(IGNORE_FILES.to_vec()),
            ignore_file(),
        ),
        0..7,
    )
}

/// The tree with those ignore files; the path of `up`.
fn plant(ignore_files: &[(&str, &str, Vec<u8>)]) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-walk-oracle-")
        .tempdir()
        .unwrap();
    let top = fs::canonicalize(temp.path()).unwrap();
    for dir in DIRECTORIES {
        fs::create_dir_all(top.join(dir)).unwrap();
        for file in FILES {
            fs::write(top.join(dir).join(file), "x\n").unwrap();
        }
    }
    for (dir, name, text) in ignore_files {
        let path = top.join(dir).join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let up = top.join("up");
    (temp, up)
}

const EVERY_OPTION: [WalkOptions; 4] = [
    WalkOptions {
        ignore: true,
        hidden: false,
    },
    WalkOptions {
        ignore: true,
        hidden: true,
    },
    WalkOptions {
        ignore: false,
        hidden: false,
    },
    WalkOptions {
        ignore: false,
        hidden: true,
    },
];

/// The walk of `root`, in its order, is the oracle's.
#[track_caller]
fn assert_walks_as_the_crate(root: &Path) {
    for options in EVERY_OPTION {
        let expected = oracle_walk(root, options);
        let found: Vec<PathBuf> = walk_while(root, options, || true).collect();
        assert_eq!(found, expected, "{options:?} of {}", root.display());
    }
}

#[track_caller]
fn assert_lists_as_the_crate(dir: &Path) {
    let options = ListOptions {
        hidden: true,
        ignore: true,
        ..ListOptions::default()
    };
    let mut found: Vec<PathBuf> = list(dir, options)
        .unwrap()
        .into_iter()
        .map(|entry| entry.path)
        .collect();
    found.sort();
    assert_eq!(found, oracle_list(dir), "list of {}", dir.display());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn guard_a_walk_and_a_list_find_what_the_crate_finds(files in ignore_files()) {
        let (_temp, up) = plant(&files);
        for root in ["", "r", "r/a", "r/a/b"] {
            let root = if root.is_empty() { up.clone() } else { up.join(root) };
            assert_walks_as_the_crate(&root);
            assert_lists_as_the_crate(&root);
        }
    }

    #[test]
    fn guard_the_ignored_directory_of_a_file_is_as_before(files in ignore_files()) {
        let (_temp, up) = plant(&files);
        let root = up.join("r");
        for dir in &DIRECTORIES[1..] {
            for name in FILES {
                let file = up.parent().unwrap().join(dir).join(name);
                prop_assert_eq!(
                    ignored_ancestor(&root, &file),
                    oracle_ancestor(&root, &file),
                    "{}", file.display()
                );
            }
        }
    }
}

/// Ignore files (directory, name, text), a file, and whether a walk of
/// `up/r` finds it.
type Case = (
    &'static [(&'static str, &'static str, &'static str)],
    &'static str,
    bool,
);

/// The rules that random files seldom bring together, each with a file
/// it decides, so that the property cannot hold by finding everything.
#[test]
fn guard_the_order_of_the_files_and_the_forms_of_a_rule() {
    let cases: [Case; 12] = [
        // `.ignore` over `.gitignore` over `.git/info/exclude`.
        (
            &[("up/r", ".gitignore", "a.rs"), ("up/r", ".ignore", "!a.rs")],
            "a.rs",
            true,
        ),
        (
            &[
                ("up/r", ".git/info/exclude", "a.rs"),
                ("up/r", ".gitignore", "!a.rs"),
            ],
            "a.rs",
            true,
        ),
        // An `.ignore` further up over a `.gitignore` that is nearer.
        (
            &[("up", ".ignore", "a.rs"), ("up/r/a", ".gitignore", "!a.rs")],
            "a/a.rs",
            false,
        ),
        // The nearer file of a name wins; a repository further down
        // does not end the rules of those above.
        (
            &[
                ("up/r", ".gitignore", "a.rs"),
                ("up/r/a", ".gitignore", "!a.rs"),
            ],
            "a/a.rs",
            true,
        ),
        (
            &[
                ("up", ".gitignore", "a.rs"),
                ("up/r", ".git/info/exclude", ""),
            ],
            "a.rs",
            false,
        ),
        // Outside a repository the rules hold too.
        (&[("up/r", ".gitignore", "a.rs")], "a.rs", false),
        // `.git/info/exclude` of a directory below the root.
        (&[("up/r/a", ".git/info/exclude", "b.rs")], "a/b.rs", false),
        // Anchored, below a directory, and any number of directories.
        (&[("up/r", ".gitignore", "/a.rs")], "a/a.rs", true),
        (&[("up", ".gitignore", "r/**/a/a.rs")], "a/b/a/a.rs", false),
        // Spaces at the end count only after a backslash.
        (&[("up/r", ".gitignore", "a.rs  ")], "a.rs", false),
        (&[("up/r", ".gitignore", "x\\ y.md")], "x y.md", false),
        // What follows a byte order mark is a rule.
        (&[("up/r", ".gitignore", "\u{feff}a.rs")], "a.rs", false),
    ];
    for (files, file, found) in cases {
        let bytes: Vec<_> = files
            .iter()
            .map(|(dir, name, text)| (*dir, *name, text.as_bytes().to_vec()))
            .collect();
        let (_temp, up) = plant(&bytes);
        let root = up.join("r");
        let walked: Vec<PathBuf> = walk_while(&root, WalkOptions::default(), || true).collect();
        assert_eq!(
            walked.contains(&root.join(file)),
            found,
            "{files:?}: {file}"
        );
        assert_walks_as_the_crate(&root);
        assert_lists_as_the_crate(&root);
    }
}

/// The paths of a walk begin with the root as it was given, and the
/// rules above it hold, also through a link and for a relative root.
#[test]
fn guard_a_root_through_a_link_is_walked_as_the_crate_walks_it() {
    let rules = b"/r/a.rs\nb.txt\n".to_vec();
    let (_temp, up) = plant(&[("up", ".gitignore", rules)]);
    let way = up.parent().unwrap().join("way");
    std::os::unix::fs::symlink(up.join("r"), &way).unwrap();
    assert_walks_as_the_crate(&way);
    assert_lists_as_the_crate(&way);
    let walked: Vec<PathBuf> = walk_while(&way, WalkOptions::default(), || true).collect();
    assert!(!walked.contains(&way.join("a.rs")), "{walked:?}");
    assert!(walked.contains(&way.join("a/a.rs")), "{walked:?}");
    assert!(!walked.contains(&way.join("a/b.txt")), "{walked:?}");
}
