//! The diagrams kept for a document have a limit in bytes together, and one
//! has a limit of its own (release 5, diagrams-take-little-memory). Past it a
//! block is its source; those on the screen go first; and none is drawn,
//! dropped and drawn again without end.
//!
//! The limits are set low by `Session::limit_diagrams`. What a drawing takes
//! is counted low here ([`bytes`]), and the tests leave the viewer a factor
//! of two for how it counts.

mod diagrams_common;

use std::collections::HashSet;

use diagrams_common::{Client, all_bytes, bytes, has, ids, small};
use pathlamp_layout::{Drawing, Drawings};
use proptest::prelude::*;
use serde_json::json;

/// What one small flowchart takes.
fn unit() -> usize {
    let mut client = Client::of(vec![small(0)]);
    let drawn = client.finish();
    assert_eq!(drawn.len(), 1, "the premise");
    all_bytes(&drawn)
}

fn smalls(count: usize) -> Vec<String> {
    (0..count).map(small).collect()
}

/// A flowchart many times as large as the small ones.
fn big(n: usize) -> String {
    let chain: String = (0..20)
        .map(|i| format!("    n{i}[Step {i} of {n}] --> n{}\n", i + 1))
        .collect();
    format!("flowchart TD\n{chain}")
}

/// A client of `sources` that keeps `all` bytes of drawings, `one` of each.
fn limited(sources: Vec<String>, one: usize, all: usize) -> Client {
    let mut client = Client::of(sources);
    client.session.limit_diagrams(one, all);
    client
}

fn drawn_ids(client: &Client, drawn: &Drawings) -> Vec<String> {
    let all = ids(1, client.sources.len()).into_iter();
    all.filter(|id| has(drawn, id)).collect()
}

/// Settles, and holds what a settled client keeps: within both limits, each
/// drawing the right one, and nothing more drawn when nothing is changed.
#[track_caller]
fn settled(client: &mut Client, one: usize, all: usize) -> Drawings {
    let drawn = client.finish();
    let kept = all_bytes(&drawn);
    assert!(kept <= all, "{kept} bytes kept of {all}");
    for (id, drawing) in drawn.iter() {
        if let Drawing::Text(text) = drawing {
            let bytes = bytes(text);
            assert!(bytes <= one, "{}: {bytes} bytes of {one}", id.block);
        }
    }
    client.assert_right(&drawn);
    let begun = client.begun();
    for _ in 0..5 {
        let (again, news) = client.ask();
        assert!(!news && client.running() == 0, "more is started");
        assert_eq!(drawn_ids(client, &again), drawn_ids(client, &drawn));
    }
    assert_eq!(client.begun(), begun, "a drawing was made again");
    drawn
}

#[test]
fn a_document_over_the_limit_keeps_no_more_than_it() {
    let unit = unit();
    let all = unit * 7 / 2;
    let mut client = limited(smalls(12), unit * 4, all);
    let drawn = settled(&mut client, unit * 4, all);
    assert!(!drawn.is_empty(), "there is room for one");
    // Each was drawn once at most to find out what it takes.
    assert!(client.begun() <= 12, "{} drawings", client.begun());
}

#[test]
fn one_over_its_own_limit_is_its_source_also_on_the_screen() {
    let unit = unit();
    let (one, all) = (unit * 3, unit * 1_000);
    let mut client = limited(vec![small(1), big(1), small(2)], one, all);
    client.on_screen = ids(2, 2);
    let drawn = settled(&mut client, one, all);
    assert_eq!(drawn_ids(&client, &drawn), ["b1", "b3"]);
    assert!(client.begun() <= 3, "{} drawings", client.begun());
}

/// Those on the screen are drawn wherever it is, one that stays on it is
/// drawn all the way, and going back and forth costs what is on it.
#[test]
fn scrolling_draws_what_is_on_the_screen() {
    let unit = unit();
    let all = unit * 9 / 2;
    let mut client = limited(smalls(10), unit * 4, all);
    for first in [1, 2, 3, 6, 9, 8, 4, 1, 9, 1] {
        let screen = ids(first, first + 1);
        let known = client.known();
        let before = drawn_ids(&client, &known);
        client.on_screen = screen.clone();
        let stays: Vec<_> = screen.iter().filter(|id| before.contains(id)).collect();
        let begun = client.begun();
        client.finish_seeing(|drawn| {
            for id in &stays {
                assert!(has(drawn, id), "{id} flickers on its way to b{first}");
            }
        });
        let drawn = settled(&mut client, unit * 4, all);
        for id in &screen {
            assert!(has(&drawn, id), "{id} is on the screen and not drawn");
        }
        let made = client.begun() - begun;
        assert!(made <= 10, "{made} drawings to show b{first}");
    }
}

/// More on the screen than there is room for: some are drawn, and they are
/// the same ones for as long as the screen is.
#[test]
fn a_screen_with_more_than_there_is_room_for_stands_still() {
    let unit = unit();
    let all = unit * 5 / 2;
    let mut client = limited(smalls(8), unit * 4, all);
    client.on_screen = ids(3, 8);
    let drawn = settled(&mut client, unit * 4, all);
    let shown = drawn_ids(&client, &drawn);
    assert!(
        shown.iter().any(|id| client.on_screen.contains(id)),
        "{shown:?}: none of those on the screen"
    );
}

#[test]
fn after_a_reload_the_limit_holds() {
    let unit = unit();
    let all = unit * 7 / 2;
    let mut client = limited(smalls(6), unit * 4, all);
    client.on_screen = ids(6, 6);
    settled(&mut client, unit * 4, all);
    // Saved again as it is, then with one more at the top, then with others.
    client.reload(smalls(6));
    assert!(has(&settled(&mut client, unit * 4, all), "b6"));
    let mut more = vec![small(20)];
    more.extend(smalls(6));
    client.reload(more);
    client.on_screen = ids(1, 1);
    assert!(has(&settled(&mut client, unit * 4, all), "b1"));
    client.reload((30..36).map(small).collect());
    client.on_screen = ids(4, 4);
    assert!(has(&settled(&mut client, unit * 4, all), "b4"));
}

#[test]
fn at_another_width_the_limit_holds() {
    let unit = unit();
    let all = unit * 7 / 2;
    let mut client = limited(smalls(6), unit * 4, all);
    client.on_screen = ids(5, 5);
    for width in [80, 40, 100, 80] {
        client.width = width;
        let drawn = settled(&mut client, unit * 4, all);
        assert!(has(&drawn, "b5"), "not drawn at {width}");
    }
}

#[test]
fn drawings_turned_off_and_on_come_back_within_the_limit() {
    let unit = unit();
    let all = unit * 7 / 2;
    let mut client = limited(smalls(6), unit * 4, all);
    client.on_screen = ids(6, 6);
    settled(&mut client, unit * 4, all);
    let set = |client: &mut Client, value: bool| {
        let params = json!({"name": "view.draw", "value": value});
        client.session.dispatch("config.set", params).unwrap();
    };
    set(&mut client, false);
    assert!(client.finish().is_empty());
    set(&mut client, true);
    assert!(has(&settled(&mut client, unit * 4, all), "b6"));
}

/// Many large ones before it take all the room, until it is on the screen.
#[test]
fn a_small_diagram_after_many_large_ones_is_drawn_where_it_is_read() {
    let mut sources: Vec<String> = (0..8).map(big).collect();
    sources.push(small(1));
    let mut client = Client::of(vec![big(0)]);
    let large = all_bytes(&client.finish());
    let (one, all) = (large * 3, large * 3);
    let mut client = limited(sources, one, all);
    client.on_screen = ids(1, 1);
    let drawn = settled(&mut client, one, all);
    assert!(has(&drawn, "b1"));
    client.on_screen = ids(9, 9);
    let drawn = settled(&mut client, one, all);
    assert!(has(&drawn, "b9"), "the small one is on the screen");
}

/// One on the screen that does not fit does not keep a smaller one after it on
/// the screen from being drawn.
#[test]
fn a_small_diagram_on_the_screen_with_large_ones_is_drawn() {
    let unit = unit();
    let large = all_bytes(&Client::of(vec![big(0)]).finish());
    let (one, all) = (large * 2, large + unit * 3 / 2);
    assert!(all < large * 2, "the premise");
    let mut client = limited(vec![big(1), big(2), small(1)], one, all);
    client.on_screen = ids(1, 3);
    let drawn = settled(&mut client, one, all);
    assert_eq!(drawn_ids(&client, &drawn), ["b1", "b3"]);
}

/// Beside the screen one that was dropped waits until it is known what those
/// nearer take, and is not made only to be dropped again.
#[test]
fn a_dropped_one_is_not_made_again_before_the_nearer_ones_are_known() {
    let unit = unit();
    let (one, all) = (unit * 4, unit * 5 / 2);
    let mut client = limited(smalls(4), one, all);
    client.on_screen = ids(1, 1);
    let drawn = settled(&mut client, one, all);
    assert_eq!(drawn_ids(&client, &drawn), ["b1", "b2"], "the premise");
    assert_eq!(client.begun(), 4, "the premise: the others were dropped");
    // The last of these is one of those dropped.
    client.reload(vec![small(20), small(21), small(22), small(3)]);
    let drawn = settled(&mut client, one, all);
    assert_eq!(drawn_ids(&client, &drawn), ["b1", "b2"]);
    assert_eq!(client.begun(), 4 + 3, "the new ones are made, and no other");
}

/// For a caller with no screen, as `pathlamp render` is, one that does not fit
/// is passed over, and the smaller ones after it are drawn as far as they fit.
#[test]
fn with_no_screen_the_small_ones_after_a_large_one_are_drawn() {
    let unit = unit();
    let large = all_bytes(&Client::of(vec![big(0)]).finish());
    let (one, all) = (large * 2, large + unit * 7 / 2);
    assert!(all < large * 2, "the premise");
    let sources = vec![small(1), big(1), big(2), small(2), small(3), small(4)];
    let mut client = limited(sources, one, all);
    let (measured, glyphs) = (Default::default(), pathlamp_layout::Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    let drawn = session.all_drawings(document, 80, measured, glyphs);
    assert_eq!(drawn_ids(&client, &drawn), ["b1", "b2", "b4", "b5"]);
    assert!(all_bytes(&drawn) <= all);
}

/// What is on the screen may change because a drawing came or went. One that was
/// dropped is not made again for that, only once the reader moves.
#[test]
fn a_dropped_one_is_made_again_once_the_reader_moves() {
    let unit = unit();
    let (one, all) = (unit * 4, unit * 3 / 2);
    let mut client = limited(smalls(2), one, all);
    client.on_screen = ids(1, 1);
    settled(&mut client, one, all);
    client.on_screen = ids(2, 2);
    client.has_moved = false;
    // The first is dropped for the second when that comes.
    settled(&mut client, one, all);
    let begun = client.begun();
    for screen in [1, 2, 1, 2, 1] {
        client.on_screen = ids(screen, screen);
        settled(&mut client, one, all);
    }
    assert_eq!(client.begun(), begun, "made again with no move");
    for screen in [2, 1] {
        client.on_screen = ids(screen, screen);
        client.has_moved = true;
        client.ask();
        client.has_moved = false;
        let drawn = settled(&mut client, one, all);
        assert_eq!(drawn_ids(&client, &drawn), ids(screen, screen));
    }
}

/// Under the limit all are drawn, wherever the screen is.
#[test]
fn what_there_is_room_for_is_all_drawn() {
    let unit = unit();
    let (one, all) = (unit * 4, unit * 24);
    let mut client = limited(smalls(10), one, all);
    for first in [1, 7] {
        client.on_screen = ids(first, first);
        assert_eq!(settled(&mut client, one, all).len(), 10);
    }
}

#[derive(Debug, Clone)]
enum Step {
    Scroll(usize, usize),
    Width(usize),
    /// The document has these of the diagrams, in this order.
    Reload(Vec<usize>),
    Toggle,
    /// One turn, with what it starts left under way.
    Turn,
    Settle,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (0usize..8, 0usize..3).prop_map(|(a, n)| Step::Scroll(a, n)),
        1 => prop::sample::select(vec![80usize, 40, 100]).prop_map(Step::Width),
        1 => prop::collection::vec(0usize..10, 1..8).prop_map(Step::Reload),
        1 => Just(Step::Toggle),
        3 => Just(Step::Turn),
        3 => Just(Step::Settle),
    ]
}

/// Ten sources, two of them large.
fn source(n: usize) -> String {
    if n % 5 == 4 { big(n) } else { small(n) }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Against a model that knows only what each diagram takes: kept is
    /// within both limits at every turn; settled, each drawing is right, all
    /// are drawn when there is room for all, and those on the screen when
    /// there is room for them.
    #[test]
    fn whatever_happens_the_limit_holds_and_the_screen_is_first(
        halves in 3usize..30,
        steps in prop::collection::vec(step(), 1..12),
    ) {
        let unit = unit();
        let (one, all) = (unit * 4, unit * halves / 2);
        let mut client = limited((0..8).map(source).collect(), one, all);
        let mut on = true;
        for step in steps.into_iter().chain([Step::Settle]) {
            match step {
                Step::Scroll(first, more) => {
                    let last = (first + 1 + more).min(client.sources.len());
                    client.on_screen = ids((first + 1).min(last), last);
                }
                Step::Width(width) => client.width = width,
                Step::Reload(these) => {
                    client.reload(these.into_iter().map(source).collect());
                    client.on_screen.clear();
                }
                Step::Toggle => {
                    on = !on;
                    let params = json!({"name": "view.draw", "value": on});
                    client.session.dispatch("config.set", params).unwrap();
                }
                Step::Turn => {
                    let (drawn, _) = client.ask();
                    prop_assert!(all_bytes(&drawn) <= all);
                }
                Step::Settle => {
                    let drawn = settled(&mut client, one, all);
                    if !on {
                        prop_assert!(drawn.is_empty());
                        continue;
                    }
                    // What each takes when it has room.
                    let takes: Vec<usize> = ids(1, client.sources.len())
                        .iter()
                        .map(|id| client.right(id).map_or(0, |d| bytes(&d)))
                        .collect();
                    let fits = |n: usize| takes[n] > 0 && takes[n] <= one / 2;
                    let total = |those: &mut dyn Iterator<Item = usize>| {
                        let mut seen = HashSet::new();
                        those
                            .filter(|n| seen.insert(client.sources[*n].clone()))
                            .filter(|n| takes[*n] <= one)
                            .map(|n| takes[n])
                            .sum::<usize>()
                    };
                    let every = 0..client.sources.len();
                    let screen: Vec<usize> = client
                        .on_screen
                        .iter()
                        .map(|id| id[1..].parse::<usize>().unwrap() - 1)
                        .filter(|n| *n < client.sources.len())
                        .collect();
                    let need = if total(&mut every.clone()) * 2 <= all {
                        every.collect()
                    } else if total(&mut screen.iter().copied()) * 2 <= all {
                        screen
                    } else {
                        Vec::new()
                    };
                    for n in need.into_iter().filter(|n| fits(*n)) {
                        let id = format!("b{}", n + 1);
                        prop_assert!(has(&drawn, &id), "{id} of {all} bytes");
                    }
                }
            }
        }
    }
}
