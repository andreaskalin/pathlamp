//! The bitmaps of formulas in the core (markdown 6, formula-bitmaps): what a
//! client is given, and the jobs that make it, those on the screen first.
//!
//! No time is measured: a worker that is held (`Session::hold_drawing`) shows
//! that nothing waits for it.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use std::sync::Arc;

use formula_pictures_common::{
    Client, DIAGRAM, Gate, LARGE, SMALL, THREADS, everywhere, formulas, ids, look, many,
};
use pathlamp_layout::{Drawing, DrawnId};
use serde_json::json;

// ---- What a client is given ----

#[test]
fn a_client_is_given_the_size_and_the_bitmap_of_every_formula() {
    for look in [SMALL, LARGE, look((9, 17), (1, 2, 3))] {
        let mut client = Client::of(&everywhere(), Some(look));
        let all = formulas(&client.document.blocks);
        assert_eq!(all.len(), 5, "{all:?}");
        client.turn_until(|drawn| drawn.len() == 6);
        client.assert_right();
        let known = client.known();
        assert!(matches!(known[&"b2".into()], Drawing::Text(_)));
        let bitmap = |id: &DrawnId| client.session.bitmap(&client.document, id);
        assert!(bitmap(&"b2".into()).is_none(), "a diagram has none");
        assert!(bitmap(&"b99".into()).is_none());
        let within = DrawnId {
            block: all[0].0.clone(),
            span: Some(0),
        };
        assert!(bitmap(&within).is_none(), "none within a paragraph yet");
    }
}

/// The same bitmap, not one like it: a client sends a picture once.
#[test]
fn a_bitmap_is_shared_and_what_is_there_is_not_made_again() {
    let mut client = Client::of(&everywhere(), Some(SMALL));
    client.finish();
    let jobs = client.states().len();
    let first = client.bitmap("b1").expect("the first formula is drawn");
    for _ in 0..3 {
        let (drawn, news) = client.ask();
        assert_eq!((drawn.len(), news), (6, false));
        assert_eq!(client.known(), drawn);
        assert!(Arc::ptr_eq(&first, &client.bitmap("b1").unwrap()));
    }
    assert_eq!(client.states().len(), jobs, "no more are started");
}

#[test]
fn a_client_that_asks_for_what_is_known_starts_nothing() {
    let mut client = Client::of("$$x$$\n", Some(SMALL));
    assert!(client.known().is_empty());
    assert!(client.states().is_empty());
    client.finish();
    assert_eq!(client.known().len(), 1);
}

#[test]
fn the_same_tex_is_drawn_once_and_shown_in_every_block_that_has_it() {
    let mut client = Client::of(
        "$$\nx^2\n$$\n\ntext\n\n$$\nx^2\n$$\n\n> $$\n> x^2\n> $$\n",
        Some(SMALL),
    );
    client.turn_until(|drawn| drawn.len() == 3);
    client.assert_right();
    let all = ["b1", "b3", "b4.1"].map(|id| client.bitmap(id).unwrap());
    assert!(Arc::ptr_eq(&all[0], &all[1]) && Arc::ptr_eq(&all[0], &all[2]));
}

/// A block's text is no key alone: a diagram may have the same.
#[test]
fn a_diagram_and_formulas_of_the_same_text_have_each_their_own() {
    let source = "flowchart TD\n    a\n";
    let blocks = [
        format!("```mermaid\n{source}```\n"),
        format!("```math\n{source}```\n"),
        format!("$$\n{source}$$\n"),
    ];
    for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
        let text = order.map(|n| blocks[n].as_str()).join("\n");
        let mut client = Client::of(&text, Some(SMALL));
        client.turn_until(|drawn| drawn.len() == 3);
        client.assert_right();
        let known = client.known();
        for (at, of) in order.iter().enumerate() {
            let id = DrawnId::from(format!("b{}", at + 1));
            let text = matches!(known[&id], Drawing::Text(_));
            assert_eq!(text, *of == 0, "{id:?} of {order:?}");
        }
    }
}

// ---- Jobs ----

/// With every worker held: a turn that waited for one would never end.
#[test]
fn a_turn_never_waits_and_four_threads_at_the_most_draw() {
    let text = format!("{}{}", [DIAGRAM; 6].join("\n"), many(200));
    for look in [SMALL, LARGE] {
        let mut client = Client::of(&text, Some(look));
        let gate = Gate::hold(&mut client.session);
        for turn in 0..10 {
            client.on_screen = ids(turn * 20..turn * 20 + 20);
            let (drawn, _) = client.ask();
            assert!(drawn.is_empty(), "{drawn:?}");
            assert!((1..=THREADS).contains(&client.running()));
        }
        gate.open();
        client.turn_until(|drawn| drawn.len() == 206);
        client.assert_right();
    }
}

#[test]
fn a_document_of_formulas_alone_has_four_threads_at_the_most_too() {
    let mut client = Client::of(&many(200), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.on_screen = ids(1..=20);
    for _ in 0..10 {
        client.ask();
        assert!((1..=THREADS).contains(&client.running()));
    }
    assert!(
        client.states().len() <= THREADS,
        "one job each would be 200"
    );
    gate.open();
    client.turn_until(|drawn| drawn.len() == 200);
}

/// The threads of cancelled jobs count: what they draw cannot be stopped.
#[test]
fn fast_reloads_do_not_stack_threads() {
    let mut client = Client::of("$$x_0$$\n", Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    for n in 0..3 * THREADS {
        client.reload(&format!("$$x_{{{n}}}$$\n"));
        assert!(client.ask().0.is_empty());
    }
    assert!((1..=THREADS).contains(&client.states().len()));
    gate.open();
    client.turn_until(|drawn| drawn.len() == 1);
    client.assert_right();
}

/// Three of the four threads are held by the diagrams of another document, so
/// one job runs at a time: the first has what is on the screen, and nothing
/// else; what has come on the screen since is in the next.
#[test]
fn the_formulas_on_the_screen_are_drawn_first() {
    let others: Vec<_> = (0..THREADS - 1)
        .map(|n| DIAGRAM.replace("Alpha", &format!("Alpha {n}")))
        .collect();
    let mut client = Client::of(&others.join("\n"), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    assert!(client.ask().0.is_empty());
    assert_eq!(client.running(), THREADS - 1);
    gate.wait_for(THREADS - 1);
    client.session.hold_drawing(|| {});

    client.open("b.md", &many(200));
    client.on_screen = ids(90..=110);
    assert!(client.ask().0.is_empty());
    assert_eq!(client.running(), THREADS, "the last thread draws formulas");
    client.wait();
    client.on_screen = ids(150..=170);
    client.ask();
    assert_eq!(client.drawn(), ids(90..=110));
    client.wait();
    client.ask();
    let drawn = client.drawn();
    let missing = ids(150..=170).into_iter().find(|id| !drawn.contains(id));
    assert_eq!(missing, None, "drawn: {drawn:?}");
}

/// Other text of the document's is not kept waiting by a worker that fails.
#[test]
fn a_formula_that_the_library_panics_on_leaves_the_others_and_is_not_tried_again() {
    pathlamp_draw::panic_on("panics in a job");
    let text = "$$a$$\n\n$$\nb % panics in a job\n$$\n\n$$c$$\n";
    let mut client = Client::of(text, Some(SMALL));
    client.finish();
    assert_eq!(client.drawn(), ["b1", "b3"]);
    assert_eq!(client.cannot(&["b1", "b2", "b3"]), [false, true, false]);
    let jobs = client.states().len();
    client.finish();
    client.width = 60;
    client.finish();
    assert_eq!(client.states().len(), jobs);
}

/// A command's job tells of one block; those of a client are its own.
#[test]
fn doc_draw_of_a_formula_gives_its_svg_as_before() {
    let mut client = Client::of("$$x$$\n\n$$y$$\n", Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.ask();
    let handle = client.session.dispatch("doc.draw", json!({"block": "b2"}));
    let handle = handle.unwrap();
    gate.open();
    let job = handle["job"].as_str().unwrap();
    let told = client.session.wait_job(job, None).unwrap();
    assert_eq!(told["block"], "b2");
    let right = pathlamp_draw::formula_svg("y", true).unwrap();
    assert_eq!(told["svg"], right.svg);
    client.finish();
    client.assert_right();
    assert_eq!(client.drawn(), ["b1", "b2"]);
}
