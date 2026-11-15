//! Re-anchoring: a position of an old revision found again in the new
//! one, by exact offset, then snippet, then heading, then line.

use codeless_model::{Location, View};
use codeless_nav::{Heading, Stage, anchor_of, re_anchor, re_anchor_location};
use codeless_text::TextStore;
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
            hscroll: 4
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
fn a_snippet_found_twice_picks_neither_and_falls_back_to_the_heading() {
    let new = "# Intro\n\nalpha\n\nthe anchored sentence here\n\n## Target\n\nthe anchored sentence here\n\n## After\n\nmore\n";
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
        .resolve(&codeless_text::PosSpec::at_line_col(line, 1))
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
        .resolve(&codeless_text::PosSpec::at_line_col(line, 1))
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
    let new = "# Intro\n\nxalphax\nthe alpha is here\nalpha beta\n\nbeta\n";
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
fn two_whole_line_occurrences_are_still_not_guessed_between() {
    let old = "# Intro\n\nsame\n";
    let new = "# Intro\n\nsame\n\nsame\n";
    let (found, stage) = moved(old, new, old.find("same").unwrap());
    assert_eq!((found, stage), (0, Stage::Heading));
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
