//! `blame::parse_incremental` over output captured from a real
//! `git blame --incremental` (git 2.43).
//!
//! `fixtures/mixed.incremental` is the blame of `fixtures/mixed.txt` in a
//! scratch repository with `GIT_CONFIG_GLOBAL=/dev/null`,
//! `GIT_CONFIG_NOSYSTEM=1` and fixed author and committer dates: four
//! commits by `Alice`, `Es<ESC>c` (a raw ESC byte in the name), and a
//! CJK name, then line 7 left uncommitted. Its blocks are not in line
//! order, the third commit appears twice (the second time with the
//! header only), and the first commit is a boundary.
//! `fixtures/three.incremental` is the same for three lines and two
//! commits.

use codeless_git::blame::{BlameRange, CommitKind, parse_incremental};
use proptest::prelude::*;

const MIXED: &[u8] = include_bytes!("fixtures/mixed.incremental");
const THREE: &[u8] = include_bytes!("fixtures/three.incremental");

const THIRD: &str = "5d5cae9e72409df246139c23bcf661c1e64d7d28";
const FIRST: &str = "bac7015669a19e29bb5642500916bb5e14c75111";

fn mixed() -> Vec<BlameRange> {
    parse_incremental(MIXED).expect("git's own output parses")
}

#[test]
fn a_repeated_commit_keeps_its_metadata_on_every_block() {
    let ranges = parse_incremental(THREE).unwrap();
    let alice: Vec<_> = ranges.iter().filter(|r| r.author == "Alice").collect();
    assert_eq!(alice.len(), 2, "lines 1 and 3, in two blocks");
    for r in alice {
        assert_eq!(r.author_time, 1_577_930_645);
        assert_eq!(r.author_zone, 60);
        assert_eq!(r.summary, "first");
        assert_eq!(r.author_mail, "<a@example.com>");
    }
}

#[test]
fn the_mixed_fixture_repeats_a_commit_with_the_header_only() {
    let ranges = mixed();
    let third: Vec<_> = ranges.iter().filter(|r| r.commit == THIRD).collect();
    assert_eq!(third.len(), 2);
    for r in third {
        assert_eq!(r.author, "山田太郎");
        assert_eq!(r.author_time, 1_672_498_799);
        assert_eq!(r.author_zone, 540);
        assert_eq!(
            r.previous,
            Some((
                "5e9cad8ddb5aabc2edb3763a1a3ce6df1977a71f".to_string(),
                "f.txt".to_string()
            ))
        );
    }
}

#[test]
fn a_raw_escape_in_the_author_is_kept_as_git_wrote_it() {
    let ranges = mixed();
    let r = ranges.iter().find(|r| r.start_line == 5).unwrap();
    assert_eq!(r.author, "Es\u{1b}c");
    assert_eq!(r.author_zone, -330);
}

#[test]
fn a_boundary_commit_is_marked_and_the_others_are_not() {
    let ranges = mixed();
    let kinds: Vec<_> = ranges.iter().map(|r| (r.start_line, r.kind)).collect();
    assert_eq!(kinds[0], (1, CommitKind::Boundary));
    assert_eq!(ranges[0].commit, FIRST);
    assert_eq!(ranges[0].author, "Alice");
    // The same commit's later block is a boundary too, by commit id.
    for r in &ranges {
        assert_eq!(r.kind == CommitKind::Boundary, r.commit == FIRST);
    }
}

#[test]
fn the_all_zero_id_is_uncommitted() {
    let ranges = mixed();
    let last = ranges.last().unwrap();
    assert_eq!(last.kind, CommitKind::Uncommitted);
    assert_eq!(last.commit, "0".repeat(40));
    assert_eq!(last.author, "Not Committed Yet");
    assert_eq!(last.start_line, 7);
    assert_eq!(
        ranges
            .iter()
            .filter(|r| r.kind == CommitKind::Uncommitted)
            .count(),
        1
    );
    assert!(
        ranges
            .iter()
            .filter(|r| r.kind == CommitKind::Normal)
            .count()
            >= 3
    );
}

#[test]
fn the_ranges_are_sorted_and_cover_every_line_once() {
    // git printed the blocks in the order it found the commits.
    let text = String::from_utf8_lossy(MIXED);
    let first_header = text.lines().next().unwrap();
    assert!(
        first_header.ends_with(" 7 7 1"),
        "not in line order as captured"
    );
    let ranges = mixed();
    let mut next = 1;
    for r in &ranges {
        assert_eq!(r.start_line, next, "no gap and no overlap");
        next += r.line_count;
    }
    assert_eq!(next - 1, 7);
}

#[test]
fn empty_output_is_no_ranges() {
    assert_eq!(parse_incremental(b"").unwrap(), vec![]);
}

#[test]
fn a_header_with_a_missing_field_names_its_line() {
    let mut text = String::from_utf8_lossy(THREE).into_owned();
    text.push_str(&format!("{FIRST} 4 4\nfilename g.txt\n"));
    let err = parse_incremental(text.as_bytes()).unwrap_err();
    assert_eq!(err.line, text.lines().count() - 1);
    assert_eq!(err.text, format!("{FIRST} 4 4"));
    assert!(err.to_string().contains(&err.line.to_string()));
}

#[test]
fn a_header_with_a_field_that_is_not_a_number_is_an_error() {
    let text = format!("{FIRST} x 1 1\nfilename g.txt\n");
    let err = parse_incremental(text.as_bytes()).unwrap_err();
    assert_eq!(
        (err.line, err.text.as_str()),
        (1, format!("{FIRST} x 1 1").as_str())
    );
}

#[test]
fn input_cut_off_inside_a_block_is_an_error() {
    let cut = &THREE[..THREE.len() - "filename g.txt\n".len()];
    let err = parse_incremental(cut).unwrap_err();
    let lines = String::from_utf8_lossy(cut).lines().count();
    assert_eq!(err.line, lines);
}

#[test]
fn input_cut_off_after_a_header_is_an_error() {
    let text = format!("{FIRST} 1 1 1\n");
    let err = parse_incremental(text.as_bytes()).unwrap_err();
    assert_eq!(err.line, 1);
}

#[test]
fn a_line_before_any_header_is_an_error() {
    let err = parse_incremental(b"author Alice\nfilename x\n").unwrap_err();
    assert_eq!((err.line, err.text.as_str()), (1, "author Alice"));
}

#[test]
fn a_commit_never_seen_in_full_is_an_error() {
    let text = format!("{FIRST} 1 1 1\nfilename g.txt\n");
    let err = parse_incremental(text.as_bytes()).unwrap_err();
    assert_eq!(err.line, 1);
}

#[test]
fn a_bad_time_or_zone_is_an_error() {
    let block = |time: &str, tz: &str| {
        format!(
            "{FIRST} 1 1 1\nauthor A\nauthor-mail <a>\nauthor-time {time}\nauthor-tz {tz}\n\
             committer-time 1\nsummary s\nfilename f\n"
        )
    };
    assert!(parse_incremental(block("1", "+0000").as_bytes()).is_ok());
    assert_eq!(
        parse_incremental(block("soon", "+0000").as_bytes())
            .unwrap_err()
            .line,
        4
    );
    assert_eq!(
        parse_incremental(block("1", "CET").as_bytes())
            .unwrap_err()
            .line,
        5
    );
}

#[test]
fn the_committer_time_is_kept_apart_from_the_author_time() {
    let text = format!(
        "{FIRST} 1 1 1\nauthor A\nauthor-mail <a>\nauthor-time 100\nauthor-tz +0000\n\
         committer-time 200\nsummary s\nfilename f\n"
    );
    let ranges = parse_incremental(text.as_bytes()).unwrap();
    assert_eq!(
        (ranges[0].author_time, ranges[0].committer_time),
        (100, 200)
    );
}

#[test]
fn a_bad_committer_time_is_an_error() {
    let text = format!("{FIRST} 1 1 1\nauthor A\ncommitter-time later\nsummary s\nfilename f\n");
    assert_eq!(parse_incremental(text.as_bytes()).unwrap_err().line, 3);
}

#[test]
fn only_a_full_hex_id_starts_a_header() {
    // Inside a block a line that merely looks like a header is a
    // header-less key, which git blame's parser ignores: a 40-character
    // word that is not hex, and a hex word that is not 40 or 64 long.
    let not_hex = "g".repeat(40);
    for key in [not_hex.as_str(), "deadbeef", &"a".repeat(41)] {
        let text = format!("{FIRST} 1 1 1\nauthor A\n{key} 1 1 1\nsummary s\nfilename f\n");
        let ranges = parse_incremental(text.as_bytes())
            .unwrap_or_else(|e| panic!("{key:?} is no header: {e}"));
        assert_eq!(ranges.len(), 1, "{key:?}");
    }
    // A 64-character id (sha-256 repositories) is one.
    let long = "b".repeat(64);
    let text = format!("{long} 1 1 1\nauthor A\nfilename f\n");
    assert_eq!(parse_incremental(text.as_bytes()).unwrap()[0].commit, long);
}

fn sha(i: usize) -> String {
    format!("{:040x}", i + 1)
}

/// Blocks as git writes them: `(commit, first line, line count)`; the
/// first block of a commit carries its metadata, a later one the
/// `filename` line only.
fn render(blocks: &[(usize, usize, usize)]) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut out = String::new();
    for &(commit, start, count) in blocks {
        out.push_str(&format!("{} {start} {start} {count}\n", sha(commit)));
        if seen.insert(commit) {
            out.push_str(&format!(
                "author A{commit}\nauthor-mail <a{commit}@example.com>\nauthor-time {}\nauthor-tz +0200\n\
                 committer A{commit}\ncommitter-mail <a>\ncommitter-time {}\ncommitter-tz +0200\n\
                 summary s{commit}\n",
                1_000_000 + commit,
                2_000_000 + commit
            ));
        }
        out.push_str("filename f.txt\n");
    }
    out
}

proptest! {
    #[test]
    fn the_line_count_is_the_sum_of_the_num_lines(
        counts in prop::collection::vec((0usize..5, 1usize..20), 0..30),
    ) {
        let mut start = 1;
        let blocks: Vec<_> = counts
            .iter()
            .map(|&(commit, count)| {
                let b = (commit, start, count);
                start += count;
                b
            })
            .collect();
        let ranges = parse_incremental(render(&blocks).as_bytes()).unwrap();
        prop_assert_eq!(ranges.len(), blocks.len());
        prop_assert_eq!(
            ranges.iter().map(|r| r.line_count).sum::<usize>(),
            counts.iter().map(|&(_, c)| c).sum::<usize>()
        );
        for r in &ranges {
            let commit = usize::from_str_radix(&r.commit, 16).unwrap() - 1;
            prop_assert_eq!(&r.author, &format!("A{commit}"));
            prop_assert_eq!(r.author_time, 1_000_000 + commit as i64);
        }
    }

    #[test]
    fn arbitrary_bytes_do_not_panic(bytes in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = parse_incremental(&bytes);
    }
}
