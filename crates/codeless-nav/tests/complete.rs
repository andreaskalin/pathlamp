//! `complete_path` over a fake file system.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use codeless_nav::complete_path;
use proptest::prelude::*;

/// Directories and what each holds: name and whether it is a directory.
type Tree = BTreeMap<PathBuf, Vec<(String, bool)>>;

fn tree(dirs: &[(&str, &[(&str, bool)])]) -> Tree {
    dirs.iter()
        .map(|(dir, entries)| {
            (
                PathBuf::from(dir),
                entries.iter().map(|(n, d)| (n.to_string(), *d)).collect(),
            )
        })
        .collect()
}

fn lister(tree: &Tree) -> impl Fn(&Path) -> Vec<(String, bool)> + '_ {
    move |dir| tree.get(dir).cloned().unwrap_or_default()
}

#[test]
fn a_prefix_not_found_beside_the_document_completes_from_the_root() {
    let tree = tree(&[
        ("/p", &[("docs", true), ("README.md", false)]),
        ("/p/a/b", &[("note.md", false)]),
    ]);
    let got = complete_path(
        "doc",
        Some(Path::new("/p/a/b/note.md")),
        Path::new("/p"),
        None,
        &lister(&tree),
    );
    assert_eq!(got, ["docs/"]);
}

#[test]
fn the_documents_directory_comes_first_and_the_root_adds_nothing() {
    let tree = tree(&[
        ("/p", &[("archive", true)]),
        (
            "/p/docs",
            &[("architecture.md", false), ("other.md", false)],
        ),
    ]);
    let got = complete_path(
        "ar",
        Some(Path::new("/p/docs/other.md")),
        Path::new("/p"),
        None,
        &lister(&tree),
    );
    assert_eq!(got, ["architecture.md"]);
}

#[test]
fn a_directory_part_is_listed_beside_the_document_else_under_the_root() {
    let tree = tree(&[
        ("/p/src", &[("lib.rs", false)]),
        ("/p/x/src", &[("main.rs", false)]),
        ("/p/x", &[("a.md", false)]),
    ]);
    let from = Path::new("/p/x/a.md");
    let got = complete_path("src/", Some(from), Path::new("/p"), None, &lister(&tree));
    assert_eq!(got, ["src/main.rs"]);
    let from = Path::new("/p/y/a.md");
    let got = complete_path("src/", Some(from), Path::new("/p"), None, &lister(&tree));
    assert_eq!(got, ["src/lib.rs"]);
}

#[test]
fn without_a_document_the_root_is_listed() {
    let tree = tree(&[("/p", &[("docs", true)])]);
    let got = complete_path("d", None, Path::new("/p"), None, &lister(&tree));
    assert_eq!(got, ["docs/"]);
}

#[test]
fn an_absolute_path_is_listed_as_written() {
    let tree = tree(&[(
        "/etc",
        &[("hosts", false), ("hostname", false), ("fstab", false)],
    )]);
    let got = complete_path("/etc/host", None, Path::new("/p"), None, &lister(&tree));
    assert_eq!(got, ["/etc/hosts", "/etc/hostname"]);
}

#[test]
fn a_tilde_path_is_listed_under_home_and_keeps_the_tilde() {
    let tree = tree(&[("/home/me", &[("projects", true), ("notes.md", false)])]);
    let home = Some(Path::new("/home/me"));
    let got = complete_path("~/pro", None, Path::new("/p"), home, &lister(&tree));
    assert_eq!(got, ["~/projects/"]);
    let got = complete_path("~/", None, Path::new("/p"), home, &lister(&tree));
    assert_eq!(got, ["~/projects/", "~/notes.md"]);
    assert_eq!(
        complete_path("~", None, Path::new("/p"), home, &lister(&tree)),
        ["~/"]
    );
}

#[test]
fn a_tilde_path_without_a_home_has_no_candidates() {
    let tree = tree(&[("/home/me", &[("projects", true)])]);
    for typed in ["~", "~/", "~/pro"] {
        let got = complete_path(typed, None, Path::new("/p"), None, &lister(&tree));
        assert!(got.is_empty(), "{typed}: {got:?}");
    }
}

#[test]
fn nothing_matching_is_an_empty_list() {
    let tree = tree(&[("/p", &[("docs", true)])]);
    let got = complete_path("zzz", None, Path::new("/p"), None, &lister(&tree));
    assert!(got.is_empty());
}

#[test]
fn dotfiles_and_untypable_names_are_left_out() {
    let tree = tree(&[(
        "/p",
        &[
            (".git", true),
            (".env", false),
            ("a b", false),
            ("it's", false),
            ("ok", false),
        ],
    )]);
    let all = complete_path("", None, Path::new("/p"), None, &lister(&tree));
    assert_eq!(all, ["ok"]);
    let dots = complete_path(".", None, Path::new("/p"), None, &lister(&tree));
    assert_eq!(dots, [".git/", ".env"]);
}

proptest! {
    #[test]
    fn every_candidate_starts_with_the_typed_text_and_only_directories_end_in_a_slash(
        typed in "(~|~/|/|\\.|\\./)?[a-c/.]{0,5}",
        entries in proptest::collection::btree_map("[a-c][a-c.]{0,2}", any::<bool>(), 0..8),
        has_home in any::<bool>(),
        has_from in any::<bool>(),
    ) {
        let listing =
            |_: &Path| entries.iter().map(|(n, d)| (n.clone(), *d)).collect::<Vec<_>>();
        let home = has_home.then(|| Path::new("/home/me"));
        let from = has_from.then(|| Path::new("/p/x/a.md"));
        let got = complete_path(&typed, from, Path::new("/p"), home, &listing);
        for word in &got {
            prop_assert!(word.starts_with(&typed), "{word} vs {typed}");
            let rest = &word[typed.rfind('/').map_or(0, |i| i + 1).min(word.len())..];
            let is_dir_word = word.ends_with('/');
            let name = rest.strip_suffix('/').unwrap_or(rest);
            if typed == "~" {
                prop_assert_eq!(word, "~/");
            } else {
                let dir = entries.get(name).copied();
                prop_assert_eq!(dir, Some(is_dir_word), "{}", word);
            }
        }
    }
}
