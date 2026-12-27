//! Property: for any markdown document of paragraphs, some of which name
//! `other.md` (an implicit link), any screen and any place the reader
//! is in it when the links come, the reweave keeps the view where it
//! was, and what it keeps is what a fresh layout makes: the height pass
//! the view holds equals one measured anew over the same blocks, and a
//! fresh layout at the view's top and cursor shows the same source
//! lines.
//!
//! The links come as they do for a reader: the document is opened with
//! the option `nav.implicit_links` off, the reader moves, the option is
//! turned on and `doc.links` starts the detection job, and the loop is
//! turned until `doc.finished` of the job is on the bus.

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use proptest::prelude::*;
use serde_json::json;

use super::{EventLoop, Size, caps, ok, temp_file};
use crate::Client;
use crate::front_end::Viewing;

const COMMAND: &str = "doc.implicit_links";

/// A paragraph: its source lines, each of up to 90 characters of words,
/// and whether its first line names `other.md`.
type Paragraph = (Vec<usize>, bool);

fn paragraphs() -> impl Strategy<Value = Vec<Paragraph>> {
    let lines = proptest::collection::vec(0usize..=90, 1..=40);
    proptest::collection::vec((lines, proptest::bool::weighted(0.2)), 1..=120)
}

/// The text of the document of `paragraphs`.
fn text(paragraphs: &[Paragraph]) -> String {
    let words = "lorem ipsum dolor sit amet ".repeat(4);
    let paragraph = |(i, (lines, linked)): (usize, &Paragraph)| -> String {
        let mut text: Vec<String> = lines
            .iter()
            .enumerate()
            .map(|(l, extra)| format!("P{i}L{l} {}", &words[..*extra]))
            .collect();
        if *linked {
            text.insert(0, "see other.md for the rest".to_owned());
        }
        text.join("\n")
    };
    let paragraphs: Vec<String> = paragraphs.iter().enumerate().map(paragraph).collect();
    paragraphs.join("\n\n")
}

/// A virtual client of `size` on the document `text`, beside an
/// `other.md`, opened with the option `nav.implicit_links` off; the
/// session's `doc.finished` events.
fn viewer(text: &str, size: Size) -> (tempfile::TempDir, EventLoop, Receiver<Published>) {
    let (tmp, path) = temp_file("reweave.md", text);
    std::fs::write(tmp.path().join("other.md"), "# Other\n").unwrap();
    let mut session = Session::with_extensions(&[crate::register]);
    session.set_cache_dir(None);
    session
        .dispatch(
            "config.set",
            json!({"name": "nav.implicit_links", "value": false}),
        )
        .unwrap();
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("doc.finished");
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (tmp, event_loop, finished)
}

/// Turns the loop by `job.list` until the detection job has been
/// collected, and one turn more.
fn until_job_collected(event_loop: &mut EventLoop, finished: &Receiver<Published>) {
    let started = Instant::now();
    while !finished
        .try_iter()
        .any(|event| event.data["command"] == COMMAND)
    {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "no {COMMAND} job was collected"
        );
        ok(event_loop, "job.list", json!({}));
        std::thread::sleep(Duration::from_millis(1));
    }
    ok(event_loop, "job.list", json!({}));
}

/// The case count: 24 unless `PROPTEST_CASES` says otherwise.
fn config() -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 24;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_reweave_keeps_a_height_pass_and_a_place_a_fresh_layout_makes(
        paragraphs in paragraphs(),
        width in 20u16..=100,
        height in 6u16..=30,
        percent in 0u8..=100,
        scroll in -20i64..=20,
    ) {
        let (_tmp, mut event_loop, finished) = viewer(&text(&paragraphs), Size { width, height });
        ok(&mut event_loop, "view.goto", json!({"target": "percent", "value": percent}));
        ok(&mut event_loop, "view.scroll", json!({"unit": "line", "count": scroll}));
        let before = event_loop.view_mut().area().position();
        ok(
            &mut event_loop,
            "config.set",
            json!({"name": "nav.implicit_links", "value": true}),
        );
        ok(&mut event_loop, "doc.links", json!({}));
        until_job_collected(&mut event_loop, &finished);
        let links = ok(&mut event_loop, "doc.links", json!({}));
        let mentions = paragraphs.iter().filter(|(_, linked)| *linked).count();
        prop_assert_eq!(links["complete"].clone(), json!(true));
        prop_assert_eq!(
            links["links"].as_array().map(Vec::len),
            Some(mentions),
            "a link for each mention: {}",
            links
        );

        let view = event_loop.view_mut().area_mut();
        prop_assert_eq!(view.position(), before, "the reweave keeps the place");

        // The height pass kept, against one measured anew.
        let (heights, starts) = view.measure.measured();
        let (heights, starts) = (heights.to_vec(), starts.to_vec());
        let options = view.layout_options();
        let measurer = view.measurer.as_ref().unwrap();
        let fresh = measurer(&view.pieces, view.text_width, &options, 0..heights.len());
        prop_assert_eq!(&heights, &fresh, "the heights kept are measured anew");
        let mut fresh_starts = vec![0];
        for height in &fresh {
            fresh_starts.push(fresh_starts.last().unwrap() + height.height);
        }
        prop_assert_eq!(&starts, &fresh_starts, "the starts kept are counted anew");

        // A fresh layout at the view's top and cursor.
        let (top, cursor) = (view.global_top(), view.global_cursor());
        let position = view.position();
        let width = u16::try_from(view.width).unwrap();
        view.lay_out(Some(width));
        prop_assert_eq!(
            (view.global_top(), view.global_cursor()),
            (top, cursor),
            "a fresh layout keeps the top and the cursor"
        );
        prop_assert_eq!(view.position(), position, "a fresh layout shows the same lines");
    }
}

/// Links that come while a search is typed change no row here, so the
/// next character goes on from the screen shown, as without them; and
/// Escape goes back to where the search began.
#[test]
fn links_that_change_no_row_do_not_scroll_a_search_being_typed() {
    let filler = |from: usize| (from..from + 12).map(|n| format!("filler {n}"));
    let marks = ["mark a", "mark b"].map(str::to_owned);
    let paragraphs: Vec<String> = std::iter::once("see other.md for the rest".to_owned())
        .chain(filler(0))
        .chain(marks)
        .chain(filler(20))
        .collect();
    let size = Size {
        width: 40,
        height: 10,
    };
    let typed = |event_loop: &mut EventLoop, text: &str| {
        let insert = json!({"action": "insert", "text": text});
        ok(event_loop, "prompt.edit", insert);
    };
    let (_tmp, mut event_loop, finished) = viewer(&paragraphs.join("\n\n"), size);
    ok(&mut event_loop, "view.column", json!({"enabled": true}));
    let began = event_loop.view_mut().area().position();
    ok(&mut event_loop, "prompt.open", json!({"kind": "search"}));
    typed(&mut event_loop, "mark ");
    let top = event_loop.view_mut().area().global_top();
    assert!(top > 0, "the match scrolls");
    ok(
        &mut event_loop,
        "config.set",
        json!({"name": "nav.implicit_links", "value": true}),
    );
    ok(&mut event_loop, "doc.links", json!({}));
    until_job_collected(&mut event_loop, &finished);
    let shown = event_loop.view_mut().area().document_shown().unwrap();
    assert_eq!(shown.links().count(), 1, "the link is woven in");
    typed(&mut event_loop, "b");
    assert_eq!(event_loop.view_mut().area().global_top(), top);
    ok(&mut event_loop, "prompt.abort", json!({}));
    assert_eq!(event_loop.view_mut().area().position(), began);
}

/// The links are on or off, and what the view shows has taken it up.
fn links_are(event_loop: &mut EventLoop, finished: &Receiver<Published>, on: bool) {
    let option = json!({"name": "nav.implicit_links", "value": on});
    ok(event_loop, "config.set", option);
    if on {
        until_job_collected(event_loop, finished);
    }
    let shown = event_loop.view_mut().area().document_shown().unwrap();
    assert_eq!(shown.links().count(), usize::from(on), "the premise");
}

/// Markdown shown as it is written has the same lines with links and
/// without: found links are put on the lines that are there.
#[test]
fn links_come_and_go_on_the_lines_of_markdown_as_it_is_written() {
    let size = Size {
        width: 40,
        height: 10,
    };
    let (_tmp, mut event_loop, finished) = viewer("see other.md\n\nend\n", size);
    ok(&mut event_loop, "view.format", json!({"enabled": false}));
    let shown = event_loop.view_mut().area().document_shown().unwrap();
    let before = shown.blocks.as_ptr();
    drop(shown);
    for on in [true, false] {
        links_are(&mut event_loop, &finished, on);
        let shown = event_loop.view_mut().area().document_shown().unwrap();
        assert_eq!(shown.blocks.as_ptr(), before, "links {on}");
    }
}

/// The lines of a text are made once, whatever comes for it: its links, in
/// the same request as the reload or later, in either view, or a reload of
/// the same text.
#[test]
fn a_text_is_made_as_it_is_written_once() {
    let size = Size {
        width: 40,
        height: 10,
    };
    let (tmp, mut event_loop, finished) = viewer("see other.md\n", size);
    let made = |event_loop: &mut EventLoop| event_loop.view_mut().area().made;
    ok(&mut event_loop, "view.format", json!({"enabled": false}));
    links_are(&mut event_loop, &finished, true);
    assert_eq!(made(&mut event_loop), 1, "its links came");
    ok(&mut event_loop, "doc.reload", json!({}));
    until_job_collected(&mut event_loop, &finished);
    assert_eq!(made(&mut event_loop), 1, "the same text again");
    std::fs::write(tmp.path().join("reweave.md"), "new: see other.md\n").unwrap();
    ok(&mut event_loop, "doc.reload", json!({}));
    until_job_collected(&mut event_loop, &finished);
    assert_eq!(made(&mut event_loop), 2, "another text, and its links");
    ok(&mut event_loop, "view.format", json!({"enabled": true}));
    links_are(&mut event_loop, &finished, false);
    ok(&mut event_loop, "view.format", json!({"enabled": false}));
    assert_eq!(
        made(&mut event_loop),
        2,
        "the links went while it was rendered"
    );
    let shown = event_loop.view_mut().area().document_shown().unwrap();
    assert_eq!(shown.links().count(), 0, "a link that is gone");
}

/// The URI of a link is worked out when a frame first shows it, not that of
/// every link of the document at each turn that brings links: in a large
/// file that took many frames.
#[test]
fn only_the_links_on_the_screen_get_their_uris() {
    let size = Size {
        width: 40,
        height: 10,
    };
    let text: String = (0..500)
        .map(|n| format!("[link {n}](f{n}.md)\n\n"))
        .collect();
    let (_tmp, mut event_loop, _finished) = viewer(&text, size);
    for enabled in [true, false] {
        ok(&mut event_loop, "view.format", json!({"enabled": enabled}));
        ok(&mut event_loop, "view.goto", json!({"target": "bottom"}));
        ok(&mut event_loop, "doc.reload", json!({}));
        event_loop.draw().unwrap();
        let known = event_loop.view_mut().area().uris_known();
        assert!(
            (1..100).contains(&known),
            "{known} URIs, rendered {enabled}"
        );
    }
}
