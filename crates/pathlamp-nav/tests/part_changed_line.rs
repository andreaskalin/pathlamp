//! Re-anchoring in a line that changed in one part: a place is found by
//! what the line has in common with the old one from its start and from
//! its end.

use std::time::{Duration, Instant};

use pathlamp_nav::{Heading, ReAnchor, Stage, re_anchor};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

fn moved(old: &str, new: &str, offset: usize) -> (usize, Stage) {
    re_anchor(&store(old), &store(new), &[], &[], offset)
}

/// `count` records on one line, the value of record 30 being `value`.
fn json(value: &str) -> String {
    let record = |n: usize| {
        let value = if n == 30 { value } else { "same" };
        format!("{{\"id\":{n},\"value\":\"{value}\",\"text\":\"some words\"}}")
    };
    let records: Vec<String> = (1..=60).map(record).collect();
    format!("[{}]\n", records.join(","))
}

/// The offset of `part` in `text`.
fn at(text: &str, part: &str) -> usize {
    text.find(part).unwrap()
}

// One-line JSON.

#[test]
fn a_place_after_the_changed_value_moves_with_the_end_of_the_line() {
    let old = json("a value");
    for value in ["", "v", "a much longer value than the one there was"] {
        let new = json(value);
        for part in ["\"id\":31,", "\"id\":45,", "\"id\":60,", "]"] {
            let place = moved(&old, &new, at(&old, part));
            assert_eq!(place, (at(&new, part), Stage::Snippet), "{value} {part}");
        }
    }
}

#[test]
fn a_place_before_the_changed_value_stays() {
    let (old, new) = (json("a value"), json("another"));
    for part in ["\"id\":2,", "\"id\":20,", "\"id\":30,"] {
        let offset = at(&old, part);
        assert_eq!(moved(&old, &new, offset).0, offset, "{part}");
    }
}

#[test]
fn a_place_in_the_changed_value_goes_to_the_start_of_the_change() {
    let (old, new) = (json("first one"), json("SECOND"));
    let offset = at(&old, "one\"");
    assert_eq!(
        moved(&old, &new, offset),
        (at(&new, "SECOND"), Stage::Snippet)
    );
}

/// The start of the line is another, so its snippet is gone.
#[test]
fn a_change_at_the_start_of_the_line_moves_the_place_with_its_end() {
    let old = json("same");
    for start in ["[{\"id\":111111,", "[{\"new\":0},{\"id\":1,"] {
        let new = old.replacen("[{\"id\":1,", start, 1);
        let place = moved(&old, &new, at(&old, "\"id\":45,"));
        assert_eq!(place, (at(&new, "\"id\":45,"), Stage::Snippet), "{start}");
    }
}

#[test]
fn a_line_added_above_does_not_change_that() {
    let old = json("a value");
    let new = format!("\n{}", json("v"));
    let place = moved(&old, &new, at(&old, "\"id\":45,"));
    assert_eq!(place, (at(&new, "\"id\":45,"), Stage::Snippet));
}

/// The same bytes are around the old offset, in another record.
#[test]
fn a_repeated_record_does_not_take_the_place() {
    let row = format!("{},", "x".repeat(99));
    let old = format!("[1,{}]\n", row.repeat(20));
    let new = format!("[1,{}{}]\n", "y".repeat(200), row.repeat(20));
    let offset = 3 + 100 * 10;
    assert_eq!(moved(&old, &new, offset), (offset + 200, Stage::Snippet));
}

/// The line is at the same offset, with another number and another start.
#[test]
fn a_place_with_the_same_bytes_around_it_is_not_given_up_for_a_heading() {
    let long = "abcdefgh ".repeat(30);
    let old = format!("# H\na\nb\nOLD {long}\n");
    let new = format!("# H\na\nANOLD {long}\n");
    let slug = || Heading {
        slug: "h".to_owned(),
        offset: 0,
    };
    let place = re_anchor(&store(&old), &store(&new), &[slug()], &[slug()], 200);
    assert_eq!(place, (200, Stage::Exact));
}

// Several lines, and endings.

#[test]
fn a_place_in_the_second_of_two_lines_keeps_its_character() {
    for end in ["\n", "\r\n", "  \r\n", "\t\n"] {
        let old = format!("one{end}let total = price * count;{end}");
        let new = format!("one{end}let total_sum = price * count;{end}");
        let place = |part: &str| moved(&old, &new, at(&old, part)).0;
        assert_eq!(place("price"), at(&new, "price"), "{end:?}");
        assert_eq!(place(";"), at(&new, ";"), "{end:?}");
        assert_eq!(place("total"), at(&new, "total"), "{end:?}");
    }
}

#[test]
fn a_changed_line_is_preferred_to_its_heading() {
    let old = "# H\n\nthe anchored sentence here\n";
    let new = "# H\n\nthe firmly anchored sentence here\n";
    let slug = || Heading {
        slug: "h".to_owned(),
        offset: 0,
    };
    let place = re_anchor(
        &store(old),
        &store(new),
        &[slug()],
        &[slug()],
        at(old, "sentence"),
    );
    assert_eq!(place, (at(new, "sentence"), Stage::Snippet));
}

#[test]
fn a_line_replaced_by_another_is_not_the_same_line() {
    let old = "one\nthe line that was here\ntwo\n";
    let new = "one\nsomething else altogether\ntwo\n";
    assert_eq!(moved(old, new, at(old, "was")), (4, Stage::Line));
}

/// Records of a log look alike. The one that is on the line now was there
/// before, on a line of its own.
#[test]
fn a_line_that_was_another_line_is_not_the_same_line() {
    let record = |n: usize| format!("{{\"id\":{n},\"level\":\"info\",\"text\":\"words\"}}\n");
    let old: String = (10..20).map(record).collect();
    let new: String = (10..20).filter(|&n| n != 14).map(record).collect();
    let place = moved(&old, &new, at(&old, "\"id\":14") + 20);
    assert_eq!(place, (at(&new, "{\"id\":15"), Stage::Line));
}

#[test]
fn a_change_within_a_character_is_the_whole_character() {
    // The two share their first byte, and `à` and `Š` their last.
    let old = "wordsé words\n";
    assert_eq!(moved(old, "wordsè words\n", 5).0, 5);
    let (old, new) = ("some \u{e0} words\n", "some \u{160}\u{160} words\n");
    assert_eq!(moved(old, new, 5).0, 5);
    assert_eq!(moved(old, new, at(old, "words")).0, at(new, "words"));
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Something put into a line or taken out of it: every other
    /// character of the line keeps the place.
    #[test]
    fn a_change_elsewhere_in_the_line_keeps_the_place_on_its_character(
        // Characters that occur once, so that each is known.
        size in 20usize..400,
        from in any::<prop::sample::Index>(),
        length in 1usize..30,
        inserted: bool,
        place in any::<prop::sample::Index>(),
        above in prop::sample::select(vec!["", "above\n", "a\r\n\r\n"]),
        end in prop::sample::select(vec!["", "\n", "\r\n", "  \r\n"]),
    ) {
        let all: Vec<char> = (0x4e00u32..).filter_map(char::from_u32).take(size).collect();
        let from = from.index(size);
        let to = (from + length).min(size);
        // The part that only one of the two lines has is at most half of it.
        prop_assume!(2 * (size - (to - from)) >= size);
        let less: String = all[..from].iter().chain(&all[to..]).collect();
        let more: String = all.iter().collect();
        let (old, new) = if inserted { (less, more) } else { (more, less) };
        let (old, new) = (format!("{above}{old}{end}"), format!("{above}{new}{end}"));
        let kept: Vec<char> = all[..from].iter().chain(&all[to..]).copied().collect();
        let kept = kept[place.index(kept.len())];
        let (found, stage) = moved(&old, &new, old.find(kept).unwrap());
        prop_assert_eq!(new[found..].chars().next(), Some(kept));
        prop_assert!(matches!(stage, Stage::Exact | Stage::Snippet));
    }
}

/// A full history in one long line costs one comparison of the line, not
/// one for each place.
#[test]
fn many_places_in_a_long_line_are_found_within_a_budget() {
    let old = format!("[{}]\n", "\"some words\",".repeat(600_000));
    let new = old.replacen("some", "other", 1);
    let (old, new) = (store(&old), store(&new));
    let places = ReAnchor::new(&old, &new, &[], &[]);
    let begun = Instant::now();
    for n in 0..1000 {
        let offset = 5_000 + n * 7_000;
        assert_eq!(places.place(offset).0, offset + 1);
    }
    let took = begun.elapsed();
    println!("1000 places in a line of 8 MB: {} ms", took.as_millis());
    assert!(took < Duration::from_secs(5), "{took:?}");
}
