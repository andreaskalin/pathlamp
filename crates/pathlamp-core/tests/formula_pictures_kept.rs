//! How long a formula's bitmap is kept (markdown 6, formula-bitmaps): over
//! every width that it fits and over a reload, and not for another colour or
//! another cell.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use std::sync::Arc;

use formula_pictures_common::{
    Client, Gate, LARGE, SMALL, THREADS, everywhere, formulas, look, many,
};
use pathlamp_core::PictureLook;
use pathlamp_core::jobs::State;
use pathlamp_layout::{Drawing, Drawings, Glyphs};
use pathlamp_text::WidthOptions;
use serde_json::json;

// ---- Widths ----

#[test]
fn fifty_widths_draw_a_formula_that_fits_them_all_once() {
    for held in [false, true] {
        let mut client = Client::of("$$\n\\frac{a+b}{c}\n$$\n", Some(SMALL));
        let gate = Gate::hold(&mut client.session);
        if held {
            for width in 40..90 {
                client.width = width;
                client.ask();
            }
        }
        gate.open();
        client.turn_until(|drawn| drawn.len() == 1);
        let first = client.bitmap("b1").unwrap();
        for width in 50..100 {
            client.width = width;
            let (drawn, news) = client.ask();
            assert_eq!((drawn.len(), news), (1, false), "{width}");
            assert!(Arc::ptr_eq(&first, &client.bitmap("b1").unwrap()));
        }
        assert_eq!(client.states(), [State::Done], "held: {held}");
        client.assert_right();
    }
}

/// 88 columns at its whole size, and 44 at the least. It has less room in a
/// container. That a picture is no wider than its room is asked at every turn.
#[test]
fn a_formula_is_made_smaller_for_the_room_its_block_has() {
    let wide = r"\rule{50em}{1em}";
    let text = format!("$$\n{wide}\n$$\n\n- > $$\n  > {wide}\n  > $$\n");
    let mut client = Client::of(&text, Some(SMALL));
    for (width, drawn) in [
        (120, 2),
        (80, 2),
        (60, 2),
        (48, 1),
        (47, 1),
        (30, 0),
        (70, 2),
        (120, 2),
    ] {
        client.width = width;
        client.finish();
        client.assert_right();
        assert_eq!(client.drawn().len(), drawn, "{width}");
        // Too narrow is not for good.
        assert_eq!(client.cannot(&["b1", "b2.1.1.1"]), [false; 2], "{width}");
        // And is no reason to look again and again.
        let jobs = client.states().len();
        client.ask();
        assert_eq!(client.states().len(), jobs, "{width}");
    }
}

/// While a window is dragged a worker is under way for one of the widths: the
/// last is right, and there is no job for each.
#[test]
fn a_window_that_is_dragged_starts_no_job_for_each_width() {
    let mut client = Client::of("$$\n\\rule{50em}{1em}\n$$\n", Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    for width in 50..85 {
        client.width = width;
        client.ask();
    }
    assert!((1..=THREADS).contains(&client.states().len()));
    gate.open();
    client.finish();
    client.assert_right();
}

// ---- A reload, and the end ----

#[test]
fn a_reload_keeps_the_bitmaps_of_the_formulas_that_are_still_there() {
    let mut client = Client::of("$$a$$\n\n$$b$$\n\n$$c$$\n", Some(SMALL));
    client.finish();
    let before = ["b1", "b2", "b3"].map(|id| client.bitmap(id).unwrap());
    let jobs = client.states().len();
    // c and a have moved, b is gone.
    client.reload("$$c$$\n\ntext\n\n> $$a$$\n");
    assert_eq!(client.known().len(), 2, "there at once");
    client.finish();
    client.assert_right();
    assert!(Arc::ptr_eq(&before[2], &client.bitmap("b1").unwrap()));
    assert!(Arc::ptr_eq(&before[0], &client.bitmap("b3.1").unwrap()));
    assert_eq!(client.states().len(), jobs, "none was missing");
    client.reload("$$c$$\n\n$$d$$\n");
    assert_eq!(client.known().len(), 1);
    client.finish();
    client.assert_right();
    assert_eq!(client.states().len(), jobs + 1);
}

#[test]
fn a_reload_cancels_the_jobs_of_the_formulas_that_are_gone() {
    let mut client = Client::of(&many(50), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.ask();
    let begun = client.states().len();
    assert!(client.running() > 0);
    client.reload("$$new$$\n");
    assert_eq!(client.states(), vec![State::Cancelled; begun]);
    gate.open();
    client.turn_until(|drawn| drawn.len() == 1);
    client.assert_right();
}

/// Of the formulas that are drawn meanwhile one is gone and one has another's
/// place.
#[test]
fn a_reload_while_formulas_are_drawn_never_shows_one_for_another() {
    let mut client = Client::of("$$a$$\n\n$$b^2$$\n", Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.ask();
    client.reload("$$b^2$$\n\n$$\\frac{c}{d}$$\n");
    assert!(client.ask().0.is_empty());
    gate.open();
    loop {
        for id in client.drawn() {
            let tex = if id == "b1" { "b^2" } else { r"\frac{c}{d}" };
            let set = pathlamp_draw::formula_svg(tex, true).unwrap();
            let right = pathlamp_draw::formula_bitmap(&set, SMALL, 78).unwrap();
            assert!(*client.bitmap(&id).unwrap() == right, "{id}");
        }
        if client.drawn().len() == 2 {
            break;
        }
        client.wait();
        client.ask();
    }
}

#[test]
fn closing_the_document_cancels_all_of_its_jobs() {
    let mut client = Client::of(&many(50), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    client.ask();
    let begun = client.states().len();
    assert!(client.running() > 0);
    client.session.dispatch("doc.close", json!({})).unwrap();
    assert_eq!(client.states(), vec![State::Cancelled; begun]);
    assert!(client.bitmap("b1").is_none());
    gate.open();
    client.open("a.md", "$$again$$\n");
    client.turn_until(|drawn| drawn.len() == 1);
    client.assert_right();
}

// ---- Another colour, another cell ----

const OTHERS: [PictureLook; 3] = [
    look((9, 17), (10, 20, 30)),
    look((10, 17), (220, 220, 220)),
    LARGE,
];

/// Turns until every formula has its bitmap, which none has yet. The drawings
/// `left` are known from the first turn on.
#[track_caller]
fn made_again(client: &mut Client, left: &Drawings) {
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    let known = session.known_drawings(document, client.width, measured, glyphs);
    assert_eq!(known, *left);
    let all = formulas(&client.document.blocks);
    for (id, _) in &all {
        assert!(client.bitmap(id).is_none(), "{id}");
    }
    while all.iter().any(|(id, _)| client.bitmap(id).is_none()) {
        let (session, document) = (&mut client.session, &client.document);
        let (drawn, news) = session.drawings(document, client.width, measured, glyphs, &[]);
        assert!(left.iter().all(|(id, size)| drawn.get(id) == Some(size)));
        assert!(news || client.running() > 0, "nothing makes the others");
        if client.running() > 0 {
            client.wait();
        }
    }
}

#[test]
fn another_colour_or_cell_makes_new_bitmaps_and_none_of_the_old_is_given() {
    for other in OTHERS {
        let mut client = Client::of(&everywhere(), Some(SMALL));
        client.finish();
        assert_eq!(client.drawn().len(), 5);
        let sizes = client.known();
        assert_eq!(sizes.len(), 6);
        client.show(Some(other));
        // The rooms of the formulas stay, empty, while the cell is the same.
        let mut left = sizes.clone();
        if other.cell != SMALL.cell {
            left.retain(|_, drawing| matches!(drawing, Drawing::Text(_)));
            assert_eq!(left.len(), 1, "the diagram");
        }
        made_again(&mut client, &left);
        client.finish();
        client.assert_right();
        assert_eq!(client.drawn().len(), 5);
        let jobs = client.states().len();
        // Told the same again.
        client.show(Some(other));
        client.finish();
        assert_eq!(client.states().len(), jobs);
        client.show(Some(SMALL));
        made_again(&mut client, &left);
        client.finish();
        client.assert_right();
        assert_eq!(client.known(), sizes);
    }
}

/// The answer of a worker that began before comes after.
#[test]
fn a_bitmap_that_was_on_its_way_for_another_colour_or_cell_is_not_given() {
    for other in OTHERS {
        let mut client = Client::of("$$x$$\n", Some(SMALL));
        let gate = Gate::hold(&mut client.session);
        client.ask();
        assert_eq!(client.running(), 1);
        gate.wait_for(1);
        client.show(Some(other));
        client.ask();
        gate.open();
        loop {
            if !client.drawn().is_empty() {
                client.assert_right();
                break;
            }
            client.wait();
            client.ask();
        }
        client.finish();
        client.assert_right();
    }
}
