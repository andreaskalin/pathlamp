//! Stepping one line at a time through a document, down and up, puts
//! the cursor on every layout row, whatever the length and the margin.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap();
        }
    }
}

fn index(event_loop: &mut EventLoop) -> u64 {
    dispatch(event_loop, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn line_steps_visit_every_layout_row_in_both_directions(
        paragraphs in 1usize..40,
        height in 5u16..16,
        margin in 0usize..5,
    ) {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-tui-scroll-rows-")
            .tempdir()
            .unwrap();
        let dir = tmp.path();
        let text = (1..=paragraphs).map(|i| format!("Paragraph {i}")).collect::<Vec<_>>().join("\n\n") + "\n";
        let path = dir.join(format!("{paragraphs}-{height}-{margin}.md"));
        std::fs::write(&path, text).unwrap();
        let session = Session::with_extensions(&[pathlamp_tui::register]);
        let size = Size { width: 40, height };
        let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.view_mut().set_margin(margin);
        view.draw().unwrap();
        let last = (2 * paragraphs - 2) as u64;
        prop_assert_eq!(index(&mut view), 0);
        for want in 1..=last {
            dispatch(&mut view, "view.scroll", json!({"unit": "line", "count": 1}));
            prop_assert_eq!(index(&mut view), want, "down");
        }
        for want in (0..last).rev() {
            dispatch(&mut view, "view.scroll", json!({"unit": "line", "count": -1}));
            prop_assert_eq!(index(&mut view), want, "up");
        }
    }
}
