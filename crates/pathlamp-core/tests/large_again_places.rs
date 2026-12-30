//! Where a reader of a large file is after it was read again beside the loop
//! (release 5, large-file-read-again): the places are found again from where
//! they are when the new text is there, so they are those of a session that
//! reloads at once at that moment. The steps made while the job is held are
//! made in the document that is still open.

mod large_again_common;

use large_again_common::*;
use proptest::prelude::*;
use serde_json::{Value, json};

/// What a session has of places, anchors and all.
fn places(reader: &mut Reader) -> Value {
    json!({
        "location": reader.session.current_location(),
        "history": reader.call("nav.history", json!({})),
        "marks": reader.call("mark.list", json!({})),
    })
}

type Step = (&'static str, Value);

/// Runs `step`, whose path may be `big` or `other`; the answer, or the kind
/// of its error (nothing to go back to, no such mark).
fn run(reader: &mut Reader, project: &Project, name: &str, (method, params): &Step) -> Value {
    let mut params = params.clone();
    match params["path"].as_str() {
        Some("big") => params["path"] = json!(project.path(name)),
        Some("other") => params["path"] = json!(project.path("other.md")),
        _ => {}
    }
    match reader.ask(method, params) {
        Ok(answer) => answer,
        Err(error) => json!(error.kind()),
    }
}

/// The large file `name`, read again.
struct Again<'a> {
    name: &'a str,
    old: &'a str,
    /// Written, and reloaded, one after another while the job of the first
    /// is held.
    new: &'a [String],
    before: &'a [Step],
    /// The steps while the job is held.
    during: &'a [Step],
    after: &'a [Step],
}

impl Again<'_> {
    /// The readers of two sessions, that whose job is held and the one that
    /// reloads at once when the job has ended, and what each answered to the
    /// steps after.
    #[track_caller]
    fn ends_as_at_once(&self) -> [Reader; 2] {
        let project = Project::new();
        let path = project.file(self.name, self.old);
        let mut held = parsed(&path);
        let mut at_once = Reader::at_once();
        at_once.open(&path);
        for step in self.before {
            let answers = [&mut held, &mut at_once].map(|r| run(r, &project, self.name, step));
            assert_eq!(answers[0], answers[1], "before: {step:?}");
        }
        assert_eq!(places(&mut held), places(&mut at_once), "before");
        for (n, text) in self.new.iter().enumerate() {
            project.file(self.name, text);
            let answer = held.call("doc.reload", json!({ "path": path }));
            assert_eq!(answer["revision"], 1, "not held: {answer}");
            assert_eq!(answer["complete"], false, "not held: {answer}");
            assert_eq!(places(&mut held), places(&mut at_once), "reload {n}");
        }
        for step in self.during {
            let answers = [&mut held, &mut at_once].map(|r| run(r, &project, self.name, step));
            assert_eq!(answers[0], answers[1], "while it is held: {step:?}");
        }
        assert_eq!(places(&mut held), places(&mut at_once), "while it is held");
        held.release();
        // The first text, and the last.
        let mut taken_in: Vec<&String> = self.new.iter().collect();
        taken_in.drain(1..self.new.len().max(2) - 1);
        for text in &taken_in {
            project.file(self.name, text);
            at_once.call("doc.reload", json!({ "path": path }));
        }
        let revision = json!(1 + taken_in.len());
        assert_eq!(held.info(&path)["revision"], revision);
        assert_eq!(at_once.info(&path)["revision"], revision);
        assert_eq!(places(&mut held), places(&mut at_once), "after the reload");
        let matches = ("search.matches", json!({}));
        for step in std::iter::once(&matches).chain(self.after) {
            let answers = [&mut held, &mut at_once].map(|r| run(r, &project, self.name, step));
            assert_eq!(answers[0], answers[1], "after: {step:?}");
            assert_eq!(places(&mut held), places(&mut at_once), "after {step:?}");
        }
        [held, at_once]
    }
}

fn to(line: usize) -> Step {
    ("nav.goto", json!({"path": "big", "line": line}))
}

fn step(method: &'static str) -> Step {
    (method, json!({}))
}

/// The line, from 1, that the reader is on.
fn line(reader: &Reader) -> usize {
    let location = json!(reader.session.current_location());
    let offset = &location["pos"]["offset"];
    let offset = usize::try_from(offset.as_u64().expect("an offset")).unwrap();
    text(reader)[..offset].matches('\n').count() + 1
}

/// Five lines more at the top, a line that is gone far down, and more at the
/// end.
fn edited(text: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let far = lines.len() / 2;
    let kept = lines.iter().enumerate().filter(|(n, _)| *n != far);
    let kept: String = kept.map(|(_, line)| *line).collect();
    format!("{}{kept}at the end\n", "1,new,x,2,y\n".repeat(5))
}

#[track_caller]
fn the_places_stay(name: &str, old: &str) {
    let mark = |name: &str| ("mark.set", json!({ "name": name }));
    let jump = |name: &str| ("mark.jump", json!({ "name": name }));
    let again = Again {
        name,
        old,
        new: &[edited(old)],
        before: &[
            to(200),
            mark("a"),
            to(500),
            ("nav.goto", json!({"path": "other", "line": 3})),
            to(700),
            ("nav.update", json!({"top_line": 690, "hscroll": 1})),
        ],
        during: &[],
        after: &[
            step("nav.back"),
            step("nav.back"),
            step("nav.forward"),
            jump("a"),
        ],
    };
    again.ends_as_at_once();
}

#[test]
fn the_place_the_history_and_the_marks_are_found_again_in_markdown() {
    the_places_stay("big.md", &markdown());
}

#[test]
fn the_place_the_history_and_the_marks_are_found_again_in_a_table() {
    the_places_stay("big.csv", &csv());
}

/// The reader has moved while the job was held: it is the place gone to that
/// is found again, and not the one of the change.
#[test]
fn a_reader_who_moved_while_the_job_was_held_keeps_the_new_place() {
    let old = csv();
    let again = Again {
        name: "big.csv",
        old: &old,
        new: &[edited(&old)],
        before: &[to(300)],
        during: &[to(900), ("mark.set", json!({"name": "m"})), to(1200)],
        after: &[],
    };
    let [mut held, _] = again.ends_as_at_once();
    assert_eq!(line(&held), 1205);
    held.call("mark.jump", json!({"name": "m"}));
    assert_eq!(line(&held), 905);
}

/// It has gone to another document meanwhile, and is not brought back.
#[test]
fn a_reader_who_left_while_the_job_was_held_is_not_moved() {
    let old = markdown();
    let again = Again {
        name: "big.md",
        old: &old,
        new: &[edited(&old)],
        before: &[to(300)],
        during: &[("nav.goto", json!({"path": "other", "line": 3}))],
        after: &[step("nav.back")],
    };
    let [held, _] = again.ends_as_at_once();
    assert_eq!(line(&held), 305);
}

/// Begun before the change or while the job is held, a search goes on in the
/// new text, and ends where it began.
#[test]
fn a_search_in_progress_goes_on_in_the_new_text() {
    let old = markdown();
    let start = ("search.start", json!({"pattern": "one of"}));
    let search = [to(700), start, step("search.next")];
    let after = [
        step("search.next"),
        step("search.next"),
        step("search.prev"),
        step("search.abort"),
    ];
    let new = [edited(&old)];
    for held in [false, true] {
        let (before, during): (&[Step], &[Step]) =
            if held { (&[], &search) } else { (&search, &[]) };
        let again = Again {
            name: "big.md",
            old: &old,
            new: &new,
            before,
            during,
            after: &after,
        };
        again.ends_as_at_once();
    }
}

fn any_step() -> impl Strategy<Value = Step> {
    let names = || prop::sample::select(vec!["a", "B"]);
    let patterns = prop::sample::select(vec!["one of", "name 1", "7", "nowhere"]);
    prop_oneof![
        6 => (1..1500usize).prop_map(to),
        2 => (1..1400usize, 0..4usize).prop_map(|(top, side)| {
            ("nav.update", json!({"top_line": top, "hscroll": side}))
        }),
        1 => Just(("nav.goto", json!({"path": "other", "line": 3}))),
        3 => names().prop_map(|name| ("mark.set", json!({ "name": name }))),
        2 => names().prop_map(|name| ("mark.jump", json!({ "name": name }))),
        2 => Just(step("nav.back")),
        1 => Just(step("nav.forward")),
        2 => patterns.prop_map(|pattern| ("search.start", json!({ "pattern": pattern }))),
        2 => Just(step("search.next")),
        1 => Just(step("search.prev")),
        1 => Just(step("search.accept")),
        1 => Just(step("search.abort")),
    ]
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    prop::collection::vec(any_step(), 0..6)
}

/// A change of a line of the text: put before it, taken away or changed.
fn edits() -> impl Strategy<Value = Vec<(usize, u8)>> {
    prop::collection::vec((0..1400usize, 0..3u8), 1..5)
}

fn changed(text: &str, edits: &[(usize, u8)]) -> String {
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
    for (at, how) in edits {
        let at = at % lines.len();
        match how {
            0 => lines.insert(at, "12,put,before,it,x\n".into()),
            1 => {
                lines.remove(at);
            }
            _ => lines[at].insert_str(0, "changed "),
        }
    }
    lines.concat()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Random steps before the change, while the job is held and after it,
    /// with one change or several while the job runs.
    #[test]
    fn random_steps_end_as_with_a_reload_at_once(
        table in proptest::bool::ANY,
        versions in prop::collection::vec(edits(), 1..4),
        before in steps(),
        during in steps(),
        after in steps(),
    ) {
        let (name, old) = if table { ("big.csv", csv()) } else { ("big.md", markdown()) };
        let new: Vec<String> = versions
            .iter()
            .scan(old.clone(), |text, edits| {
                *text = changed(text, edits);
                Some(text.clone())
            })
            .collect();
        let again = Again {
            name,
            old: &old,
            new: &new,
            before: &before,
            during: &during,
            after: &after,
        };
        again.ends_as_at_once();
    }
}
