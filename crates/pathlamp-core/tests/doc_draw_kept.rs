//! What the formulas of `doc.draw` leave as it was (markdown 6, formula-svg):
//! the results and errors of diagrams, and the viewer, which shows no formula
//! yet. In every build, with the feature `pictures` and without it.

mod doc_draw_common;

use doc_draw_common::{DIAGRAM, draw, opened, unsupported};
use pathlamp_core::command::code;
use serde_json::{Value, json};

/// Said at once, before any job.
#[test]
fn a_block_that_is_neither_a_diagram_nor_a_formula_is_an_error() {
    let text = "a $x^2$ b\n\n```tex\nx\n```\n\n```latex\nx\n```\n\n# $x$\n\n- item\n";
    let (mut session, _dir) = opened(text);
    for block in ["b1", "b2", "b3", "b4", "b5"] {
        for form in [json!(null), json!("text"), json!("svg")] {
            let error = session
                .dispatch("doc.draw", json!({"block": block, "as": form}))
                .unwrap_err();
            assert_eq!(error.code(), 1002, "{block}: {error:?}");
            assert_eq!(error.kind(), "doc.not_a_diagram", "{block}");
        }
    }
    let error = session
        .dispatch("doc.draw", json!({"block": "b9", "as": "svg"}))
        .unwrap_err();
    assert_eq!((error.code(), error.kind()), (1001, "doc.block_not_found"));
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    assert_eq!(jobs["jobs"], json!([]));
}

#[test]
fn as_is_text_or_svg() {
    let (mut session, _dir) = opened(&format!("```mermaid\n{DIAGRAM}```\n"));
    for wrong in [json!("png"), json!("SVG"), json!(""), json!(1)] {
        let error = session
            .dispatch("doc.draw", json!({"block": "b1", "as": wrong}))
            .unwrap_err();
        assert_eq!(error.code(), code::INVALID_PARAMS, "{wrong}: {error:?}");
    }
}

/// Every result a diagram had, among formulas, to the letter.
#[test]
fn diagrams_have_the_results_they_had() {
    let wide = "\
sequenceDiagram
    participant a as Reader of documents
    participant b as Viewer of documents
    participant c as Keeper of documents
    a->>b: open
    b->>c: read
";
    let text = format!(
        "$$\nx\n$$\n\n```mermaid\n{DIAGRAM}```\n\n```mermaid\npie title Pets\n  \"Dogs\" : 3\n\
         ```\n\n```mermaid\nflowchart LR\n  a[Open --> b]]\n```\n\n```mermaid\n{wide}```\n\n$$x$$\n"
    );
    let (mut session, _dir) = opened(&text);
    for form in [None, Some("text")] {
        let mut ask = |block: &str, more: Value| {
            let mut params = json!({"block": block});
            if let Some(form) = form {
                params["as"] = json!(form);
            }
            let more = more.as_object().unwrap().clone();
            params.as_object_mut().unwrap().extend(more);
            draw(&mut session, params)
        };
        let node = |text: &str| json!({"text": text, "role": "node"});
        let edge = |text: &str| json!({"text": text, "role": "edge"});
        let label = |text: &str| json!({"text": text, "role": "label"});
        let blank = |text: &str| json!({"text": text, "role": "blank"});
        let given = ask("b2", json!({"glyphs": "ascii"}));
        assert_eq!(given["block"], "b2", "{given}");
        assert_eq!(given["width"], 9, "{given}");
        assert_eq!(given.as_object().unwrap().len(), 3, "{given}");
        let given = ask("b2", json!({}));
        assert_eq!(given.as_object().unwrap().len(), 3, "{given}");
        assert_eq!(given["width"], 9, "{given}");
        let rows = given["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 9, "{given}");
        assert_eq!(rows[0], json!([node("┌───────┐")]));
        assert_eq!(
            rows[1],
            json!([node("│"), blank(" "), label("Alpha"), blank(" "), node("│")])
        );
        assert_eq!(rows[5][1], edge("▼"));
        assert_eq!(ask("b3", json!({})), unsupported("b3"));
        assert_eq!(
            ask("b4", json!({})),
            json!({"block": "b4", "reason": "invalid"})
        );
        let narrow = ask("b5", json!({"width": 20}));
        let needs = narrow["needs"].as_u64().unwrap();
        assert!(needs > 20, "{narrow}");
        assert_eq!(
            narrow,
            json!({"block": "b5", "reason": "too_narrow", "needs": needs})
        );
        assert_eq!(ask("b5", json!({"width": needs}))["width"], needs);
    }
}

/// Nothing is shown of a formula yet: a client starts no job for one.
#[test]
fn a_client_gets_no_drawing_of_a_formula() {
    use pathlamp_layout::Glyphs;
    use pathlamp_text::WidthOptions;
    let (mut session, _dir) = opened("$$\nx^2\n$$\n\n```math\ny\n```\n");
    let document = session.current_plain().unwrap().clone();
    let drawn = session.all_drawings(&document, 80, WidthOptions::default(), Glyphs::Unicode);
    assert!(drawn.is_empty());
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    assert_eq!(jobs["jobs"], json!([]));
}
