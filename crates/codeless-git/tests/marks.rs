//! `marks::marks` and `marks::runs`: the change marks of a file's
//! lines from the hunks of its diff against `HEAD` (gutter-marks).
//!
//! What every test expects (the story's criterion 1 and its "Adjusted"
//! sections), lines numbered from 1 in the new file:
//!
//! * A *change* is a run of removed and added lines with no context
//!   line between them: what `git diff -U0` makes a hunk of. A hunk
//!   with context holds as many changes as context lines split it into,
//!   and each is marked on its own. In a change of `r` removed and `a`
//!   added lines, the first `min(r, a)` added lines are `changed`, the
//!   rest `added`; with `r > a`, one `removed` mark goes on the line
//!   that follows the change's added lines in the new file (the line
//!   the removed lines stood before), or, past the end of the file, on
//!   its last line. A file of no lines has no marks.
//! * At most one mark a line: when a `removed` mark falls on a line
//!   that is already marked (only at the end of the file), the line
//!   keeps its `changed` or `added` mark.
//! * Git's `@@` convention: a side of length 0 starts at the line
//!   *before* the empty range (`@@ -5 +4,0 @@` removes old line 5,
//!   which stood before new line 5; `@@ -8,0 +8 @@` adds new line 8).
//! * `runs` groups the marks into maximal runs of consecutive lines of
//!   one kind, `start` and `end` included, in line order.
//!
//! The literal outputs are as git 2.43 wrote them in a scratch
//! repository with no configuration (`git diff --no-color [-U0] HEAD --
//! f.txt`), a nine-line file `l1` .. `l9`.

use std::collections::BTreeMap;

use codeless_git::diff::{Hunk, HunkLine, LineKind, parse};
use codeless_git::marks::{Mark, MarkKind, Run, marks, runs};
use proptest::prelude::*;

/// `l2` changed to `L2`, `l5` removed, `new` added after `l8`: one hunk
/// with three changes in it.
const THREE_CHANGES: &str = "diff --git a/f.txt b/f.txt
index aecbbc4..6318129 100644
--- a/f.txt
+++ b/f.txt
@@ -1,9 +1,9 @@
 l1
-l2
+L2
 l3
 l4
-l5
 l6
 l7
 l8
+new
 l9
";

/// The same change with no context: a hunk per change.
const THREE_CHANGES_U0: &str = "diff --git a/f.txt b/f.txt
index aecbbc4..6318129 100644
--- a/f.txt
+++ b/f.txt
@@ -2 +2 @@ l1
-l2
+L2
@@ -5 +4,0 @@ l4
-l5
@@ -8,0 +8 @@ l8
+new
";

/// The file cut to its first three lines: the removed lines are at the
/// end of the new file.
const CUT_AT_THREE: &str = "diff --git a/f.txt b/f.txt
index aecbbc4..cd32683 100644
--- a/f.txt
+++ b/f.txt
@@ -1,9 +1,3 @@
 l1
 l2
 l3
-l4
-l5
-l6
-l7
-l8
-l9
";

/// The file emptied.
const EMPTIED: &str = "diff --git a/f.txt b/f.txt
index aecbbc4..e69de29 100644
--- a/f.txt
+++ b/f.txt
@@ -1,9 +0,0 @@
-l1
-l2
-l3
-l4
-l5
-l6
-l7
-l8
-l9
";

/// A new file of three lines.
const NEW_FILE: &str = "diff --git a/n.txt b/n.txt
new file mode 100644
index 0000000..de98044
--- /dev/null
+++ b/n.txt
@@ -0,0 +1,3 @@
+a
+b
+c
";

fn mark(line: usize, kind: MarkKind) -> Mark {
    Mark { line, kind }
}

fn run(start: usize, end: usize, kind: MarkKind) -> Run {
    Run { start, end, kind }
}

use MarkKind::{Added, Changed, Removed};

#[test]
fn each_change_of_a_hunk_is_marked_on_its_own() {
    let hunks = parse(THREE_CHANGES);
    assert_eq!(hunks.len(), 1);
    assert_eq!(
        marks(&hunks, 9),
        [mark(2, Changed), mark(5, Removed), mark(8, Added)]
    );
}

#[test]
fn hunks_without_context_give_the_same_marks() {
    let hunks = parse(THREE_CHANGES_U0);
    assert_eq!(hunks.len(), 3);
    assert_eq!(
        marks(&hunks, 9),
        [mark(2, Changed), mark(5, Removed), mark(8, Added)]
    );
}

#[test]
fn lines_removed_at_the_end_mark_the_last_line_and_a_file_with_none_left_nothing() {
    assert_eq!(marks(&parse(CUT_AT_THREE), 3), [mark(3, Removed)]);
    assert_eq!(marks(&parse(EMPTIED), 0), []);
}

#[test]
fn a_new_file_is_all_added_and_one_run() {
    let found = marks(&parse(NEW_FILE), 3);
    assert_eq!(found, [mark(1, Added), mark(2, Added), mark(3, Added)]);
    assert_eq!(runs(&found), [run(1, 3, Added)]);
}

#[test]
fn a_change_of_two_removed_and_three_added_lines_is_two_changed_then_one_added() {
    let hunks = vec![Hunk {
        old_start: 1,
        old_len: 2,
        new_start: 1,
        new_len: 3,
        lines: vec![
            line(LineKind::Removed),
            line(LineKind::Removed),
            line(LineKind::Added),
            line(LineKind::Added),
            line(LineKind::Added),
        ],
    }];
    let found = marks(&hunks, 3);
    assert_eq!(found, [mark(1, Changed), mark(2, Changed), mark(3, Added)]);
    assert_eq!(runs(&found), [run(1, 2, Changed), run(3, 3, Added)]);
}

#[test]
fn a_last_line_changed_with_more_removed_after_it_keeps_its_changed_mark() {
    // `a b c` became `a B`: `b` changed, `c` removed after the end.
    let hunks = vec![Hunk {
        old_start: 1,
        old_len: 3,
        new_start: 1,
        new_len: 2,
        lines: vec![
            line(LineKind::Context),
            line(LineKind::Removed),
            line(LineKind::Removed),
            line(LineKind::Added),
        ],
    }];
    assert_eq!(marks(&hunks, 2), [mark(2, Changed)]);
}

#[test]
fn runs_of_the_three_changes_are_one_line_each_and_of_no_marks_none() {
    let found = marks(&parse(THREE_CHANGES), 9);
    assert_eq!(
        runs(&found),
        [run(2, 2, Changed), run(5, 5, Removed), run(8, 8, Added)]
    );
    assert_eq!(runs(&[]), []);
}

fn line(kind: LineKind) -> HunkLine {
    HunkLine {
        kind,
        text: String::from("x"),
    }
}

/// One step from the old file to the new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Keep,
    Remove,
    Add,
}

/// A file's change as a list of steps, and the context lines a hunk
/// takes (0 to 3, `-U0` to git's default): unchanged lines first, then
/// changes of `removed` then `added` lines (git's order), each followed
/// by at least one unchanged line, but the last, which may end the
/// file.
fn script() -> impl Strategy<Value = (Vec<Op>, usize)> {
    (
        0usize..5,
        prop::collection::vec((0usize..4, 0usize..4, 1usize..8), 0..6),
        0usize..5,
        0usize..=3,
    )
        .prop_map(|(lead, changes, tail, context)| {
            let mut ops = vec![Op::Keep; lead];
            let count = changes.len();
            for (i, (removed, added, keep)) in changes.into_iter().enumerate() {
                let added = if removed + added == 0 { 1 } else { added };
                ops.extend(std::iter::repeat_n(Op::Remove, removed));
                ops.extend(std::iter::repeat_n(Op::Add, added));
                let keep = if i + 1 == count { tail } else { keep };
                ops.extend(std::iter::repeat_n(Op::Keep, keep));
            }
            (ops, context)
        })
}

/// The hunks git prints for `ops` with `context` lines of context:
/// each change with up to `context` unchanged lines on each side, two
/// changes whose context meets or overlaps in one hunk; each side's
/// start by git's convention.
fn hunks_of(ops: &[Op], context: usize) -> Vec<Hunk> {
    let changed: Vec<usize> = (0..ops.len()).filter(|&i| ops[i] != Op::Keep).collect();
    let included = |i: usize| changed.iter().any(|&c| c.abs_diff(i) <= context);
    let mut hunks = Vec::new();
    let mut i = 0;
    while i < ops.len() {
        if !included(i) {
            i += 1;
            continue;
        }
        let start = i;
        while i < ops.len() && included(i) {
            i += 1;
        }
        let before = &ops[..start];
        let span = &ops[start..i];
        let old_before = before.iter().filter(|o| **o != Op::Add).count();
        let new_before = before.iter().filter(|o| **o != Op::Remove).count();
        let old_len = span.iter().filter(|o| **o != Op::Add).count();
        let new_len = span.iter().filter(|o| **o != Op::Remove).count();
        let side_start = |before: usize, len: usize| if len > 0 { before + 1 } else { before };
        hunks.push(Hunk {
            old_start: side_start(old_before, old_len),
            old_len,
            new_start: side_start(new_before, new_len),
            new_len,
            lines: span
                .iter()
                .map(|op| {
                    line(match op {
                        Op::Keep => LineKind::Context,
                        Op::Remove => LineKind::Removed,
                        Op::Add => LineKind::Added,
                    })
                })
                .collect(),
        });
    }
    hunks
}

fn strength(kind: MarkKind) -> u8 {
    match kind {
        Changed => 3,
        Added => 2,
        Removed => 1,
    }
}

/// The marks the story's rules give `ops`, read from the steps
/// themselves rather than from hunks.
fn expected(ops: &[Op]) -> Vec<Mark> {
    let lines = ops.iter().filter(|o| **o != Op::Remove).count();
    let mut by_line: BTreeMap<usize, MarkKind> = BTreeMap::new();
    let mut put = |line: usize, kind: MarkKind| {
        let keep = by_line
            .get(&line)
            .is_some_and(|held| strength(*held) >= strength(kind));
        if !keep {
            by_line.insert(line, kind);
        }
    };
    // The new file's lines before the step at hand.
    let mut new = 0;
    let mut i = 0;
    while i < ops.len() {
        if ops[i] == Op::Keep {
            new += 1;
            i += 1;
            continue;
        }
        let (mut removed, mut added) = (0, 0);
        while i < ops.len() && ops[i] != Op::Keep {
            match ops[i] {
                Op::Remove => removed += 1,
                _ => added += 1,
            }
            i += 1;
        }
        for k in 0..added {
            put(new + 1 + k, if k < removed { Changed } else { Added });
        }
        new += added;
        if removed > added && lines > 0 {
            put((new + 1).min(lines), Removed);
        }
    }
    by_line
        .into_iter()
        .map(|(line, kind)| Mark { line, kind })
        .collect()
}

proptest! {
    #[test]
    fn marks_follow_the_rules_for_any_hunk_list((ops, context) in script()) {
        let hunks = hunks_of(&ops, context);
        let lines = ops.iter().filter(|o| **o != Op::Remove).count();
        let found = marks(&hunks, lines);

        prop_assert_eq!(&found, &expected(&ops), "hunks {:?}", hunks);
        // One mark for each added line of the new file, `changed` or
        // `added`.
        let added = ops.iter().filter(|o| **o == Op::Add).count();
        let marked = found.iter().filter(|m| m.kind != Removed).count();
        prop_assert_eq!(marked, added);
        // No mark beyond the file, at most one a line, in line order.
        prop_assert!(found.iter().all(|m| (1..=lines).contains(&m.line)), "{:?}", found);
        prop_assert!(found.windows(2).all(|w| w[0].line < w[1].line), "{:?}", found);
    }

    #[test]
    fn runs_are_the_marks_grouped_in_maximal_runs((ops, context) in script()) {
        let lines = ops.iter().filter(|o| **o != Op::Remove).count();
        let found = marks(&hunks_of(&ops, context), lines);
        let grouped = runs(&found);

        let expanded: Vec<Mark> = grouped
            .iter()
            .flat_map(|r| (r.start..=r.end).map(move |line| Mark { line, kind: r.kind }))
            .collect();
        prop_assert_eq!(&expanded, &found);
        prop_assert!(grouped.iter().all(|r| r.start <= r.end), "{:?}", grouped);
        // Maximal: two runs that touch differ in kind.
        prop_assert!(
            grouped
                .windows(2)
                .all(|w| w[0].end < w[1].start && (w[0].end + 1 < w[1].start || w[0].kind != w[1].kind)),
            "{:?}",
            grouped
        );
        // The property must see something to group.
        prop_assert_eq!(found.is_empty(), ops.iter().all(|o| *o == Op::Keep) || lines == 0);
    }
}
