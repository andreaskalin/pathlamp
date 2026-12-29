//! Whether more drawings may come of a document (`Session::drawings_under_way`,
//! for long-paragraph-few-layouts in markdown 6): a job draws one, or is to be
//! started for one. A viewer that waits with some for more to come has them all
//! when nothing is under way.

#![cfg(feature = "pictures")]

mod formula_pictures_common;

use formula_pictures_common::{Client, DIAGRAM, Gate, LARGE, SMALL, THREADS, ids, many};
use pathlamp_layout::Glyphs;
use pathlamp_text::WidthOptions;
use serde_json::json;

fn under_way(client: &Client) -> bool {
    client.session.drawings_under_way(&client.document)
}

fn draw(client: &mut Client, on: bool) {
    let params = json!({"name": "view.draw", "value": on});
    client.session.dispatch("config.set", params).unwrap();
}

#[test]
fn while_a_job_draws_and_while_one_is_to_be_started() {
    for text in [many(300), DIAGRAM.to_owned()] {
        let mut client = Client::of(&text, Some(SMALL));
        let gate = Gate::hold(&mut client.session);
        client.ask();
        assert!(under_way(&client), "one is held");
        gate.open();
        let mut turns = 0;
        while under_way(&client) {
            if client.running() > 0 {
                client.wait();
            }
            let (drawn, _) = client.ask();
            // What is known is all there is, or more is under way.
            let all = drawn.len() == client.document.blocks.len();
            assert!(all || under_way(&client), "{} are drawn", drawn.len());
            turns += 1;
        }
        assert!(turns < 100, "{turns}");
        assert_eq!(client.running(), 0);
        assert_eq!(client.known().len(), client.document.blocks.len());
        client.reload(&format!("{text}\n$$\nnew\n$$\n"));
        client.ask();
        assert!(under_way(&client), "one is new");
        client.finish();
        assert!(!under_way(&client));
    }
}

#[test]
fn nothing_is_where_nothing_is_to_be_drawn() {
    let mut words = Client::of("words\n", Some(SMALL));
    words.ask();
    assert!(!under_way(&words));
    let mut no_pictures = Client::of(&many(3), None);
    no_pictures.ask();
    assert!(!under_way(&no_pictures));
    let mut wrong = Client::of("$$\n\\nosuch\n$$\n", Some(SMALL));
    wrong.ask();
    assert!(under_way(&wrong), "it is not known yet");
    wrong.finish();
    assert!(!under_way(&wrong));
}

// ---- What ends it, and what does not ----

/// Asks as a client does, where some pictures may have no bitmap.
fn ask(client: &mut Client) {
    let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
    let (session, document) = (&mut client.session, &client.document);
    session.drawings(document, client.width, measured, glyphs, &client.on_screen);
}

/// What is not drawn beforehand any more is not under way, but another cell is
/// a new start.
#[test]
fn at_the_limit_of_bytes_nothing_is() {
    let mut client = Client::of(&many(300), Some(SMALL));
    client.session.limit_pictures(1);
    client.on_screen = ids(1..=3);
    ask(&mut client);
    while client.running() > 0 {
        assert!(under_way(&client));
        client.wait();
        ask(&mut client);
    }
    assert!(!under_way(&client));
    let last = client.document.blocks.last().unwrap().id.clone();
    assert!(client.bitmap(&last).is_none(), "the premise");
    client.show(Some(LARGE));
    ask(&mut client);
    assert!(under_way(&client));
}

/// What a job that was cancelled had is not started again.
#[test]
fn after_a_job_that_was_cancelled_nothing_is() {
    let mut client = Client::of(&many(20), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    ask(&mut client);
    let jobs = client.session.jobs_as_known();
    let [(job, ..)] = &jobs[..] else {
        panic!("the premise: {jobs:?}");
    };
    let params = json!({ "job": job });
    client.session.dispatch("job.cancel", params).unwrap();
    ask(&mut client);
    assert!(!under_way(&client));
    gate.open();
}

#[test]
fn nothing_is_while_drawings_are_off() {
    let mut client = Client::of(&many(20), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    ask(&mut client);
    draw(&mut client, false);
    ask(&mut client);
    assert!(!under_way(&client));
    draw(&mut client, true);
    ask(&mut client);
    assert!(under_way(&client));
    gate.open();
}

/// Each document by itself: also one whose drawings wait for the threads that
/// another has, on the screen or not.
#[test]
fn what_waits_for_the_threads_of_another_document_is_under_way() {
    let diagram = |n: usize| DIAGRAM.replace("Alpha", &format!("Alpha{n}"));
    let diagrams: Vec<String> = (0..THREADS).map(diagram).collect();
    let mut client = Client::of(&diagrams.join("\n"), Some(SMALL));
    let gate = Gate::hold(&mut client.session);
    ask(&mut client);
    assert_eq!(client.running(), THREADS, "the premise");
    let first = client.document.clone();
    client.open("b.md", &many(3));
    for on_screen in [vec![], ids(1..=3)] {
        client.on_screen = on_screen;
        ask(&mut client);
        assert_eq!(client.running(), THREADS, "the premise");
        assert!(under_way(&client));
        assert!(client.session.drawings_under_way(&first));
    }
    gate.open();
    client.finish();
    assert!(!under_way(&client));
    client.open("c.md", "words\n");
    ask(&mut client);
    assert!(!under_way(&client));
}
