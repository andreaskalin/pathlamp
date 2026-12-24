//! Re-anchoring: a position of an old revision found again in the new
//! one, by exact offset, then snippet, then heading, then line.

use pathlamp_model::{Location, View};
use pathlamp_nav::{Heading, Stage, anchor_of, re_anchor, re_anchor_location};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

/// The headings of `text` as a test sees them: every line that starts
/// with `#`, its slug the rest of the line, lower-cased and trimmed.
fn headings(text: &str) -> Vec<Heading> {
    let mut offset = 0;
    let mut found = Vec::new();
    for line in text.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix('#') {
            found.push(Heading {
                slug: rest.trim_start_matches('#').trim().to_lowercase(),
                offset,
            });
        }
        offset += line.len();
    }
    found
}

/// Re-anchors `offset` from `old` to `new` with the headings of each.
fn moved(old: &str, new: &str, offset: usize) -> (usize, Stage) {
    re_anchor(
        &store(old),
        &store(new),
        &headings(old),
        &headings(new),
        offset,
    )
}

fn location_at(text: &str, offset: usize, top_line: Option<usize>) -> Location {
    let pos = store(text).offset_to_pos(offset).unwrap();
    let mut location = Location::new("/d.md", pos);
    location.view = top_line.map(|top_line| View {
        top_line,
        hscroll: 4,
        ..View::default()
    });
    location
}

const OLD: &str =
    "# Intro\n\nalpha\n\n## Target\n\nthe anchored sentence here\n\n## After\n\nmore\n";

// Stage 1 and 2: the text survives.

#[test]
fn lines_inserted_above_re_anchor_by_snippet_to_the_same_text_and_move_the_view() {
    let new = "# Intro\n\none\ntwo\nthree\n\nalpha\n\n## Target\n\nthe anchored sentence here\n\n## After\n\nmore\n";
    let offset = OLD.find("anchored").unwrap();
    assert_eq!(
        moved(OLD, new, offset),
        (new.find("anchored").unwrap(), Stage::Snippet)
    );

    let old_location = location_at(OLD, offset, Some(5));
    let (location, _) = re_anchor_location(
        &store(OLD),
        &store(new),
        &headings(OLD),
        &headings(new),
        &old_location,
    );
    assert_eq!(location.path, "/d.md");
    assert_eq!(location.pos.offset, new.find("anchored").unwrap());
    assert_eq!(location.pos.line, old_location.pos.line + 4);
    assert_eq!(location.pos.col, old_location.pos.col);
    assert_eq!(
        location.view,
        Some(View {
            top_line: 9,
            hscroll: 4,
            ..View::default()
        }),
        "the top line moves by the inserted lines, hscroll is kept"
    );
    let anchor = location.anchor.expect("the anchor it was found by");
    assert_eq!(anchor.snippet, "the anchored sentence here");
    assert_eq!(anchor.heading_slug.as_deref(), Some("target"));
}

#[test]
fn an_offset_whose_surrounding_bytes_are_unchanged_stays_by_exact_match() {
    let offset = OLD.find("anchored").unwrap();
    assert_eq!(moved(OLD, OLD, offset), (offset, Stage::Exact));
    let long = format!(
        "# Intro\n\n{}\n\n{}\n\n## Target\n\nthe anchored one\n\n{}\n",
        "x".repeat(80),
        "p".repeat(70),
        "q".repeat(70)
    );
    let replaced = long.replacen(&"x".repeat(80), &"y".repeat(80), 1);
    let offset = long.find("anchored").unwrap();
    assert_eq!(moved(&long, &replaced, offset), (offset, Stage::Exact));
    let appended = format!("{long}far below\n");
    assert_eq!(moved(&long, &appended, offset), (offset, Stage::Exact));
    let near = long.replacen("anchored one\n", "anchored one\nnear\n", 1);
    assert_eq!(moved(&long, &near, offset).1, Stage::Snippet);
}

#[test]
fn an_offset_at_the_very_end_stays_exact_only_when_the_new_text_ends_there_too() {
    let offset = OLD.len();
    assert_eq!(moved(OLD, OLD, offset), (offset, Stage::Exact));
    let longer = format!("{OLD}tail\n");
    assert_ne!(moved(OLD, &longer, offset).1, Stage::Exact);
}

#[test]
fn an_offset_on_an_empty_line_re_anchors_to_the_same_empty_line() {
    let old = "# A\n\nfirst words\n\n\nsecond words\n";
    let new = "# A\n\ninserted\n\nfirst words\n\n\nsecond words\n";
    // The empty line after `first words`.
    let offset = old.find("first words\n").unwrap() + "first words\n".len();
    let expected = new.find("first words\n").unwrap() + "first words\n".len();
    assert_eq!(moved(old, new, offset), (expected, Stage::Snippet));
}

#[test]
fn an_offset_in_a_line_s_leading_whitespace_re_anchors_inside_it() {
    let old = "fn main() {\n    let answer = 42;\n}\n";
    let new = "// a comment\nfn main() {\n    let answer = 42;\n}\n";
    let offset = old.find("    let").unwrap() + 2;
    let expected = new.find("    let").unwrap() + 2;
    assert_eq!(moved(old, new, offset), (expected, Stage::Snippet));
}

#[test]
fn a_snippet_found_again_with_other_whitespace_around_it_lands_inside_the_snippet() {
    let old = "fn main() {\n    let answer = 42;\n}\n";
    let new = "// a comment\nfn main() {\nlet answer = 42;\n}\n";
    let offset = old.find("    let").unwrap() + 2;
    assert_eq!(
        moved(old, new, offset),
        (new.find("let answer").unwrap(), Stage::Snippet)
    );
}

#[test]
fn an_offset_in_trailing_whitespace_that_is_gone_clamps_to_the_snippet_s_end() {
    // `abc` starts at 2 and ends at 5; the offset is one space past it.
    let old = "x\nabc  \n";
    let new = "y\nzz\nabc\n";
    let found = new.find("abc").unwrap();
    assert_eq!(moved(old, new, 6), (found + 3, Stage::Snippet));
}

#[test]
fn an_offset_at_either_edge_of_the_snippet_keeps_its_place_in_it() {
    let old = "x\n  abc  \n";
    let new = "y\nzz\nabc\n";
    let found = new.find("abc").unwrap();
    let start = old.find("abc").unwrap();
    assert_eq!(moved(old, new, start), (found, Stage::Snippet));
    assert_eq!(moved(old, new, start + 3), (found + 3, Stage::Snippet));
}

// Stage 3: the text is gone, its heading is not.

#[test]
fn deleted_text_under_a_surviving_heading_falls_back_to_the_heading() {
    let new = "# Intro\n\nalpha\nbeta\n\n## Target\n\nrewritten entirely\n\n## After\n\nmore\n";
    let offset = OLD.find("anchored").unwrap();
    let heading = new.find("## Target").unwrap();
    assert_eq!(moved(OLD, new, offset), (heading, Stage::Heading));

    let (location, _) = re_anchor_location(
        &store(OLD),
        &store(new),
        &headings(OLD),
        &headings(new),
        &location_at(OLD, offset, None),
    );
    assert_eq!(location.pos, store(new).offset_to_pos(heading).unwrap());
    assert_eq!(location.view, None);
    assert_eq!(
        location.anchor.unwrap().heading_slug.as_deref(),
        Some("target")
    );
}

#[test]
fn a_snippet_found_twice_is_the_one_whose_neighbours_match() {
    let new = "# Intro\n\nalpha\n\nthe anchored sentence here\n\n## Target\n\nthe anchored sentence here\n\n## After\n\nmore\n";
    let offset = OLD.find("anchored").unwrap();
    assert_eq!(
        moved(OLD, new, offset),
        (new.rfind("anchored").unwrap(), Stage::Snippet)
    );
}

#[test]
fn a_snippet_found_twice_with_no_neighbour_in_common_falls_back_to_the_heading() {
    let new = "# Intro\n\nbefore one\nthe anchored sentence here\nafter one\n\n## Target\nbefore two\nthe anchored sentence here\nafter two\n";
    let offset = OLD.find("anchored").unwrap();
    assert_eq!(
        moved(OLD, new, offset),
        (new.find("## Target").unwrap(), Stage::Heading)
    );
}

// Stage 4: nothing survives but the line number.

#[test]
fn with_neither_text_nor_heading_left_it_falls_back_to_the_old_line_number() {
    let offset = OLD.find("anchored").unwrap();
    let line = store(OLD).offset_to_pos(offset).unwrap().line;
    let new: String = (1..=20).map(|n| format!("row {n}\n")).collect();
    let expected = store(&new)
        .resolve(&pathlamp_text::PosSpec::at_line_col(line, 1))
        .unwrap()
        .offset;
    assert_eq!(moved(OLD, &new, offset), (expected, Stage::Line));
}

#[test]
fn a_new_text_shorter_than_the_old_line_falls_back_to_its_last_line() {
    let offset = OLD.find("anchored").unwrap();
    let new = "row 1\nrow 2\nrow 3";
    assert_eq!(
        moved(OLD, new, offset),
        (new.find("row 3").unwrap(), Stage::Line)
    );
    assert_eq!(moved(OLD, "", offset), (0, Stage::Line));
}

#[test]
fn a_heading_slug_that_did_not_survive_falls_through_to_the_line() {
    let new = "# Intro\n\nalpha\n\n## Renamed\n\nrewritten\n\n## After\n\nmore\n";
    let offset = OLD.find("anchored").unwrap();
    let line = store(OLD).offset_to_pos(offset).unwrap().line;
    let expected = store(new)
        .resolve(&pathlamp_text::PosSpec::at_line_col(line, 1))
        .unwrap()
        .offset;
    assert_eq!(moved(OLD, new, offset), (expected, Stage::Line));
}

// The anchor.

#[test]
fn the_anchor_is_the_trimmed_line_and_the_last_heading_at_or_before_the_offset() {
    let old = store(OLD);
    let hs = headings(OLD);
    let anchor = anchor_of(&old, &hs, OLD.find("sentence").unwrap());
    assert_eq!(anchor.snippet, "the anchored sentence here");
    assert_eq!(anchor.heading_slug.as_deref(), Some("target"));
    let on_heading = anchor_of(&old, &hs, OLD.find("## After").unwrap());
    assert_eq!(on_heading.heading_slug.as_deref(), Some("after"));
    assert_eq!(on_heading.snippet, "## After");
    let before_any = anchor_of(&store("text\n# H\n"), &headings("text\n# H\n"), 0);
    assert_eq!(before_any.heading_slug, None);
    assert_eq!(before_any.snippet, "text");
}

#[test]
fn an_empty_line_takes_the_nearest_non_empty_line_above_or_nothing() {
    let text = "  words  \n\n   \n";
    let offset = text.find("\n\n").unwrap() + 2;
    assert_eq!(anchor_of(&store(text), &[], offset).snippet, "words");
    assert_eq!(anchor_of(&store("\n\nx"), &[], 1).snippet, "");
}

#[test]
fn the_snippet_is_cut_to_120_bytes_on_a_character_boundary() {
    let line = "é".repeat(100);
    let snippet = anchor_of(&store(&line), &[], 0).snippet;
    assert_eq!(snippet, "é".repeat(60));
    let line = format!("a{}", "é".repeat(100));
    let snippet = anchor_of(&store(&line), &[], 0).snippet;
    assert_eq!(snippet.len(), 119);
}

// The property.

/// Strings of letters, an `é` and spaces, `min` to `max` characters.
fn filler(min: usize, max: usize) -> impl Strategy<Value = String> {
    prop::string::string_regex(&format!("[a-zé ]{{{min},{max}}}")).unwrap()
}

/// Lines of filler, each ended by a newline.
fn lines(max: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(filler(0, 30), 0..max)
        .prop_map(|lines| lines.into_iter().map(|l| l + "\n").collect())
}

/// One line of at least 64 bytes, to keep an edit away from the offset.
fn padding() -> impl Strategy<Value = String> {
    filler(64, 80).prop_map(|l| l + "\n")
}

#[derive(Debug, Clone)]
enum Edit {
    Insert(String),
    Delete,
    Replace(String),
}

/// An edit of `region`, which is either the part before the padding
/// above the anchored line or the part after the padding below it.
fn edit() -> impl Strategy<Value = (bool, prop::sample::Index, prop::sample::Index, Edit)> {
    let text = || prop::string::string_regex("[a-zé \n]{0,40}").unwrap();
    (
        any::<bool>(),
        any::<prop::sample::Index>(),
        any::<prop::sample::Index>(),
        prop_oneof![
            text().prop_map(Edit::Insert),
            Just(Edit::Delete),
            text().prop_map(Edit::Replace),
        ],
    )
}

fn boundaries(text: &str) -> Vec<usize> {
    text.char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .collect()
}

fn apply(region: &str, a: prop::sample::Index, b: prop::sample::Index, edit: &Edit) -> String {
    let bounds = boundaries(region);
    let (mut start, mut end) = (*a.get(&bounds), *b.get(&bounds));
    if start > end {
        std::mem::swap(&mut start, &mut end);
    }
    match edit {
        Edit::Insert(text) => format!("{}{text}{}", &region[..start], &region[start..]),
        Edit::Delete => format!("{}{}", &region[..start], &region[end..]),
        Edit::Replace(text) => format!("{}{text}{}", &region[..start], &region[end..]),
    }
}

proptest! {
    /// The anchored line holds the one `Z` of the text, so its snippet
    /// is unique; it is at most 49 bytes, so the 64 bytes on either side
    /// of any offset in it cover it whole; the padding keeps the edit
    /// more than 64 bytes away and off its line.
    #[test]
    fn an_edit_away_from_the_offset_and_its_line_lands_on_the_same_text(
        above in lines(6),
        pad_above in padding(),
        left in filler(0, 12),
        right in filler(0, 12),
        pad_below in padding(),
        below in lines(6),
        at in any::<prop::sample::Index>(),
        (in_above, a, b, change) in edit(),
    ) {
        let line = format!("{left}Z{right}");
        let old = format!("{above}{pad_above}{line}\n{pad_below}{below}");
        let line_start = above.len() + pad_above.len();
        let offset = line_start + *at.get(&boundaries(&line));
        let new = if in_above {
            format!("{}{pad_above}{line}\n{pad_below}{below}", apply(&above, a, b, &change))
        } else {
            format!("{above}{pad_above}{line}\n{pad_below}{}", apply(&below, a, b, &change))
        };
        let (found, stage) = moved(&old, &new, offset);
        prop_assert!(store(&new).offset_to_pos(found).is_ok(), "{found} in {new:?}");
        let before = offset - line_start;
        let start = found.checked_sub(before);
        let same = start.and_then(|s| new.get(s..s + line.len()));
        prop_assert_eq!(same, Some(line.as_str()), "stage {:?}", stage);
        prop_assert!(matches!(stage, Stage::Exact | Stage::Snippet));
    }
}

// The stage of the place, as `doc.reload` reports it.

fn stage_of_location(old: &str, new: &str, offset: usize) -> Stage {
    re_anchor_location(
        &store(old),
        &store(new),
        &headings(old),
        &headings(new),
        &location_at(old, offset, Some(3)),
    )
    .1
}

#[test]
fn re_anchor_location_returns_the_stage_of_the_place() {
    let offset = OLD.find("anchored").unwrap();
    assert_eq!(stage_of_location(OLD, OLD, offset), Stage::Exact);
    let inserted = format!("one\ntwo\n{OLD}");
    assert_eq!(stage_of_location(OLD, &inserted, offset), Stage::Snippet);
    let rewritten = OLD.replace("the anchored sentence here", "rewritten entirely");
    assert_eq!(stage_of_location(OLD, &rewritten, offset), Stage::Heading);
    let flat = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\n";
    assert_eq!(stage_of_location(OLD, flat, offset), Stage::Line);
}

#[test]
fn the_stage_is_that_of_the_place_not_of_the_top_line() {
    let offset = OLD.find("anchored").unwrap();
    let new = format!("one\ntwo\n{OLD}");
    let mut old_location = location_at(OLD, offset, Some(1));
    old_location.view = Some(View {
        top_line: 1,
        hscroll: 0,
        ..View::default()
    });
    let (_, stage) = re_anchor_location(
        &store(OLD),
        &store(&new),
        &headings(OLD),
        &headings(&new),
        &old_location,
    );
    assert_eq!(stage, Stage::Snippet);
}

#[test]
fn the_stages_are_named_exact_text_heading_line() {
    assert_eq!(Stage::Exact.name(), "exact");
    assert_eq!(Stage::Snippet.name(), "text");
    assert_eq!(Stage::Heading.name(), "heading");
    assert_eq!(Stage::Line.name(), "line");
}

// Stage 2 counts whole lines only.

fn numbered(prefix: &str, count: usize) -> String {
    (1..=count).map(|n| format!("{prefix} {n}\n\n")).collect()
}

#[test]
fn a_line_that_is_a_prefix_of_other_lines_is_still_found_at_the_top_of_a_rewrite() {
    let old = format!("{}tail\n", numbered("inserted", 40));
    let new = format!("{}{old}", numbered("inserted line", 40));
    let (found, stage) = moved(&old, &new, 0);
    assert_eq!(found, new.find("inserted 1\n").unwrap());
    assert_eq!(stage, Stage::Snippet);
}

#[test]
fn a_snippet_inside_a_longer_line_is_not_an_occurrence() {
    let old = "# Intro\n\nalpha\n\nbeta\n";
    // None of them where the line itself, changed, is looked for: on its old
    // number and beside the lines that are kept.
    let new = "# Intro\n\none\nxalphax\nthe alpha is here\nalpha beta\nfive\n\nbeta\n";
    let offset = old.find("alpha").unwrap();
    let (_, stage) = moved(old, new, offset);
    assert_ne!(stage, Stage::Snippet);
}

#[test]
fn a_whole_line_counts_through_indentation_and_trailing_whitespace() {
    let old = "# Intro\n\nthe place\n\nmore\n";
    let new = "# Intro\n\nthe place here\n\n   the place \r\n\nmore\n";
    let offset = old.find("the place").unwrap();
    let (found, stage) = moved(old, new, offset);
    assert_eq!(stage, Stage::Snippet);
    assert_eq!(found, new.find("the place \r").unwrap());
}

#[test]
fn a_long_line_cut_by_the_snippet_limit_is_found_by_its_start() {
    let long = "w".repeat(200);
    let old = format!("{long}\n\nB\n");
    let new = format!("one\ntwo\n{long}\n\nB\n");
    let (found, stage) = moved(&old, &new, 5);
    assert_eq!(
        (found, stage),
        (new.find(&long).unwrap() + 5, Stage::Snippet)
    );
}

#[test]
fn of_two_whole_line_occurrences_the_one_with_the_same_neighbours_is_found() {
    let old = "# Intro\n\nsame\n";
    let new = "# Intro\n\nsame\n\nsame\n";
    let (found, stage) = moved(old, new, old.find("same").unwrap());
    assert_eq!((found, stage), (new.find("same").unwrap(), Stage::Snippet));
}

proptest! {
    /// Lines that extend the snippet on either side never count: the
    /// one whole line is found, wherever the extended ones lie.
    #[test]
    fn lines_that_only_contain_the_snippet_are_not_occurrences(
        before in prop::collection::vec("[a-c]{1,5}", 0..4),
        after in prop::collection::vec("[a-c]{1,5}", 0..4),
        at in 0usize..4,
    ) {
        let old = "pre\n\nQ line\n\npost\n".to_owned();
        let mut lines: Vec<String> = Vec::new();
        for (i, extra) in before.iter().enumerate() {
            lines.push(format!("{extra}Q line"));
            lines.push(format!("Q line{extra}"));
            lines.push(format!("x{i} Q line y"));
        }
        for extra in &after {
            lines.push(format!("Q line {extra}"));
        }
        let whole = at.min(lines.len());
        lines.insert(whole, "Q line".to_owned());
        let new = format!("top\n{}", lines.iter().map(|l| format!("{l}\n")).collect::<String>());
        let offset = old.find("Q line").unwrap();
        let (found, stage) = moved(&old, &new, offset);
        prop_assert_eq!(stage, Stage::Snippet);
        prop_assert_eq!(&new[found..found + 6], "Q line");
        prop_assert!(new[..found].ends_with('\n') && new[found..].starts_with("Q line\n"));
    }
}

// A blank or repeated line is found again by the lines around it
// (reanchor-repeated-line).
//
// The rule: of the occurrences of the line in the new text, the one whose
// neighbours above and below agree with the old text's best is taken. The
// tests below only ask for an exact line where the surrounding lines
// identify it: the line and its existing neighbours (the one above unless
// it is the first line, the one below unless it is the last) occur
// together exactly once in the new text. They never ask for the answer of
// a tie, which the story leaves to the place nearest the old one.

/// The byte offset where 0-based line `index` of `lines` starts.
fn start_of(lines: &[String], index: usize) -> usize {
    lines[..index].iter().map(|l| l.len() + 1).sum()
}

fn joined_lines(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// The 0-based lines of `new` that equal `old[at]` and whose neighbours
/// equal the ones `old[at]` has (where it has one).
fn identified(old: &[String], new: &[String], at: usize) -> Vec<usize> {
    (0..new.len())
        .filter(|&k| {
            new[k] == old[at]
                && (at == 0 || (k > 0 && new[k - 1] == old[at - 1]))
                && (at + 1 == old.len() || (k + 1 < new.len() && new[k + 1] == old[at + 1]))
        })
        .collect()
}

/// Re-anchors the offset `col` bytes into line `at` of `old` to `new`,
/// where the line is `expected` in `new`, and asserts it lands there by
/// text (or by exact match), with an assertion message naming `what`.
fn assert_stays(
    old: &[String],
    new: &[String],
    at: usize,
    col: usize,
    expected: usize,
    what: &str,
) {
    assert_eq!(
        identified(old, new, at),
        vec![expected],
        "{what}: the premise, the line and its neighbours occur once in the new text"
    );
    let (old_text, new_text) = (joined_lines(old), joined_lines(new));
    let offset = start_of(old, at) + col;
    let (found, stage) = moved(&old_text, &new_text, offset);
    assert_eq!(
        found,
        start_of(new, expected) + col,
        "{what}: line {} col {col} of {old_text:?} in {new_text:?}, stage {stage:?}",
        at + 1
    );
    assert!(
        matches!(stage, Stage::Exact | Stage::Snippet),
        "{what}: stage {stage:?}"
    );
}

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| (*l).to_owned()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    InsertTop,
    RemoveTop,
    ChangeTop,
    InsertBottom,
    RemoveBottom,
    ChangeBottom,
}

/// The edits tried: each alone, and some on both sides at once.
const OP_SETS: [&[Op]; 9] = [
    &[Op::InsertTop],
    &[Op::RemoveTop],
    &[Op::ChangeTop],
    &[Op::InsertBottom],
    &[Op::RemoveBottom],
    &[Op::ChangeBottom],
    &[Op::InsertTop, Op::RemoveBottom],
    &[Op::RemoveTop, Op::InsertBottom],
    &[Op::ChangeTop, Op::ChangeBottom],
];

/// `lines` with the edits applied at the very top (line 1) and the very
/// bottom, and where 0-based line `at` is afterwards.
fn edited(lines: &[String], at: usize, ops: &[Op]) -> (Vec<String>, usize) {
    let mut new = lines.to_vec();
    let mut at = at;
    for op in ops {
        match op {
            Op::InsertTop => {
                new.splice(0..0, owned(&["added above 1", "added above 2"]));
                at += 2;
            }
            Op::RemoveTop => {
                new.remove(0);
                at -= 1;
            }
            Op::ChangeTop => new[0] = "changed above".to_owned(),
            Op::InsertBottom => new.extend(owned(&["added below 1", "added below 2"])),
            Op::RemoveBottom => {
                new.pop();
            }
            Op::ChangeBottom => *new.last_mut().unwrap() = "changed below".to_owned(),
        }
    }
    (new, at)
}

/// Every edit of `allowed` (and those of the sets made only of them) in
/// turn: line `at` of `lines`, `col` bytes in, stays on its own line.
/// `lines` must have the line repeated, and be such that the line and its
/// neighbours stay identifying under each edit.
fn stays_under_edits(lines: &[&str], at: usize, col: usize, allowed: &[Op]) {
    let old = owned(lines);
    let line = &old[at];
    assert!(
        old.iter().filter(|l| *l == line).count() > 1,
        "the premise: the line {line:?} is repeated"
    );
    for ops in OP_SETS
        .iter()
        .filter(|s| s.iter().all(|o| allowed.contains(o)))
    {
        let (new, new_at) = edited(&old, at, ops);
        assert_stays(&old, &new, at, col, new_at, &format!("{ops:?}"));
    }
}

const TOP_AND_BOTTOM: [Op; 6] = [
    Op::InsertTop,
    Op::RemoveTop,
    Op::ChangeTop,
    Op::InsertBottom,
    Op::RemoveBottom,
    Op::ChangeBottom,
];

#[test]
fn a_blank_line_after_a_repeated_line_stays_on_itself_when_lines_are_inserted_above() {
    // The blank line after the second `item`: the first has one too.
    let old = owned(&["one", "item", "", "B", "item", "", "C", "end"]);
    let new = owned(&["x", "y", "one", "item", "", "B", "item", "", "C", "end"]);
    assert_stays(&old, &new, 5, 0, 7, "two lines inserted above");
}

#[test]
fn a_blank_line_stays_on_itself_under_edits_above_and_below() {
    let lines = [
        "top 1", "top 2", "top 3", "item", "", "B", "item", "", "C", "bottom 1", "bottom 2",
        "bottom 3",
    ];
    stays_under_edits(&lines, 7, 0, &TOP_AND_BOTTOM);
    stays_under_edits(&lines, 4, 0, &TOP_AND_BOTTOM);
}

#[test]
fn the_middle_blank_line_of_a_run_of_three_stays_on_itself() {
    let lines = [
        "top 1", "top 2", "top 3", "alpha", "", "", "", "omega", "", "beta", "bottom 1",
        "bottom 2", "bottom 3",
    ];
    stays_under_edits(&lines, 5, 0, &TOP_AND_BOTTOM);
}

#[test]
fn a_lone_closing_brace_stays_on_itself_under_edits_above_and_below() {
    let lines = [
        "fn a() {",
        "    if x {",
        "        one();",
        "    }",
        "}",
        "",
        "fn b() {",
        "    if y {",
        "        two();",
        "    }",
        "}",
        "// after b, which tells its outer brace from that of a",
        "fn c() {",
        "    three();",
        "}",
    ];
    // The inner `}` of `b`, with the cursor on the brace itself, and its
    // outer one.
    stays_under_edits(&lines, 9, 4, &TOP_AND_BOTTOM);
    stays_under_edits(&lines, 10, 0, &TOP_AND_BOTTOM);
}

#[test]
fn one_of_several_equal_list_items_stays_on_itself_under_edits_above_and_below() {
    let lines = [
        "top 1", "top 2", "top 3", "- item", "- item", "- item", "bottom 1", "bottom 2", "bottom 3",
    ];
    for at in [3, 4, 5] {
        stays_under_edits(&lines, at, 2, &TOP_AND_BOTTOM);
    }
}

#[test]
fn an_item_of_the_second_of_two_equal_lists_stays_on_itself() {
    let lines = [
        "top 1", "top 2", "top 3", "## One", "- item", "- other", "", "## Two", "- item",
        "- other", "bottom 1", "bottom 2", "bottom 3",
    ];
    stays_under_edits(&lines, 8, 0, &TOP_AND_BOTTOM);
    stays_under_edits(&lines, 4, 0, &TOP_AND_BOTTOM);
}

#[test]
fn the_first_line_of_the_file_stays_when_it_is_repeated_and_lines_change_below() {
    let lines = [
        "}",
        "first body",
        "x",
        "}",
        "y",
        "z",
        "}",
        "w",
        "bottom 1",
        "bottom 2",
    ];
    let allowed = [
        Op::InsertTop,
        Op::InsertBottom,
        Op::RemoveBottom,
        Op::ChangeBottom,
    ];
    stays_under_edits(&lines, 0, 0, &allowed);
}

#[test]
fn the_last_line_of_the_file_stays_when_it_is_repeated_and_lines_change_above() {
    let lines = ["top 1", "top 2", "}", "a", "}", "b", "}", "last body", "}"];
    let allowed = [
        Op::InsertTop,
        Op::RemoveTop,
        Op::ChangeTop,
        Op::InsertBottom,
    ];
    stays_under_edits(&lines, 8, 0, &allowed);
}

#[test]
fn a_blank_first_line_and_a_blank_last_line_stay_on_themselves() {
    let first = [
        "",
        "first body",
        "",
        "x",
        "",
        "y",
        "",
        "w",
        "bottom 1",
        "bottom 2",
    ];
    let allowed = [
        Op::InsertTop,
        Op::InsertBottom,
        Op::RemoveBottom,
        Op::ChangeBottom,
    ];
    stays_under_edits(&first, 0, 0, &allowed);
    let last = ["top 1", "top 2", "", "a", "", "b", "", "last body", ""];
    let allowed = [
        Op::InsertTop,
        Op::RemoveTop,
        Op::ChangeTop,
        Op::InsertBottom,
    ];
    stays_under_edits(&last, 8, 0, &allowed);
}

// The line itself removed: a neighbour, not a twin far away.

/// The 1-based line of `found` in `text`.
fn line_of(text: &str, found: usize) -> usize {
    text[..found].matches('\n').count() + 1
}

#[test]
fn a_removed_lone_brace_goes_to_a_neighbour_not_to_its_twin_far_below() {
    let mut old = owned(&["top 1", "top 2", "alpha();", "}", "omega();"]);
    old.extend((1..=30).map(|n| format!("filler {n}")));
    old.extend(owned(&["beta();", "}", "tail"]));
    let mut new = old.clone();
    new.remove(3);
    let (old_text, new_text) = (joined_lines(&old), joined_lines(&new));
    let (found, stage) = moved(&old_text, &new_text, start_of(&old, 3));
    let line = line_of(&new_text, found);
    assert!(
        (3..=4).contains(&line),
        "the neighbours are lines 3 (alpha) and 4 (omega); landed on line {line} by {stage:?}"
    );
}

#[test]
fn a_removed_list_item_goes_to_a_neighbour_not_to_an_equal_item_far_below() {
    let mut old = owned(&["top 1", "top 2", "intro", "- item", "outro"]);
    old.extend((1..=30).map(|n| format!("filler {n}")));
    old.extend(owned(&["- item", "tail"]));
    let mut new = old.clone();
    new.remove(3);
    let (old_text, new_text) = (joined_lines(&old), joined_lines(&new));
    let (found, stage) = moved(&old_text, &new_text, start_of(&old, 3));
    let line = line_of(&new_text, found);
    assert!(
        (3..=4).contains(&line),
        "the neighbours are lines 3 (intro) and 4 (outro); landed on line {line} by {stage:?}"
    );
}

// The property: one edit away from the line and its neighbours.

/// Lines drawn from a few that repeat a lot, blank and `}` most.
fn few_lines() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["", "", "", "}", "}", "- item", "- item", "x", "end"])
        .prop_map(str::to_owned)
}

#[derive(Debug, Clone)]
enum LineEdit {
    Insert(Vec<String>),
    Remove,
    Change(String),
}

fn line_edit() -> impl Strategy<Value = LineEdit> {
    prop_oneof![
        prop::collection::vec(few_lines(), 1..4).prop_map(LineEdit::Insert),
        Just(LineEdit::Remove),
        few_lines().prop_map(LineEdit::Change),
    ]
}

/// Whether the change from `old` to `new` can be read as one block
/// inserted or removed right below 0-based line `at`, with nothing above
/// the block changed: the line is the last one in common at the top, and
/// all that follows in one text ends what follows in the other.
///
/// An edit above the line can be read so too. With `x`, `end`, `}` and
/// `x`, `end` inserted once more, the new text is the same whether the
/// copy came above the first `end` or right below it, so the texts do not
/// tell whether `end` moved. Then its own number is as right as the
/// shifted one (reanchor-twin-below: nothing above the line changed, and
/// it keeps its number), and the property takes either but no other.
fn also_right_below(old: &[String], new: &[String], at: usize) -> bool {
    let rest = at + 1;
    new.len() >= rest
        && old[..rest] == new[..rest]
        && old.get(rest) != new.get(rest)
        && (old[rest..].ends_with(&new[rest..]) || new[rest..].ends_with(&old[rest..]))
}

proptest! {
    /// The text has 3 to 24 lines of few kinds, so most lines repeat.
    /// The cursor is on line `at`, `col` bytes in. One edit is made on
    /// lines at least 3 lines above it or 3 below it (an insertion goes
    /// between lines, not nearer than that). The line is asked for
    /// exactly when it and its existing neighbours occur together exactly
    /// once in the new text; a text where they do not is a tie or a
    /// near-tie that the rule leaves to the place nearest the old one.
    #[test]
    fn an_edit_away_from_a_repeated_line_and_its_neighbours_lands_on_the_same_line(
        old in prop::collection::vec(few_lines(), 3..24),
        at in any::<prop::sample::Index>(),
        col in any::<prop::sample::Index>(),
        below in any::<bool>(),
        place in any::<prop::sample::Index>(),
        change in line_edit(),
    ) {
        let at = at.index(old.len());
        let col = col.index(old[at].len() + 1);
        // The part of the text the edit may touch.
        let (lo, hi) = if below {
            ((at + 3).min(old.len()), old.len())
        } else {
            (0, at.saturating_sub(2))
        };
        let mut new = old.clone();
        let mut shift = 0isize;
        match change {
            LineEdit::Insert(lines) => {
                // Between lines `lo` and `hi`, ends included.
                let p = lo + place.index(hi - lo + 1);
                if !below {
                    shift = lines.len() as isize;
                }
                new.splice(p..p, lines);
            }
            LineEdit::Remove if hi > lo => {
                let p = lo + place.index(hi - lo);
                new.remove(p);
                if !below {
                    shift = -1;
                }
            }
            LineEdit::Change(line) if hi > lo => {
                let p = lo + place.index(hi - lo);
                new[p] = line;
            }
            _ => {}
        }
        let expected = (at as isize + shift) as usize;
        if identified(&old, &new, at) != vec![expected] {
            return Ok(());
        }
        if expected != at && also_right_below(&old, &new, at) {
            let (old_text, new_text) = (joined_lines(&old), joined_lines(&new));
            let (found, stage) = moved(&old_text, &new_text, start_of(&old, at) + col);
            prop_assert!(
                [at, expected].map(|line| start_of(&new, line) + col).contains(&found),
                "line {} col {col} of {old_text:?} in {new_text:?}, stage {stage:?}: {found}",
                at + 1
            );
            prop_assert!(matches!(stage, Stage::Exact | Stage::Snippet), "stage {stage:?}");
        } else {
            assert_stays(&old, &new, at, col, expected, "a random edit");
        }
    }
}
