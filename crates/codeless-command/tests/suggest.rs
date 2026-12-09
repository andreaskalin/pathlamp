//! The suggestion of a known name for an unknown one.

use codeless_command::did_you_mean;
use proptest::prelude::*;

const KNOWN: [&str; 4] = [
    "view.line_numbers",
    "view.wrap",
    "search.case",
    "tui.breadcrumbs",
];

#[test]
fn a_misspelling_names_the_known_option() {
    assert_eq!(
        did_you_mean("view.line_number", KNOWN),
        Some("view.line_numbers")
    );
    assert_eq!(did_you_mean("view.wrpa", KNOWN), Some("view.wrap"));
}

#[test]
fn the_same_last_segment_under_another_table_names_the_known_option() {
    assert_eq!(
        did_you_mean("line_numbers", KNOWN),
        Some("view.line_numbers")
    );
    assert_eq!(did_you_mean("tui.wrap", KNOWN), Some("view.wrap"));
}

#[test]
fn nothing_close_gives_no_suggestion() {
    assert_eq!(did_you_mean("no.such", KNOWN), None);
    assert_eq!(did_you_mean("", KNOWN), None);
    assert_eq!(did_you_mean("view.wrap", []), None);
}

#[test]
fn the_distance_allowed_is_a_third_of_the_name_at_most_two() {
    // Length 6: a third is 2, so two edits are close, three are not.
    assert_eq!(did_you_mean("abcdxx", ["abcdef"]), Some("abcdef"));
    assert_eq!(did_you_mean("abcxxx", ["abcdef"]), None);
    // Length 3: a third is 1.
    assert_eq!(did_you_mean("abx", ["abc"]), Some("abc"));
    assert_eq!(did_you_mean("axx", ["abc"]), None);
    // Length 2: a third is 0.
    assert_eq!(did_you_mean("ax", ["ab"]), None);
}

#[test]
fn a_swap_of_two_neighbours_is_one_edit() {
    assert_eq!(did_you_mean("view.wrpa", ["view.wrap"]), Some("view.wrap"));
    assert_eq!(did_you_mean("abdc", ["abcd", "abxy"]), Some("abcd"));
}

#[test]
fn the_closest_wins() {
    assert_eq!(
        did_you_mean("view.wra", ["view.wrap", "view.wrapx_y"]),
        Some("view.wrap")
    );
    assert_eq!(did_you_mean("abcdez", ["abcdef", "abcxyz"]), Some("abcdef"));
}

#[test]
fn two_equally_close_different_names_give_no_suggestion() {
    assert_eq!(did_you_mean("view.wrax", ["view.wrap", "view.wrat"]), None);
    // The same last segment under two tables is no better.
    assert_eq!(did_you_mean("wrap", ["view.wrap", "pane.wrap"]), None);
}

#[test]
fn a_repeated_known_name_is_one_name() {
    assert_eq!(
        did_you_mean("view.wra", ["view.wrap", "view.wrap"]),
        Some("view.wrap")
    );
}

#[test]
fn an_edit_distance_beats_a_matching_last_segment() {
    assert_eq!(
        did_you_mean(
            "view.line_number",
            ["view.line_numbers", "pane.line_number"]
        ),
        Some("view.line_numbers")
    );
}

fn edit(name: &str, kind: u8, at: usize, with: char) -> String {
    let mut chars: Vec<char> = name.chars().collect();
    let at = at % chars.len();
    match kind % 4 {
        0 => chars.insert(at, with),
        1 => {
            chars.remove(at);
        }
        2 => chars[at] = with,
        _ => {
            let first = at.min(chars.len() - 2);
            chars.swap(first, first + 1);
        }
    }
    chars.into_iter().collect()
}

proptest! {
    /// A single edit of a known name that is not itself a known name:
    /// the suggestion is the original, or there is none because another
    /// known name is as close.
    #[test]
    fn a_single_edit_of_a_known_name_suggests_it_or_is_tied(
        names in proptest::collection::btree_set("[a-z]{4,10}(\\.[a-z_]{3,10}){0,2}", 1..8),
        pick in any::<usize>(),
        kind in any::<u8>(),
        at in any::<usize>(),
        with in proptest::char::range('a', 'z'),
    ) {
        let names: Vec<String> = names.into_iter().collect();
        let original = &names[pick % names.len()];
        let edited = edit(original, kind, at, with);
        prop_assume!(!names.contains(&edited));
        let known = names.iter().map(String::as_str);
        match did_you_mean(&edited, known) {
            Some(hint) => prop_assert_eq!(hint, original.as_str()),
            None => {
                let tied = names.iter().any(|other| {
                    other != original && close_as(&edited, other, original)
                });
                prop_assert!(tied, "no hint for {edited:?} of {original:?} in {names:?}");
            }
        }
    }
}

/// Whether `other` is at most as far from `edited` as `original` is,
/// by the optimal string alignment distance.
fn close_as(edited: &str, other: &str, original: &str) -> bool {
    osa(edited, other) <= osa(edited, original)
}

fn osa(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}
