//! What held before any formula was held back: in a block with no more than
//! [`FEW`] none is, and the text on the screen stays where it is while those
//! above it are laid out.

use super::*;

/// The turns are those of today: what is known is laid out.
#[track_caller]
fn assert_never_waits(text: &str, formulas: usize) {
    let mut long = Long::new(text);
    for to in [1, 30, 31, formulas - 1, formulas] {
        long.know(0..to);
        assert_eq!(long.count(), (to, 0), "of {formulas}");
    }
}

#[test]
fn in_a_paragraph_with_two_hundred_none_waits() {
    assert_never_waits(&below(0..FEW), FEW);
}

#[test]
fn in_any_number_of_blocks_none_waits() {
    let blocks: String = (0..450).map(|n| format!("$$\nx_{{{n}}}\n$$\n\n")).collect();
    assert_never_waits(&format!("{}{blocks}", words(30)), 450);
    let short: String = (0..450).map(|n| format!("{}\n", lines(n..n + 1))).collect();
    assert_never_waits(&format!("{}{short}", words(30)), 450);
    let halves = format!("{}{}\n", below(0..FEW), lines(FEW..2 * FEW));
    assert_never_waits(&halves, 2 * FEW);
}

/// What the reader has on the screen and has selected.
fn seen(long: &mut Long) -> (Vec<String>, usize, Option<u64>, Result<Value, Value>) {
    let body = long.body();
    let selected = dispatch(&mut long.view, "sel.get", json!({}));
    let selected = selected.map(|got| got["text"].clone());
    let line = super::super::cursor_line(&mut long.view);
    let area = long.area();
    (body, area.cursor - area.top, line, selected)
}

/// The rows stand after the formulas: in their paragraph, and after it.
#[test]
fn the_text_on_the_screen_stays_when_formulas_above_it_are_laid_out() {
    let text = format!(
        "{}\\\n{}\n{}",
        lines(0..600).trim_end(),
        plain_rows(),
        words(80)
    );
    for (place, column, select) in [
        ("plain 15", false, false),
        ("plain 15", true, true),
        ("word 30", false, true),
        ("word 30", true, false),
    ] {
        let what = format!("{place}, {column}, {select}");
        let mut long = Long::new(&text);
        let line = 1 + text[..text.find(place).unwrap()].matches('\n').count();
        long.run("view.goto", json!({"target": "line", "value": line}));
        long.run("view.cursor", json!({"line": line + 6}));
        long.run("view.column", json!({ "enabled": column }));
        if select {
            let start = text.find(place).unwrap();
            let range = json!({"start": {"offset": start}, "end": {"offset": start + 30}});
            long.run("sel.set", json!({ "range": range }));
        }
        let before = seen(&mut long);
        assert!(before.0.iter().any(|row| row.contains(place)), "{what}");
        for to in [150, 250, 320, 520, 600] {
            long.know(0..to);
            assert_eq!(seen(&mut long), before, "{what}: {to}");
        }
        long.finish();
        assert_eq!(long.count(), (600, 0), "{what}");
        assert_eq!(seen(&mut long), before, "{what}");
    }
}
