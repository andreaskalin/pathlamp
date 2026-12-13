//! `status::parse_porcelain` over `git status --porcelain=v1 -z
//! --branch --untracked-files=all` output, what each entry's two status
//! columns say, and the argument list of `call::status_call`.
//!
//! The literal outputs are as git 2.43 wrote them in a scratch
//! repository: with `-z` a record ends with NUL, names are not quoted
//! (spaces, newlines and raw control bytes come through as they are),
//! a rename is two records, the new path then the old one, and
//! `--branch` puts a `## ` header record first.

use pathlamp_git::call::status_call;
use pathlamp_git::status::{Change, Entry, Status, parse_porcelain};
use proptest::prelude::*;

fn entry(columns: &str, path: &str) -> Entry {
    let mut chars = columns.chars();
    Entry {
        index: chars.next().unwrap(),
        worktree: chars.next().unwrap(),
        path: path.to_owned(),
        old_path: None,
    }
}

fn renamed(columns: &str, path: &str, old: &str) -> Entry {
    Entry {
        old_path: Some(old.to_owned()),
        ..entry(columns, path)
    }
}

// Criterion 5: the parser, over git's own output.

#[test]
fn git_s_own_output_parses_into_its_entries_in_git_s_order() {
    // A deleted `a`, `old.txt` renamed to `new.txt` and edited, and
    // untracked files with hostile names: `a:2`, one in a new
    // directory, an ESC byte, a newline and a `%`.
    let output = b"## main\0 D a\0RM new.txt\0old.txt\0?? a:2\0?? d/e/f\0\
                   ?? es\x1b[31mc\0?? nl\nx\0?? p%41\0";
    assert_eq!(
        parse_porcelain(output),
        Status {
            unborn: false,
            entries: vec![
                entry(" D", "a"),
                renamed("RM", "new.txt", "old.txt"),
                entry("??", "a:2"),
                entry("??", "d/e/f"),
                entry("??", "es\x1b[31mc"),
                entry("??", "nl\nx"),
                entry("??", "p%41"),
            ],
        }
    );
}

#[test]
fn the_header_of_a_repository_with_no_commit_says_head_is_unborn() {
    let output = b"## No commits yet on main\0A  one.txt\0?? two.txt\0";
    assert_eq!(
        parse_porcelain(output),
        Status {
            unborn: true,
            entries: vec![entry("A ", "one.txt"), entry("??", "two.txt")],
        }
    );
}

#[test]
fn a_clean_work_tree_is_the_header_alone_and_has_no_entries() {
    assert_eq!(
        parse_porcelain(b"## main\0"),
        Status {
            unborn: false,
            entries: vec![],
        }
    );
    assert_eq!(
        parse_porcelain(b"## No commits yet on main\0"),
        Status {
            unborn: true,
            entries: vec![],
        }
    );
}

#[test]
fn every_other_header_has_a_head() {
    for header in [
        "## main",
        "## main...origin/main",
        "## main...origin/main [ahead 1]",
        "## main...origin/main [ahead 1, behind 2]",
        "## HEAD (no branch)",
    ] {
        let output = format!("{header}\0 M a\0");
        assert_eq!(
            parse_porcelain(output.as_bytes()),
            Status {
                unborn: false,
                entries: vec![entry(" M", "a")],
            },
            "{header}"
        );
    }
}

#[test]
fn output_without_a_header_is_entries_only() {
    assert_eq!(
        parse_porcelain(b" M a\0?? b\0"),
        Status {
            unborn: false,
            entries: vec![entry(" M", "a"), entry("??", "b")],
        }
    );
    assert_eq!(parse_porcelain(b""), Status::default());
}

#[test]
fn a_path_that_looks_like_a_header_or_a_rename_arrow_is_a_path() {
    let output = b"## main\0?? ## x\0?? a -> b\0";
    assert_eq!(
        parse_porcelain(output).entries,
        [entry("??", "## x"), entry("??", "a -> b")]
    );
}

#[test]
fn output_cut_short_does_not_panic_and_keeps_the_whole_records_before_the_cut() {
    // Git's output is cut at 64 MiB; the cut may fall anywhere.
    let whole = b"## main\0 M a\0RM new\0old\0?? b\0";
    let first = entry(" M", "a");
    for cut in 0..=whole.len() {
        let status = parse_porcelain(&whole[..cut]);
        if cut >= b"## main\0 M a\0".len() {
            assert_eq!(status.entries.first(), Some(&first), "cut at {cut}");
        }
    }
}

// What the two columns say: `status`, `staged` and `unstaged`.

#[test]
fn each_pair_of_columns_is_one_change() {
    let cases = [
        (" M", Change::Modified),
        ("M ", Change::Modified),
        ("MM", Change::Modified),
        (" T", Change::Modified),
        ("T ", Change::Modified),
        ("A ", Change::Added),
        ("AM", Change::Added),
        ("D ", Change::Deleted),
        (" D", Change::Deleted),
        ("R ", Change::Renamed),
        ("RM", Change::Renamed),
        ("??", Change::Untracked),
        ("UU", Change::Conflicted),
        ("AA", Change::Conflicted),
        ("DD", Change::Conflicted),
        ("AU", Change::Conflicted),
        ("UA", Change::Conflicted),
        ("DU", Change::Conflicted),
        ("UD", Change::Conflicted),
    ];
    for (columns, change) in cases {
        let entry = if columns.starts_with('R') {
            renamed(columns, "new", "old")
        } else {
            entry(columns, "f")
        };
        assert_eq!(entry.change(), change, "{columns:?}");
    }
}

#[test]
fn staged_is_a_change_in_the_first_column_and_unstaged_one_in_the_second() {
    // (columns, staged, unstaged). An untracked file is all in the work
    // tree: not staged, unstaged.
    let cases = [
        (" M", false, true),
        ("M ", true, false),
        ("MM", true, true),
        ("A ", true, false),
        ("AM", true, true),
        ("D ", true, false),
        (" D", false, true),
        ("R ", true, false),
        ("RM", true, true),
        ("??", false, true),
    ];
    for (columns, staged, unstaged) in cases {
        let entry = if columns.starts_with('R') {
            renamed(columns, "new", "old")
        } else {
            entry(columns, "f")
        };
        assert_eq!(entry.staged(), staged, "staged of {columns:?}");
        assert_eq!(entry.unstaged(), unstaged, "unstaged of {columns:?}");
    }
}

// Criterion 5: the round trip.

/// The pairs of columns `git status --porcelain=v1` prints (git-status's
/// manual, "Short Format"), but `!!`, which needs `--ignored`. A pair
/// with `R` or `C` in either column is a rename or a copy, two records.
const COLUMNS: &[&str] = &[
    " M", " T", " D", "M ", "MM", "MT", "MD", "T ", "TM", "TT", "TD", "A ", "AM", "AT", "AD", "D ",
    "R ", "RM", "RT", "RD", "C ", "CM", "CT", "CD", " R", " C", "DD", "AU", "UD", "UA", "DU", "AA",
    "UU", "??",
];

/// The `--branch` headers, and whether each says `HEAD` is unborn.
const HEADERS: &[(&str, bool)] = &[
    ("## main", false),
    ("## main...origin/main", false),
    ("## main...origin/main [ahead 1]", false),
    ("## main...origin/main [behind 2]", false),
    ("## main...origin/main [ahead 1, behind 2]", false),
    ("## main...origin/main [different]", false),
    ("## HEAD (no branch)", false),
    ("## No commits yet on main", true),
    ("## No commits yet on feature/x", true),
];

/// A path as git can write one: any characters but NUL, never empty.
fn path() -> impl Strategy<Value = String> {
    "[^\u{0}]{1,24}"
}

fn any_entry() -> impl Strategy<Value = Entry> {
    (prop::sample::select(COLUMNS), path(), path()).prop_map(|(columns, path, old)| {
        let two = columns.contains('R') || columns.contains('C');
        let mut chars = columns.chars();
        Entry {
            index: chars.next().unwrap(),
            worktree: chars.next().unwrap(),
            path,
            old_path: two.then_some(old),
        }
    })
}

/// `entries` as git's `-z` records: `XY path`, then for a rename or a
/// copy the old path as a record of its own; each ends with NUL.
fn porcelain(header: Option<&str>, entries: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(header) = header {
        out.extend_from_slice(header.as_bytes());
        out.push(0);
    }
    for entry in entries {
        out.extend_from_slice(
            format!("{}{} {}", entry.index, entry.worktree, entry.path).as_bytes(),
        );
        out.push(0);
        if let Some(old) = &entry.old_path {
            out.extend_from_slice(old.as_bytes());
            out.push(0);
        }
    }
    out
}

proptest! {
    #[test]
    fn any_list_of_entries_formatted_as_git_does_parses_back_to_itself(
        entries in prop::collection::vec(any_entry(), 0..12),
    ) {
        let parsed = parse_porcelain(&porcelain(None, &entries));
        prop_assert_eq!(parsed, Status { unborn: false, entries });
    }

    #[test]
    fn with_a_branch_header_first_it_also_says_whether_head_is_unborn(
        entries in prop::collection::vec(any_entry(), 0..12),
        header in prop::sample::select(HEADERS),
    ) {
        let (header, unborn) = header;
        let parsed = parse_porcelain(&porcelain(Some(header), &entries));
        prop_assert_eq!(parsed, Status { unborn, entries });
    }

    #[test]
    fn output_cut_anywhere_keeps_every_whole_entry_before_the_last(
        entries in prop::collection::vec(any_entry(), 1..8),
        cut in any::<prop::sample::Index>(),
    ) {
        let whole = porcelain(Some("## main"), &entries);
        let cut = cut.index(whole.len() + 1);
        let parsed = parse_porcelain(&whole[..cut]);
        prop_assert!(parsed.entries.len() <= entries.len());
        let kept = parsed.entries.len().saturating_sub(1);
        prop_assert_eq!(&parsed.entries[..kept], &entries[..kept]);
    }
}

// The call.

#[test]
fn status_call_lists_the_whole_work_tree_as_nul_separated_porcelain_v1_with_the_branch() {
    let args = status_call().args;
    assert_eq!(args.first().map(String::as_str), Some("status"), "{args:?}");
    for flag in ["--porcelain=v1", "-z", "--branch", "--untracked-files=all"] {
        assert!(args.iter().any(|a| a == flag), "{flag} in {args:?}");
    }
    // No pathspec: the whole work tree, wherever git runs.
    assert!(!args.iter().any(|a| a == "--"), "{args:?}");
}

#[test]
fn the_status_call_asks_for_no_ahead_and_behind_counts() {
    let args = status_call().args;
    assert!(args.iter().any(|a| a == "--no-ahead-behind"), "{args:?}");
}

#[test]
fn a_header_with_different_is_a_branch_with_a_commit_and_the_entries_stay() {
    let output = b"## main...origin/main [different]\0 M a\0RM new\0old\0?? b\0";
    assert_eq!(
        parse_porcelain(output),
        Status {
            unborn: false,
            entries: vec![
                entry(" M", "a"),
                renamed("RM", "new", "old"),
                entry("??", "b")
            ],
        }
    );
}
