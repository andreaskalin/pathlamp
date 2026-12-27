//! Guard (markdown 6, formulas-in-the-model): with formulas in a document,
//! the switch to the text as it is written, a selection and the marks of a
//! search are as before.

mod written_common;

use serde_json::json;
use written_common::*;

const TEXT: &str = "\
# About $x_1$

a $x_2 + y_2$ b, $5 and $10

$$
x_3
$$

```math
x_4
```
";

#[test]
fn the_text_is_shown_as_it_is_written_and_rendered_again() {
    let mut v = viewer(TEXT);
    let rendered = v.body();
    v.write_out();
    let lines: Vec<&str> = TEXT.lines().collect();
    assert_eq!(v.body()[..lines.len()], lines[..]);
    v.render();
    assert_eq!(v.body(), rendered);
}

#[test]
fn a_selection_over_a_formula_copies_what_is_written() {
    let mut v = viewer(TEXT);
    let at = |text: &str| TEXT.find(text).unwrap();
    let (start, end) = (at("a $x_2"), at(", $5"));
    let range = json!({ "start": { "offset": start }, "end": { "offset": end } });
    v.ok("sel.set", json!({ "range": range }));
    v.ok("sel.yank", json!({ "target": "selection" }));
    assert_eq!(copied().as_deref(), Some("a $x_2 + y_2$ b"));
}

#[test]
fn a_match_in_a_formula_is_marked() {
    let mut v = viewer(TEXT);
    for tex in ["x_1", "x_2", "x_3", "x_4"] {
        v.ok("search.start", json!({ "pattern": tex }));
        v.ok("search.accept", json!({}));
        let marked = v.marked(tex);
        assert!(!marked.is_empty(), "{tex}: {:#?}", v.body());
        assert!(marked.iter().all(|mark| *mark), "{tex}: {:#?}", v.body());
    }
}
