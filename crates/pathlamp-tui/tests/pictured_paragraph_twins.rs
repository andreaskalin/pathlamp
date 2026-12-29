//! A link definition right above a formula that begins its paragraph is on the
//! first row of the formula's room and shown nowhere (markdown 6,
//! text-beside-a-formula-has-its-row). So a viewer on a document with such
//! definitions shows after any steps the rows, the pictures and the cursor that
//! one on the same document without them does.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::Size;
use proptest::prelude::*;
use serde_json::{Value, json};

const HIGH: &str = "x^2";
const LOW: &str = "y";

/// A document with `lead` right before some of its formulas, all with a room.
fn text(lead: &str, above: usize) -> String {
    let quoted: String = lead.lines().map(|line| format!("> {line}\n")).collect();
    let indented = lead.replace('\n', "\n  ");
    let formulas = format!(
        "{lead}$${HIGH}$$\nbelow one\n\n{quoted}> $${LOW}$$\n> $${HIGH}$$\n> below two\n\n\
         - {indented}$$\n  {HIGH}\n  $$\n\n"
    );
    format!(
        "{}{formulas}{}{formulas}{}",
        "some words\n\n".repeat(above),
        "words that go on and wrap where the screen is narrow\n\n".repeat(4),
        paragraphs(0..9)
    )
}

#[derive(Debug, Clone)]
enum Step {
    Key(&'static str),
    Command(&'static str, Value),
    /// A reload with so many new paragraphs above.
    Reload(usize),
    /// To another document and back, on a screen of so many columns.
    Away(u16),
    /// To the text as it is written and back.
    Written,
}

fn step() -> impl Strategy<Value = Step> {
    let keys = vec!["j", "j", "j", "k", "k", "k", "v", "V", "esc", "n", "ctrl+o"];
    let scroll = (-12..13i32).prop_map(|count| {
        let params = json!({"unit": "line", "count": count});
        Step::Command("view.scroll", params)
    });
    let goto = prop::sample::select(vec!["top", "bottom"])
        .prop_map(|to| Step::Command("view.goto", json!({"target": to})));
    let mode = any::<bool>().prop_map(|on| Step::Command("view.column", json!({"enabled": on})));
    let set = (
        prop::sample::select(vec!["view.draw", "view.join_lines"]),
        any::<bool>(),
    );
    let set = set.prop_map(|(name, value)| {
        let params = json!({"name": name, "value": value});
        Step::Command("config.set", params)
    });
    let resize = (24..70u16, 6..24u16).prop_map(|(width, height)| {
        let size = json!({"width": width, "height": height});
        Step::Command("view.resize", size)
    });
    let find = prop::sample::select(vec!["below", "x", "words"]).prop_map(|pattern| {
        let params = json!({"pattern": pattern, "mode": "regex"});
        Step::Command("search.start", params)
    });
    prop_oneof![
        8 => prop::sample::select(keys).prop_map(Step::Key),
        4 => scroll,
        1 => goto,
        2 => mode,
        3 => set,
        3 => resize,
        2 => find,
        1 => Just(Step::Command("search.accept", json!({}))),
        2 => Just(Step::Command("search.clear", json!({}))),
        2 => (1..4usize).prop_map(Step::Reload),
        2 => prop::sample::select(vec![24, 40, 60]).prop_map(Step::Away),
        2 => Just(Step::Written),
    ]
}

/// What a reader sees of the document, without the line numbers of the status.
fn seen(v: &mut Viewer) -> Value {
    settle(&mut v.view);
    let pictures = pictures_on(&mut v.view);
    let pictures: Vec<String> = pictures.iter().map(|one| format!("{one:?}")).collect();
    json!({
        "rows": body(&mut v.view),
        "marks": marks(&mut v.view),
        "pictures": pictures,
        "cursor": screen_row(&mut v.view),
    })
}

fn take(v: &mut Viewer, step: &Step) {
    match step {
        Step::Written => {
            for _ in 0..2 {
                ok(&mut v.view, "view.format", json!({}));
                settle(&mut v.view);
            }
        }
        Step::Away(width) => {
            let other = v.path.with_file_name("other.md");
            std::fs::write(&other, "other\n").unwrap();
            ok(&mut v.view, "doc.open", json!({"path": other}));
            resize(&mut v.view, *width, 16);
            settle(&mut v.view);
            ok(&mut v.view, "nav.back", json!({}));
        }
        Step::Key(name) => {
            let _ = dispatch(&mut v.view, "keys.feed", json!({"keys": name}));
        }
        Step::Command(method, params) => {
            let _ = dispatch(&mut v.view, method, params.clone());
        }
        Step::Reload(above) => {
            let old = std::fs::read_to_string(&v.path).unwrap();
            reload(v, &format!("{}{old}", "new\n\n".repeat(*above)));
        }
    }
}

/// A viewer on [`text`], 60 by 16, with pictures.
fn opened(lead: &str, above: usize) -> Viewer {
    let setup = Setup {
        size: Size {
            width: 60,
            height: 16,
        },
        pictures: Some(Pictures::of([(HIGH, (7, 4)), (LOW, (4, 2))])),
        ..Setup::default()
    };
    viewer(&text(lead, above), setup)
}

/// Takes `steps` in both viewers, with `lead` and without.
fn assert_same(lead: &str, above: usize, steps: &[Step]) -> Result<(), TestCaseError> {
    let mut twins = [lead, ""].map(|lead| opened(lead, above));
    for (n, step) in steps.iter().enumerate() {
        let [with, without] = twins.each_mut().map(|v| {
            take(v, step);
            seen(v)
        });
        prop_assert_eq!(with, without, "step {} of {:?}", n, steps);
    }
    Ok(())
}

/// The first row of the picture is a row of it as the others are.
#[test]
fn the_screen_left_on_an_opened_formula_begins_with_its_first_row_again() {
    let find = json!({"pattern": "x", "mode": "regex"});
    let steps = [Step::Command("search.start", find), Step::Away(24)];
    assert_same("[a]: b\n", 0, &steps).unwrap();
}

/// A selection begun while a command searches, and the search then accepted,
/// which takes the session to the match on the second line of the document
/// with the definition and on its first without.
#[test]
fn a_search_accepted_while_selecting_marks_the_same_below_a_definition() {
    let find = json!({"pattern": "x", "mode": "regex"});
    let steps = [
        Step::Command("search.start", find),
        Step::Key("V"),
        Step::Command("search.accept", json!({})),
    ];
    assert_same("[a]: b\n", 0, &steps).unwrap();
}

/// The cursor is on the second row of the first formula's room, and is there
/// again, on the same row of the screen, when drawings are on again. Between
/// the two the document is reloaded with its source shown, where the row
/// begins with the definition, which is drawn nowhere.
#[test]
fn drawings_turned_on_again_after_a_reload_give_the_same_rows_below_a_definition() {
    let draw = |on: bool| {
        let params = json!({"name": "view.draw", "value": on});
        Step::Command("config.set", params)
    };
    let steps = [Step::Key("j"), draw(false), Step::Reload(1), draw(true)];
    assert_same("[a]: b\n", 0, &steps).unwrap();
}

/// The match the session is at is in a formula whose room begins above the
/// screen or on it, and the cursor's row is one of that room: `v` leaves it on
/// its row of the screen, as `V` and `sel.start` do.
#[test]
fn a_cursor_taken_up_after_a_scroll_is_on_the_screen() {
    let find = json!({"pattern": "x", "mode": "regex"});
    let start = json!({"mode": "char"});
    for lead in ["[a]: b\n", ""] {
        for count in [5, 7] {
            for take_up in [
                Step::Key("v"),
                Step::Key("V"),
                Step::Command("sel.start", start.clone()),
            ] {
                let scroll = json!({"unit": "line", "count": count});
                let steps = [
                    Step::Command("search.start", find.clone()),
                    Step::Command("view.scroll", scroll),
                    take_up.clone(),
                ];
                let mut v = opened(lead, 0);
                take(&mut v, &steps[0]);
                take(&mut v, &steps[1]);
                settle(&mut v.view);
                let before = screen_row(&mut v.view);
                take(&mut v, &steps[2]);
                settle(&mut v.view);
                assert_eq!(screen_row(&mut v.view), before, "{count} {take_up:?}");
                assert_same(lead, 0, &steps).unwrap();
            }
        }
    }
}

/// A row that shows two formulas and begins with the definition is that of the
/// first, also where drawings were off for a reload.
#[test]
fn a_row_of_two_formulas_is_the_first_ones_again() {
    let mut twins = ["[a]: b\n", ""].map(|lead| {
        let formulas = format!("{lead}$${HIGH}$$\nbelow\n$${LOW}$$\n\n");
        let text = format!("{formulas}{}", paragraphs(0..20));
        let setup = Setup {
            size: Size {
                width: 60,
                height: 16,
            },
            pictures: Some(Pictures::of([(HIGH, (7, 4)), (LOW, (4, 2))])),
            ..Setup::default()
        };
        viewer(&text, setup)
    });
    let [with, without] = twins.each_mut().map(|v| {
        let off = json!({"name": "view.draw", "value": false});
        let on = json!({"name": "view.draw", "value": true});
        take(v, &Step::Key("j"));
        settle(&mut v.view);
        let row = screen_row(&mut v.view);
        take(v, &Step::Command("config.set", off));
        take(v, &Step::Reload(1));
        take(v, &Step::Command("config.set", on));
        settle(&mut v.view);
        assert_eq!(screen_row(&mut v.view), row, "the row it was on");
        seen(v)
    });
    assert_eq!(with, without);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn a_definition_right_above_a_formula_changes_nothing_that_is_seen(
        lead in prop::sample::select(vec!["[a]: b\n", "[a]: b\n[c]: d\n"]),
        above in 0..5usize,
        steps in prop::collection::vec(step(), 1..14),
    ) {
        assert_same(lead, above, &steps)?;
    }
}
