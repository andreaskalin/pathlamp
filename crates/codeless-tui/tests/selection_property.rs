//! Selections over random text: `sel.set` then `sel.get` is the source
//! slice, on character and cluster boundaries, and the cells drawn in
//! the selection style are exactly the cells of the selected text.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};
use unicode_segmentation::UnicodeSegmentation;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing(text: &str) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-selprop-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.txt");
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn piece() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "a",
        "bc",
        "é",
        "日",
        " ",
        "\n",
        "\r\n",
        "e\u{301}",
        "👨\u{200d}👩\u{200d}👧",
    ])
}

fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(piece(), 1..30).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn sel_get_is_the_source_slice_on_cluster_boundaries(
        doc in text(),
        a in 0usize..200,
        b in 0usize..200,
    ) {
        let (a, b) = (a % (doc.len() + 1), b % (doc.len() + 1));
        let (lo, hi) = (a.min(b), a.max(b));
        let mut view = viewing(&doc);
        let set = dispatch(
            &mut view,
            "sel.set",
            json!({"range": {"start": {"offset": a}, "end": {"offset": b}}}),
        );
        if lo == hi {
            let error = set.unwrap_err();
            prop_assert_eq!(error["data"]["kind"].as_str(), Some("sel.empty_range"));
            return Ok(());
        }
        set.unwrap();
        let got = dispatch(&mut view, "sel.get", json!({})).unwrap();
        let start = usize::try_from(got["range"]["start"]["offset"].as_u64().unwrap()).unwrap();
        let end = usize::try_from(got["range"]["end"]["offset"].as_u64().unwrap()).unwrap();
        prop_assert!(start <= lo && hi <= end, "{start}..{end} holds {lo}..{hi}");
        prop_assert!(doc.is_char_boundary(start) && doc.is_char_boundary(end));
        prop_assert_eq!(got["text"].as_str().unwrap(), &doc[start..end]);
        let bounds: Vec<usize> = doc
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain([doc.len()])
            .collect();
        prop_assert!(bounds.contains(&start) && bounds.contains(&end));
    }
}

fn narrow_piece() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["a", "b", "é", "日", "日"])
}

fn lines() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec(
        prop::collection::vec(narrow_piece(), 0..8).prop_map(|p| p.concat()),
        1..6,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn the_cells_drawn_selected_are_exactly_the_cells_of_the_selected_text(
        lines in lines(),
        a in 0usize..200,
        b in 0usize..200,
    ) {
        let doc = lines.join("\n") + "\n";
        let (a, b) = (a % (doc.len() + 1), b % (doc.len() + 1));
        prop_assume!(a != b);
        let mut view = viewing(&doc);
        dispatch(
            &mut view,
            "sel.set",
            json!({"range": {"start": {"offset": a}, "end": {"offset": b}}}),
        )
        .unwrap();
        let got = dispatch(&mut view, "sel.get", json!({})).unwrap();
        let start = usize::try_from(got["range"]["start"]["offset"].as_u64().unwrap()).unwrap();
        let end = usize::try_from(got["range"]["end"]["offset"].as_u64().unwrap()).unwrap();
        // The model: the cells of the selected characters, and one cell
        // on each blank row between the first and the last row that has
        // a selected character (P53).
        let mut offset = 0;
        let mut model: Vec<Vec<char>> = Vec::new();
        for line in &lines {
            let mut expected = vec!['.'; 40];
            let mut col = 0;
            for c in line.chars() {
                let width = if c == '日' { 2 } else { 1 };
                if (start..end).contains(&offset) {
                    expected[col..col + width].fill('S');
                }
                col += width;
                offset += c.len_utf8();
            }
            offset += 1;
            model.push(expected);
        }
        let marked: Vec<usize> = (0..lines.len()).filter(|&y| model[y].contains(&'S')).collect();
        if let (Some(&first), Some(&last)) = (marked.first(), marked.last()) {
            for y in first..last {
                if lines[y].is_empty() {
                    model[y][0] = 'S';
                }
            }
        }
        for (y, expected) in model.into_iter().enumerate() {
            let shown: Vec<char> = (0..40u16)
                .map(|x| {
                    let style = view
                        .front_end()
                        .style_at(x, u16::try_from(y + 1).unwrap())
                        .unwrap();
                    if style.reverse { 'S' } else { '.' }
                })
                .collect();
            prop_assert_eq!(shown, expected, "row {} of {:?} selecting {}..{}", y, lines, start, end);
        }
    }
}
