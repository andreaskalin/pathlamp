//! The bitmaps of formulas within a line of text (markdown 6,
//! inline-formulas): which there are, that each is one row high and set as in
//! a sentence, and the jobs that make them.
//!
//! No time is measured: a worker that is held (`Session::hold_drawing`) shows
//! what a job has.

#![cfg(feature = "pictures")]

mod formula_lines_common;
mod formula_pictures_common;

use std::sync::Arc;

use formula_lines_common::{all, ask_at, assert_lines, at, bitmap, cannot, line};
use formula_pictures_common::{Client, DIAGRAM, Gate, LARGE, SMALL, THREADS, many};
use pathlamp_core::jobs::State;
use pathlamp_draw::{formula_bitmap, formula_svg};
use pathlamp_layout::DrawnId;
use serde_json::json;

// ---- Which ----

/// The first of each is the block it is in, and then the TeX of all in it.
#[test]
fn a_formula_in_any_text_is_drawn_as_one_row() {
    for (text, block, formulas) in [
        ("so $x$ is\n", "b1", vec!["x"]),
        ("$x$\n", "b1", vec!["x"]),
        (
            "($x_1$), $y^2$ and\n$\\sqrt{z}$\n",
            "b1",
            vec!["x_1", "y^2", "\\sqrt{z}"],
        ),
        ("## Of $x$\n\ntext\n", "b1", vec!["x"]),
        ("Of $x$\n---\n", "b1", vec!["x"]),
        ("*all $x$* and **$y$**\n", "b1", vec!["x", "y"]),
        ("see [the $x$ of](u.md)\n", "b1", vec!["x"]),
        ("- so $x$\n", "b1.1.1", vec!["x"]),
        ("- [ ] so $x$\n", "b1.1.1", vec!["x"]),
        ("> so $x$\n", "b1.1", vec!["x"]),
        ("> - so $x$\n>   *$y$*\n", "b1.1.1.1", vec!["x", "y"]),
        ("a[^1]\n\n[^1]: so $x$\n", "b2.1", vec!["x"]),
        (
            "| a | $x$ |\n|---|---|\n| *$y$* d | $z$ $u$ |\n",
            "b1",
            vec!["x", "y", "z", "u"],
        ),
    ] {
        let mut client = Client::of(text, Some(SMALL));
        client.finish();
        let expected: Vec<_> = formulas
            .into_iter()
            .map(|tex| (at(&client, block, &format!("${tex}$")), tex))
            .collect();
        assert_lines(&mut client, SMALL, &expected, &format!("{text:?}"));
    }
}

/// In text style all of them: a `$$…$$` that is not on lines of its own too.
#[test]
fn one_in_two_dollar_signs_within_a_line_is_set_as_in_a_sentence() {
    const LIMITS: &str = "\\lim_{n} x";
    let block = formula_svg(LIMITS, true).unwrap();
    let block = formula_bitmap(&block, SMALL, 80).unwrap();
    assert!(block != line(LIMITS, SMALL), "the premise");
    for (text, block) in [
        ("above\nso $$\\lim_{n} x$$\nbelow\n", "b1"),
        ("above\n$$\\lim_{n} x$$.\nbelow\n", "b1"),
        ("above\n$$\\lim_{n} x$$, but\nbelow\n", "b1"),
        ("*above\n$$\\lim_{n} x$$\nbelow*\n", "b1"),
        ("above\n[$$\\lim_{n} x$$](u)\nbelow\n", "b1"),
        ("above\n$$\\lim_{n} x$$\n---\n", "b1"),
        ("| a |\n|---|\n| $$\\lim_{n} x$$ |\n", "b1"),
        ("above\n$\\lim_{n} x$\nbelow\n", "b1"),
    ] {
        let mut client = Client::of(text, Some(SMALL));
        client.finish();
        let marks = if text.contains("$$") { "$$" } else { "$" };
        let id = at(&client, block, &format!("{marks}{LIMITS}"));
        assert_lines(&mut client, SMALL, &[(id, LIMITS)], &format!("{text:?}"));
    }
}

/// Too tall, too long, wrong, or with nothing to draw: its source is all there
/// is, which is known at every width, and it is not tried again.
#[test]
fn one_that_cannot_be_drawn_is_known_and_the_others_of_its_line_are_drawn() {
    let wrong = [
        "\\frac{a}{b}",
        "\\rule{900em}{0.5em}",
        "\\nosuch",
        "\\phantom{x}",
    ];
    let sources = wrong.map(|tex| format!("${tex}$"));
    let text = format!("so $x$ is {} and $y$\n", sources.join(" or "));
    let mut client = Client::of(&text, Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.ask();
    let first = at(&client, "b1", &sources[0]);
    assert!(!cannot(&client, &first), "not known yet");
    gate.open();
    client.finish();
    let expected = ["x", "y"].map(|tex| (at(&client, "b1", &format!("${tex}$")), tex));
    let jobs = client.states().len();
    for width in [80, 40, 5, 200] {
        client.width = width;
        client.finish();
        assert_lines(&mut client, SMALL, &expected, &format!("{width}"));
        for source in &sources {
            let id = at(&client, "b1", source);
            assert!(cannot(&client, &id), "{source} at {width}");
            assert!(bitmap(&client, &id).is_none(), "{source} at {width}");
        }
    }
    client.reload(&format!("new\n\n{text}"));
    client.finish();
    let first = at(&client, "b2", &sources[0]);
    assert!(cannot(&client, &first), "after an edit beside it");
    assert_eq!(client.states().len(), jobs, "none is tried again");
}

/// What is a row in a line may be more in a block, and the other way round.
#[test]
fn that_one_cannot_be_drawn_in_a_line_says_nothing_of_the_same_in_a_block() {
    let text = "so $\\frac{a}{b}$ and $x$\n\n$$\\frac{a}{b}$$\n\nabove\n$$\\frac{a}{b}$$\n";
    let mut client = Client::of(text, Some(SMALL));
    client.finish();
    assert!(cannot(&client, &at(&client, "b1", "$\\frac")));
    assert_eq!(client.cannot(&["b2"]), [false]);
    let third = at(&client, "b3", "$$\\frac");
    let block = client.bitmap("b2").expect("the block is drawn");
    assert!(Arc::ptr_eq(&block, &bitmap(&client, &third).unwrap()));
    assert!(bitmap(&client, &at(&client, "b1", "$x$")).is_some());
    assert_eq!(client.known().len(), 3);
}

// ---- One picture ----

#[test]
fn the_same_tex_in_lines_is_one_bitmap_and_in_a_block_another() {
    let text = "so $x^2$ and $x^2$\n\n$$x^2$$\n\n# Of $$x^2$$\n\nabove\n$$x^2$$\n\n\
                | $x^2$ |\n|---|\n";
    let mut client = Client::of(text, Some(SMALL));
    client.finish();
    let first = at(&client, "b1", "$x^2$");
    let second = DrawnId {
        span: first.span.map(|at| at + "$x^2$ and ".len()),
        ..first.clone()
    };
    let (heading, cell) = (at(&client, "b3", "$$x^2$$"), at(&client, "b5", "$x^2$"));
    let own = at(&client, "b4", "$$x^2$$");
    let in_lines = [first, second, heading, cell].map(|id| bitmap(&client, &id).unwrap());
    assert!(in_lines.iter().all(|one| Arc::ptr_eq(one, &in_lines[0])));
    assert!(*in_lines[0] == line("x^2", SMALL));
    let block = client.bitmap("b2").unwrap();
    assert!(Arc::ptr_eq(&block, &bitmap(&client, &own).unwrap()));
    let set = formula_svg("x^2", true).unwrap();
    assert!(*block == formula_bitmap(&set, SMALL, 78).unwrap());
    assert_eq!(client.known().len(), 6);
}

// ---- The width of the client ----

/// Nor does the picture depend on the column of a table, or on whether it has
/// a place there at all.
#[test]
fn another_width_starts_no_job_and_makes_no_picture() {
    const LONG: &str = "a + b + c + d + e + f + g + h + i + j";
    let text = format!("so ${LONG}$ and $x$\n\n| a | b |\n|---|---|\n| c | ${LONG}$ |\n");
    for held in [false, true] {
        let mut client = Client::of(&text, Some(SMALL));
        let gate = Gate::hold(&mut client.session);
        if held {
            for width in 40..90 {
                client.width = width;
                client.ask();
            }
        }
        gate.open();
        client.finish();
        let source = format!("${LONG}$");
        let expected = [
            (at(&client, "b1", &source), LONG),
            (at(&client, "b1", "$x$"), "x"),
            (at(&client, "b2", &source), LONG),
        ];
        let first = bitmap(&client, &expected[0].0).unwrap();
        assert!(first.cols > 20, "the premise: {}", first.cols);
        for width in (1..100).step_by(7) {
            client.width = width;
            let (drawn, news) = client.ask();
            assert_eq!((drawn.len(), news), (3, false), "{width}");
            let now = bitmap(&client, &expected[0].0).unwrap();
            assert!(Arc::ptr_eq(&first, &now), "{width}");
        }
        assert_lines(&mut client, SMALL, &expected, "at the end");
        assert_eq!(client.states(), [State::Done], "held: {held}");
    }
}

// ---- Jobs ----

/// A client with one thread left for `text`, so that one job runs at a time,
/// and what holds the others.
fn with_one_thread(text: &str) -> (Client, Gate) {
    let others: Vec<_> = (0..THREADS - 1)
        .map(|n| DIAGRAM.replace("Alpha", &format!("Alpha {n}")))
        .collect();
    let mut client = Client::of(&others.join("\n"), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    assert!(client.ask().0.is_empty());
    gate.wait_for(THREADS - 1);
    client.session.hold_drawing(|| {});
    client.open("b.md", text);
    (client, gate)
}

/// `count` paragraphs with two formulas each, all different.
fn sentences(count: usize) -> String {
    let one = |n: usize| format!("Of $x_{{{n}}}$ and $y^{{{n}}}$.\n\n");
    (1..=count).map(one).collect()
}

/// Those in the lines and those that are blocks, and nothing else.
#[test]
fn all_that_is_on_the_screen_comes_in_one_job() {
    let screen = "so $p$ and $q$\n\n$$r$$\n\n# On $s$\n\n| $t$ |\n|---|\n| $u$ |\n\n\
                  above\n$$v$$\nbelow $w$\n\n";
    let (mut client, _gate) = with_one_thread(&format!(
        "{}{}{screen}{}",
        many(150),
        sentences(75),
        sentences(75).replace("Of", "And")
    ));
    client.on_screen = (226..=230).map(|n| format!("b{n}")).collect();
    assert!(client.ask().0.is_empty());
    client.wait();
    client.ask();
    let known: Vec<_> = client.known().keys().cloned().collect();
    let mut expected = vec![
        at(&client, "b226", "$p$"),
        at(&client, "b226", "$q$"),
        "b227".into(),
        at(&client, "b228", "$s$"),
        at(&client, "b229", "$t$"),
        at(&client, "b229", "$u$"),
        at(&client, "b230", "$$v$$"),
        at(&client, "b230", "$w$"),
    ];
    expected.sort();
    assert_eq!(known, expected);
}

/// Of a paragraph or a table that is longer than the screen the client says
/// which part is on it.
#[test]
fn of_a_long_text_those_on_the_screen_are_drawn_first() {
    let words: String = (1..=300).map(|n| format!("so $x_{{{n}}}$\n")).collect();
    let rows: String = (1..=300).map(|n| format!("| $y_{{{n}}}$ |\n")).collect();
    let (mut client, _gate) = with_one_thread(&format!("{words}\n| a |\n|---|\n{rows}"));
    let screen = [("b1", "$x_{298}$"), ("b1", "$x_{300}$"), ("b2", "$y_{2}$")];
    let screen = screen.map(|(block, source)| at(&client, block, source));
    assert!(ask_at(&mut client, &screen).0.is_empty());
    assert_eq!(client.running(), THREADS, "the last thread draws them");
    client.wait();
    ask_at(&mut client, &screen);
    let known: Vec<_> = client.known().keys().cloned().collect();
    assert_eq!(known, screen);
}

/// With every worker held: a turn that waited for one would never end.
#[test]
fn a_turn_never_waits_and_a_job_has_many_of_them() {
    let mut client = Client::of(&sentences(250), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    for turn in 0..5 {
        client.on_screen = (1..=20).map(|n| format!("b{}", turn * 20 + n)).collect();
        assert!(client.ask().0.is_empty());
        assert!((1..=THREADS).contains(&client.running()));
    }
    assert!(client.states().len() <= THREADS);
    gate.open();
    client.finish();
    assert_eq!(client.known().len(), 500);
    for (id, source) in all(&client).into_iter().step_by(50) {
        let right = line(source.trim_matches('$'), SMALL);
        assert!(*bitmap(&client, &id).unwrap() == right, "{source}");
    }
}

#[test]
fn one_that_the_library_panics_on_leaves_the_others_and_is_not_tried_again() {
    pathlamp_draw::panic_on("b_{987}");
    let text = "so $a$ and $b_{987}$ and $c$\n\n$$d$$\n";
    let mut client = Client::of(text, Some(LARGE));
    client.finish();
    let failed = at(&client, "b1", "$b");
    let known: Vec<_> = client.known().keys().cloned().collect();
    let drawn = [
        at(&client, "b1", "$a$"),
        at(&client, "b1", "$c$"),
        "b2".into(),
    ];
    assert_eq!(known, drawn);
    assert!(cannot(&client, &failed));
    let jobs = client.states().len();
    client.width = 60;
    client.finish();
    assert_eq!(client.states().len(), jobs);
}

/// Its place would be blank for good: it is its source until a reload.
#[test]
fn those_of_a_job_that_is_cancelled_are_their_source_until_a_reload() {
    let text = "so $a$ and $b$\n\n| $c$ |\n|---|\n";
    let mut client = Client::of(text, Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.ask();
    let cancel = json!({"job": "j1"});
    client.session.dispatch("job.cancel", cancel).unwrap();
    gate.open();
    client.finish();
    assert!(client.known().is_empty(), "started again");
    for (id, source) in all(&client) {
        assert!(cannot(&client, &id), "{source}");
    }
    client.reload(&format!("{text}\ntext\n"));
    client.finish();
    let expected = [("b1", "a"), ("b1", "b"), ("b2", "c")];
    let expected = expected.map(|(block, tex)| (at(&client, block, &format!("${tex}$")), tex));
    assert_lines(&mut client, SMALL, &expected, "read again");
}
