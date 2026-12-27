//! Only the match of a search opens a drawn diagram (markdown 6,
//! mermaid-source), and once: not the place the reader has gone to since,
//! whatever has the view look again.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use proptest::prelude::*;
use serde_json::json;

const WHOLE: u16 = 140;

/// The search ends in a paragraph, the cursor goes on into a diagram, and
/// then the file is reloaded.
#[test]
fn a_reload_with_the_cursor_on_a_diagram_leaves_it_drawn() {
    let text = two();
    for on in [false, true] {
        for by_key in [false, true] {
            for new in [
                text.clone(),
                format!("{text}more\n"),
                format!("new\n\n{text}"),
            ] {
                let what = format!("the cursor mode {on}, by key {by_key}");
                let mut v = sized(&text, 60, WHOLE);
                let view = &mut v.view;
                key(view, "/");
                typed(view, "paragraph 11");
                key(view, "enter");
                cursor_mode(view, on);
                if by_key {
                    for _ in 0..4 {
                        key(view, "j");
                    }
                } else {
                    ok(view, "view.cursor", json!({"line": 27}));
                }
                assert!((25..=28).contains(&cursor(view)), "{what}: the premise");
                reload(&mut v, &new);
                settle(&mut v.view);
                assert_eq!(
                    frames(&mut v.view),
                    [frame_of(AB, 60), frame_of(CD, 60)],
                    "{what}"
                );
            }
        }
    }
}

/// What a reader does between searches, and what happens meanwhile.
#[derive(Debug, Clone)]
enum Step {
    /// A pattern typed, accepted or given up.
    Search(usize, bool),
    Next,
    Clear,
    Key(&'static str),
    Cursor(usize),
    Goto(usize),
    Column(bool),
    Resize(u16),
    Prompt,
    Written,
    /// A paragraph at the start of the file or at its end, or nothing new.
    Reload(usize),
}

/// Most of their matches are beside the diagrams, where a search leaves them
/// all drawn for the reader to go to.
const PATTERNS: [&str; 5] = ["elm", "a wood", "an ash", "Node1", "ash"];

fn step() -> impl Strategy<Value = Step> {
    let keys = ["j", "k", "ctrl-d", "ctrl-u", "g g", "G"];
    prop_oneof![
        3 => (0..PATTERNS.len(), any::<bool>()).prop_map(|(n, accept)| Step::Search(n, accept)),
        1 => Just(Step::Next),
        1 => Just(Step::Clear),
        4 => prop::sample::select(keys.to_vec()).prop_map(Step::Key),
        4 => (1..30usize).prop_map(Step::Cursor),
        1 => (1..30usize).prop_map(Step::Goto),
        1 => any::<bool>().prop_map(Step::Column),
        1 => (40..90u16).prop_map(Step::Resize),
        1 => Just(Step::Prompt),
        1 => Just(Step::Written),
        5 => (0..3usize).prop_map(Step::Reload),
    ]
}

/// Paragraphs and three diagrams, each with a node of its own.
fn wood() -> String {
    let diagram = |n: usize| {
        let source = format!("flowchart TD\n    x[Node{n}.] --> y[ash]\n");
        format!("the elm of a wood\n\n{}\nan ash\n\n", fenced(&source))
    };
    (0..3).map(diagram).collect()
}

/// The diagram that the offset `at` of `text` is in, by its number.
fn diagram_at(text: &str, at: usize) -> Option<usize> {
    let begun = text[..=at].matches("```mermaid").count();
    let fences = text[..at].matches("```").count();
    // On a fence of three characters `at` may stand before it or in it.
    let inside = fences % 2 == 1 || text[at..].starts_with("```");
    let number = if text[at..].starts_with("```mermaid") {
        begun
    } else {
        begun.checked_sub(1)?
    };
    inside.then_some(number)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        max_shrink_iters: 300,
        ..ProptestConfig::default()
    })]

    /// Whatever the reader and the file do, no diagram is open that no search
    /// of the reader has led into since the last clear.
    #[test]
    fn only_what_a_search_led_to_is_open(steps in prop::collection::vec(step(), 4..24)) {
        let mut text = wood();
        let mut v = sized(&text, 60, WHOLE);
        let mut led = std::collections::BTreeSet::new();
        let mut written = false;
        for step in &steps {
            let mut searched = false;
            let view = &mut v.view;
            match *step {
                Step::Search(n, accept) => {
                    key(view, "/");
                    typed(view, PATTERNS[n]);
                    settle(view);
                    if accept {
                        key(view, "enter");
                        searched = true;
                    } else {
                        key(view, "esc");
                    }
                }
                Step::Next => searched = dispatch(view, "search.next", json!({})).is_ok(),
                Step::Clear => {
                    run(view, "search.clear");
                    led.clear();
                }
                Step::Key(name) => {
                    for name in name.split(' ') {
                        key(view, name);
                    }
                }
                Step::Cursor(line) => {
                    let line = line.min(text.lines().count());
                    ok(view, "view.cursor", json!({"line": line}));
                }
                Step::Goto(line) => {
                    let line = line.min(text.lines().count());
                    ok(view, "nav.goto", json!({"path": v.path, "line": line}));
                }
                Step::Column(on) => cursor_mode(view, on),
                Step::Resize(width) => resize(view, width, WHOLE),
                Step::Prompt => {
                    key(view, "/");
                    key(view, "esc");
                }
                Step::Written => {
                    key(view, "=");
                    written = !written;
                }
                Step::Reload(kind) => {
                    text = match kind {
                        0 => format!("new\n\n{text}"),
                        1 => format!("{text}new\n\n"),
                        _ => text,
                    };
                    reload(&mut v, &text);
                }
            }
            let view = &mut v.view;
            if searched && !written {
                let at = usize::try_from(location(view).1).unwrap();
                led.extend(diagram_at(&text, at));
            }
            settle(view);
            if written {
                continue;
            }
            for n in 0..3 {
                let shown = node(view, &format!("Node{n}."));
                let expected = if led.contains(&n) { As::Source } else { As::Drawing };
                prop_assert_eq!(shown, expected, "diagram {} after {:?}", n, step);
            }
        }
    }
}
