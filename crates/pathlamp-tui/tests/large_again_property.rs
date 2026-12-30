//! Random steps in a large file of source that is read again, with the job
//! let go somewhere among them, end as in a viewer whose job was let go in
//! the moment of the reload, and that was reloaded in that moment (release 5,
//! large-file-read-again): what the reader does while the job is held is done
//! in the document that is shown, and the exchange finds the reader where the
//! reader then is. `large_again_places.rs` of pathlamp-core compares the
//! places with those of a session that parses at once.

mod large_again_common;

use std::path::Path;

use large_again_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use proptest::prelude::*;
use serde_json::{Value, json};

#[derive(Clone, Debug)]
enum Step {
    Key(&'static str),
    Command(&'static str, Value),
    GoTo(usize),
    Other,
    Resize(u16, u16),
}

fn run(view: &mut EventLoop, path: &Path, step: &Step) {
    match step {
        Step::Key(notation) => key(view, notation),
        Step::Command(method, params) => {
            asked(view, method, params.clone());
        }
        Step::GoTo(line) => {
            asked(view, "nav.goto", json!({"path": path, "line": line}));
        }
        Step::Other => {
            let other = path.with_file_name("other.md");
            asked(view, "doc.open", json!({ "path": other }));
        }
        Step::Resize(width, height) => {
            let (width, height) = (*width, *height);
            let size = Event::Resize(Size { width, height });
            view.sender().send(size).unwrap();
            view.turn().unwrap();
        }
    }
}

fn pressed(keys: &'static [&'static str]) -> impl Strategy<Value = Vec<Step>> {
    prop::sample::select(keys).prop_map(|key| vec![Step::Key(key)])
}

fn typed() -> impl Strategy<Value = Vec<Step>> {
    let patterns: Vec<&[&str]> = vec![
        &["i", "t", "e", "m", "_", "3"],
        &["c", "a", "l", "l"],
        &["n", "o", "w", "h", "e", "r", "e"],
    ];
    let ends = prop_oneof![3 => Just("enter"), 1 => Just("esc")];
    (prop::sample::select(patterns), ends).prop_map(|(pattern, end)| {
        let keys = ["/"].into_iter().chain(pattern.iter().copied());
        keys.chain([end]).map(Step::Key).collect()
    })
}

fn step() -> impl Strategy<Value = Vec<Step>> {
    prop_oneof![
        4 => (1..1000usize).prop_map(|line| vec![Step::GoTo(line)]),
        2 => Just(vec![Step::Key("m"), Step::Key("a")]),
        2 => Just(vec![Step::Key("'"), Step::Key("a")]),
        2 => Just(vec![Step::Command("nav.back", json!({}))]),
        1 => Just(vec![Step::Command("nav.forward", json!({}))]),
        1 => Just(vec![Step::Other]),
        5 => pressed(&["j", "k", "space", "b", "d", "u", "G", "n", "N"]),
        2 => typed(),
        1 => pressed(&["right", "left"]),
        1 => Just(vec![Step::Command("view.wrap", json!({}))]),
        1 => (30..130u16, 6..24u16).prop_map(|(width, height)| {
            // Then a move, as in `large_file_property.rs`.
            vec![Step::Resize(width, height), Step::Key("j"), Step::Key("k")]
        }),
        2 => pressed(&["v", "V", "w", "l", "$", "0", "esc"]),
    ]
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    prop::collection::vec(step(), 0..5).prop_map(|steps| steps.concat())
}

/// Lines put in at `at`, and one taken away further down: not one of the very
/// long ones, without which the file is small and read at once.
fn changed(text: &str, at: usize, lines: usize) -> String {
    let mut all: Vec<&str> = text.split_inclusive('\n').collect();
    let is_short = |line: &&str| line.len() < 1_000;
    let away = at + 200 + all[at + 200..].iter().position(is_short).unwrap();
    all.remove(away);
    all.splice(at..at, vec!["// put in\n"; lines]);
    all.concat()
}

fn info(view: &mut EventLoop, path: &Path) -> Value {
    asked(view, "doc.info", json!({ "path": path }))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20))]

    #[test]
    fn random_steps_end_as_with_a_reload_at_the_exchange(
        before in steps(),
        during in steps(),
        after in steps(),
        at in 0..900usize,
        lines in 1..30usize,
    ) {
        let (_tmp, path) = project("big.rs", &source());
        let mut views = [reading_again(&path), reading_again(&path)];
        std::fs::write(&path, changed(&source(), at, lines)).unwrap();
        for (n, (view, held)) in views.iter_mut().enumerate() {
            before.iter().for_each(|step| run(view, &path, step));
            if n == 0 {
                watcher_reloads(view, &path);
                let info = info(view, &path);
                prop_assert_eq!(&info["revision"], &json!(1), "not held: {}", info);
            }
            during.iter().for_each(|step| run(view, &path, step));
            if n == 1 {
                watcher_reloads(view, &path);
            }
            release(view, held);
            quiet(view);
            after.iter().for_each(|step| run(view, &path, step));
            quiet(view);
            prop_assert_eq!(&info(view, &path)["revision"], &json!(2));
        }
        let [(view, _), (expected, _)] = &mut views;
        for what in [
            "view.render", "view.cursor", "sel.get", "nav.history", "mark.list",
        ] {
            let got = asked(view, what, json!({}));
            prop_assert_eq!(got, asked(expected, what, json!({})), "{}", what);
        }
    }
}
