//! The wheel over a selection ([`crate::remembered`]), over random documents,
//! turns, layouts and keys: what is selected stays until a key moves or
//! changes it, the view's own cursor is on the screen at all times, and in the
//! cursor mode a key does what it does in a twin whose wheel was never turned.

use pathlamp_core::runtime::{Mouse, MouseButton};
use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

use Step::*;

use super::{
    Event, EventLoop, Size, Viewing, dispatch, mouse_caps, ok, read_whole, temp_file, viewing_with,
};

#[path = "../../tests/no_watch/mod.rs"]
mod no_watch;

const HEIGHT: u16 = 14;

/// Documents with rows of all kinds, of about a hundred lines and more.
const NAMES: [&str; 4] = ["wrapped.txt", "blocks.md", "table.csv", "long.md"];

fn text(name: &str) -> String {
    let words = |count: usize| "some words ".repeat(count);
    match name {
        "wrapped.txt" => (1..=90)
            .map(|n| match n % 9 {
                0 => "\n".to_owned(),
                _ => format!("line {n:03} {}\n", words(n % 17)),
            })
            .collect(),
        "blocks.md" => (1..=20)
            .map(|n| {
                let (body, cell) = (words(n * 3 % 25), words(n % 7));
                format!(
                    "# Head {n}\n\npara {n} *em* {body}\n\n- item {n}\n- two\n\n\
                     ```text\ncode {n}\n\nmore\n```\n\n| a | b |\n|---|---|\n| x{n} | {cell} |\n\n"
                )
            })
            .collect(),
        "table.csv" => (0..100)
            .map(|n| match n {
                0 => "name,age,note\n".to_owned(),
                _ => format!("n{n},{n},{}\n", words(n % 8)),
            })
            .collect(),
        _ => (1..=1200)
            .map(|n| format!("## H {n}\n\npara {n} *em* {}\n\n", words(n % 30)))
            .collect(),
    }
}

#[derive(Debug, Clone)]
enum Step {
    /// Turned in the one viewer alone.
    Wheel(bool, usize),
    Width(u16),
    /// Lines wrapped or chopped: those of the block the cursor is in, else of
    /// the document.
    Wrap,
    /// `=`: another view of a document that has two.
    Format,
    /// Lines written above everything, and the file read again.
    Reload,
    Key(&'static str),
}

const KEYS: [&str; 17] = [
    "j", "k", "h", "l", "w", "b", "e", "0", "$", "{", "}", "v", "V", "G", "g g", "down", "tab",
];

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        5 => (any::<bool>(), prop_oneof![1..20_usize, 1..300_usize])
            .prop_map(|(down, ticks)| Wheel(down, ticks)),
        1 => (24..90_u16).prop_map(Width),
        1 => Just(Wrap),
        1 => Just(Format),
        1 => Just(Reload),
        5 => prop::sample::select(KEYS.to_vec()).prop_map(Key),
    ]
}

struct Viewer {
    view: EventLoop,
    dir: TempDir,
    name: &'static str,
}

impl Viewer {
    fn new(name: &'static str) -> Self {
        let (dir, path) = temp_file(name, &text(name));
        let size = Size {
            width: 50,
            height: HEIGHT,
        };
        let (mut view, _) = viewing_with(&path, size, false, mouse_caps());
        // Else a file written here is read once more when its watcher has
        // heard of it, in the one viewer before the other.
        no_watch::unwatched(view.session_mut());
        Viewer { view, dir, name }
    }

    fn gesture(&mut self, gesture: Mouse) {
        self.view.sender().send(Event::Mouse(gesture)).unwrap();
        self.view.turn().unwrap();
    }

    /// Takes `step`; what `view.wrap` answered, else null.
    fn run(&mut self, step: &Step) -> Value {
        let view = &mut self.view;
        let mut answer = Value::Null;
        match *step {
            Wheel(down, ticks) => {
                let (col, row) = (10, 5);
                for _ in 0..ticks {
                    self.gesture(Mouse::Wheel { down, col, row });
                }
            }
            Width(width) => {
                let size = json!({ "width": width, "height": HEIGHT });
                ok(view, "view.resize", size);
            }
            Wrap => answer = ok(view, "view.wrap", json!({})),
            Format => {
                let _ = dispatch(view, "view.format", json!({}));
            }
            Reload => {
                let path = self.dir.path().join(self.name);
                let text = std::fs::read_to_string(&path).unwrap();
                let added = if self.name == "table.csv" {
                    ""
                } else {
                    "top\n\n"
                };
                std::fs::write(&path, format!("{added}{text}")).unwrap();
                ok(view, "doc.reload", json!({}));
                read_whole(view);
            }
            Key(keys) => {
                ok(view, "keys.feed", json!({ "keys": keys }));
            }
        }
        self.view.draw().unwrap();
        answer
    }

    /// The selection, or null.
    fn selected(&mut self) -> Value {
        dispatch(&mut self.view, "sel.get", json!({})).unwrap_or_default()
    }

    /// What a reader has of the place: the line and the character.
    fn cursor(&mut self) -> Value {
        let at = ok(&mut self.view, "view.cursor", json!({}));
        json!([at["line"], at["col"], at["offset"]])
    }

    /// The view's own cursor is on one of its rows of the screen.
    fn is_on_screen(&mut self) -> bool {
        let area = self.view.view_mut().area();
        let top = area.global_top();
        (top..top + usize::from(HEIGHT) - 2).contains(&area.global_cursor())
    }
}

/// Selects in the cursor mode, from `line` on.
fn in_mode(viewer: &mut Viewer, line: usize, by_lines: bool) {
    ok(&mut viewer.view, "view.cursor", json!({ "line": line }));
    let mode = if by_lines { "line" } else { "char" };
    ok(&mut viewer.view, "sel.start", json!({ "mode": mode }));
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(32) })]

    #[test]
    fn in_the_mode_a_key_does_what_it_does_without_the_wheel(
        name in prop::sample::select(NAMES.to_vec()),
        line in 1..80_usize,
        by_lines in any::<bool>(),
        steps in prop::collection::vec(step(), 1..25),
    ) {
        let (mut viewer, mut twin) = (Viewer::new(name), Viewer::new(name));
        in_mode(&mut viewer, line, by_lines);
        in_mode(&mut twin, line, by_lines);
        // Markdown as it is written has other rows, and a selection by rows is
        // of others then, with the cursor put on the nearest it has.
        let compares = |step: &&Step| !(matches!(step, Format) && name.ends_with(".md"));
        for (at, step) in steps.iter().filter(compares).enumerate() {
            let marked = viewer.selected();
            let answer = viewer.run(step);
            if !matches!(step, Wheel(..)) {
                prop_assert_eq!(answer, twin.run(step), "{} {:?}", at, step);
            }
            prop_assert!(viewer.is_on_screen(), "{at} {step:?}");
            // In another layout the cursor may be on the next character, for
            // want of its own; the wheel's selection is what it was until then.
            match step {
                Wheel(..) => prop_assert_eq!(viewer.selected(), marked, "{} {:?}", at, step),
                Key(_) => {
                    prop_assert_eq!(viewer.selected(), twin.selected(), "{} {:?}", at, step);
                }
                _ => {}
            }
            prop_assert_eq!(viewer.cursor(), twin.cursor(), "{} {:?}", at, step);
            if twin.selected().is_null() {
                // A reload has ended it.
                for each in [&mut viewer, &mut twin] {
                    let mode = if by_lines { "line" } else { "char" };
                    ok(&mut each.view, "sel.start", json!({ "mode": mode }));
                }
            }
        }
    }

    #[test]
    fn a_pointed_selection_stays_until_a_key(
        name in prop::sample::select(NAMES.to_vec()),
        line in 1..80_usize,
        (from, to) in ((1..40_u16, 3..12_u16), (1..40_u16, 3..12_u16)),
        steps in prop::collection::vec(step(), 1..25),
    ) {
        let mut viewer = Viewer::new(name);
        ok(&mut viewer.view, "view.cursor", json!({ "line": line }));
        viewer.gesture(Mouse::Drag { button: MouseButton::Left, from, to });
        // The mode selects by rows, which are others in another layout.
        let stays_out = |step: &&Step| !matches!(step, Key("v" | "V"));
        for (at, step) in steps.iter().filter(stays_out).enumerate() {
            // A new layout moves no more than the wheel does; without a turn
            // before it that is no matter of the wheel.
            viewer.run(&Wheel(true, 1));
            let marked = viewer.selected();
            viewer.run(step);
            prop_assert!(viewer.is_on_screen(), "{at} {step:?}");
            if !matches!(step, Key(_) | Reload) {
                prop_assert_eq!(viewer.selected(), marked, "{} {:?}", at, step);
            }
        }
    }
}
