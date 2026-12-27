//! `doc.draw` of a formula through `Session::dispatch` (markdown 6,
//! formula-svg): a job whose result is an SVG and its size, or the reason why
//! there is none. In a build without the feature `pictures` that is always
//! `unsupported`.

mod doc_draw_common;
#[cfg(feature = "pictures")]
#[path = "../../../test-support/svg.rs"]
mod svg;

use doc_draw_common::{DIAGRAM, draw, opened, unsupported};
use pathlamp_core::Session;
use serde_json::{Value, json};

/// The ids of the math blocks in `blocks`, at any depth, and their TeX.
fn formulas(blocks: &Value, found: &mut Vec<(String, String)>) {
    for block in blocks.as_array().into_iter().flatten() {
        if block["kind"] == "math" {
            let text = |name: &str| block[name].as_str().unwrap().to_owned();
            found.push((text("id"), text("tex")));
        }
        formulas(&block["children"], found);
    }
}

fn formulas_of(session: &mut Session) -> Vec<(String, String)> {
    let given = session.dispatch("doc.blocks", json!({})).unwrap();
    let mut found = Vec::new();
    formulas(&given["blocks"], &mut found);
    found
}

// ---- With and without the feature ----

#[test]
fn a_diagram_as_an_svg_is_unsupported() {
    let (mut session, _dir) = opened(&format!("```mermaid\n{DIAGRAM}```\n\n```mermaid\n```\n"));
    for params in [
        json!({"block": "b1", "as": "svg"}),
        json!({"block": "b1", "as": "svg", "width": 1, "glyphs": "ascii"}),
    ] {
        assert_eq!(draw(&mut session, params), unsupported("b1"));
    }
    // The rows are there as before, asked for next.
    let rows = draw(&mut session, json!({"block": "b1"}));
    assert_eq!(rows["width"], 9, "{rows}");
    // One with nothing in it too.
    let params = json!({"block": "b2", "as": "svg"});
    assert_eq!(draw(&mut session, params), unsupported("b2"));
}

#[test]
fn a_formula_as_text_is_unsupported() {
    let (mut session, _dir) = opened("$$\nx^2\n$$\n\n```math\n\\nosuch\n```\n");
    for block in ["b1", "b2"] {
        let params = json!({"block": block, "as": "text", "width": 40});
        assert_eq!(draw(&mut session, params), unsupported(block));
    }
}

// ---- Without it ----

#[cfg(not(feature = "pictures"))]
#[test]
fn without_the_feature_every_formula_is_unsupported() {
    let text = "$$\nx^2\n$$\n\n```math\n\\nosuch{\n```\n\n> $$y$$\n";
    let (mut session, _dir) = opened(text);
    let found = formulas_of(&mut session);
    assert_eq!(found.len(), 3, "{found:?}");
    for (block, _) in found {
        for form in [json!(null), json!("svg"), json!("text")] {
            let params = json!({"block": block, "as": form});
            assert_eq!(draw(&mut session, params), unsupported(&block));
        }
    }
}

// ---- With it ----

/// What is wrong with a result that should be the SVG of the block `block`.
#[cfg(feature = "pictures")]
#[track_caller]
fn drawn(result: &Value, block: &str) -> svg::Drawn {
    let mut names: Vec<_> = result.as_object().unwrap().keys().collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["block", "depth", "height", "svg", "width"],
        "{result}"
    );
    assert_eq!(result["block"], block);
    let em = |name: &str| result[name].as_f64().expect("a number");
    let text = result["svg"].as_str().expect("a text");
    let drawn = svg::formula(text, em("width"), em("height"), em("depth"));
    let drawn = drawn.unwrap_or_else(|wrong| panic!("{wrong}: {text}"));
    assert!(drawn.outside() < svg::ROUNDING, "{}", drawn.outside());
    drawn
}

/// The command gives what the crate that draws does, for a displayed formula.
#[cfg(feature = "pictures")]
#[test]
fn every_kind_of_formula_is_an_svg_with_its_size() {
    let all = [
        r"\frac{a+b}{c}",
        r"\sqrt{x} + \sqrt[3]{y}",
        r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
        "\\begin{aligned}\na &= b + c \\\\\nd &= e\n\\end{aligned}",
        r"\sum_{i=1}^{n} i^2",
        r"\begin{cases} 1 & x > 0 \\ 0 & \text{otherwise} \end{cases}",
        r"\ce{2H2 + O2 -> 2H2O}",
    ];
    let text = all.map(|tex| format!("$$\n{tex}\n$$\n")).join("\n");
    let (mut session, _dir) = opened(&text);
    let found = formulas_of(&mut session);
    assert_eq!(found.len(), all.len(), "{found:?}");
    for (block, tex) in found {
        let result = draw(&mut session, json!({"block": block}));
        assert!(!drawn(&result, &block).shapes.is_empty());
        let right = pathlamp_draw::formula_svg(&tex, true).unwrap();
        assert_eq!(result["svg"], right.svg, "{tex}");
        for (name, right) in [
            ("width", right.width),
            ("height", right.height),
            ("depth", right.depth),
        ] {
            let found = result[name].as_f64().unwrap();
            assert!((found - right).abs() < 1e-6, "{name} {found}: {tex}");
        }
    }
}

/// The TeX, without the marks and what the containers put before its lines.
#[cfg(feature = "pictures")]
#[test]
fn a_formula_is_drawn_wherever_its_block_is() {
    let plain = "$$\na +\nb + c\n$$\n";
    let elsewhere = "$$a + b + c$$\n\n```math\na +\nb + c\n```\n\n> $$\n> a +\n> b + c\n> $$\n\n\
                     - > ~~~math\n  > a +\n  > b + c\n  > ~~~\n";
    let (mut session, _dir) = opened(plain);
    let right = draw(&mut session, json!({"block": "b1"}));
    let (_other, path) = doc_draw_common::file(elsewhere);
    let given = session.dispatch("doc.blocks", json!({"path": path}));
    let mut found = Vec::new();
    formulas(&given.unwrap()["blocks"], &mut found);
    assert_eq!(found.len(), 4, "{found:?}");
    for (block, _) in found {
        let result = draw(&mut session, json!({"path": path, "block": block}));
        let (one, other) = (drawn(&result, &block), drawn(&right, "b1"));
        assert_eq!(one.shapes, other.shapes, "{block}");
    }
}

#[cfg(feature = "pictures")]
#[test]
fn the_width_and_the_glyphs_do_nothing_to_an_svg() {
    let (mut session, _dir) = opened("$$\n\\frac{a+b}{c}\n$$\n");
    let right = draw(&mut session, json!({"block": "b1"}));
    drawn(&right, "b1");
    for more in [
        json!({"as": "svg"}),
        json!({"width": 0}),
        json!({"width": 1, "glyphs": "ascii"}),
        json!({"as": "svg", "width": 1_000, "glyphs": "unicode"}),
    ] {
        let mut params = json!({"block": "b1"});
        let more = more.as_object().unwrap().clone();
        params.as_object_mut().unwrap().extend(more);
        assert_eq!(draw(&mut session, params.clone()), right, "{params}");
    }
}

#[cfg(feature = "pictures")]
#[test]
fn a_formula_that_is_not_drawn_has_its_reason_and_nothing_else() {
    let levels = format!("{}x{}", "{".repeat(65), "}".repeat(65));
    for (tex, reason) in [
        (r"\nosuchcommand", "invalid"),
        ("{x", "invalid"),
        (r"\text{日本}", "invalid"),
        (r"\def\a{\a\a}\a", "invalid"),
        (&levels, "invalid"),
        (r"\phantom{x}", "invalid"),
        ("", "invalid"),
        (r"x\hspace{-5em}", "invalid"),
        ("<math><mi>x</mi></math>", "invalid"),
        // The library panics on it: a reason, and no error of the job.
        (r"\text{\hphantom\textcolor{blue}{x}}", "invalid"),
        (&"x".repeat(5_000), "too_large"),
        (&r"\left(\rule{1em}{500em}\right.".repeat(100), "too_large"),
        (r"\rule{1010em}{1em}", "too_large"),
        (r"\rule{1em}{1010em}", "too_large"),
    ] {
        let (mut session, _dir) = opened(&format!("```math\n{tex}\n```\n"));
        let result = draw(&mut session, json!({"block": "b1"}));
        assert_eq!(result, json!({"block": "b1", "reason": reason}), "{tex}");
        let jobs = session.dispatch("job.list", json!({})).unwrap();
        assert_eq!(jobs["jobs"][0]["state"], "done", "{tex}: {jobs}");
    }
}

/// A diagram and a formula with the same source, and two formulas with the
/// same TeX, each have their own answer.
#[cfg(feature = "pictures")]
#[test]
fn an_answer_is_of_its_block_and_not_of_its_text() {
    let source = "flowchart TD\n    a\n";
    let text = format!(
        "```mermaid\n{source}```\n\n```math\n{source}```\n\n$$\n{source}$$\n\n$$\nx\n$$\n\n$$\nx\n$$\n"
    );
    for order in [["b1", "b2", "b3"], ["b3", "b2", "b1"]] {
        let (mut session, _dir) = opened(&text);
        for _ in 0..2 {
            for block in order {
                let result = draw(&mut session, json!({"block": block}));
                if block == "b1" {
                    assert!(result.get("rows").is_some(), "{result}");
                } else {
                    drawn(&result, block);
                }
            }
        }
        let [one, two] = ["b4", "b5"].map(|block| draw(&mut session, json!({"block": block})));
        assert_eq!(drawn(&one, "b4"), drawn(&two, "b5"));
    }
}

/// What one formula defines the next does not know.
#[cfg(feature = "pictures")]
#[test]
fn a_macro_is_not_carried_to_the_next_formula() {
    let text = "$$\n\\newcommand{\\half}{\\frac{1}{2}} \\half\n$$\n\n$$\n\\half\n$$\n";
    let (mut session, _dir) = opened(text);
    drawn(&draw(&mut session, json!({"block": "b1"})), "b1");
    let result = draw(&mut session, json!({"block": "b2"}));
    assert_eq!(result, json!({"block": "b2", "reason": "invalid"}));
}

/// A job's thread has the stack for it: an overflow would end the program.
#[cfg(feature = "pictures")]
#[test]
fn deep_matrices_are_drawn_by_a_job() {
    let (open, close) = (r"\begin{pmatrix}", r"\end{pmatrix}");
    let deep = format!("{}x{}", open.repeat(30), close.repeat(30));
    let (mut session, _dir) = opened(&format!("$$\n{deep}\n$$\n"));
    let result = draw(&mut session, json!({"block": "b1"}));
    assert!(drawn(&result, "b1").shapes.len() >= 61);
}

/// The answer is of the text there is now.
#[cfg(feature = "pictures")]
#[test]
fn a_formula_that_was_edited_is_drawn_anew() {
    let (mut session, dir) = opened("$$\nx\n$$\n");
    let before = draw(&mut session, json!({"block": "b1"}));
    assert_eq!(drawn(&before, "b1").shapes.len(), 1);
    std::fs::write(dir.path().join("notes.md"), "$$\nx + y\n$$\n").unwrap();
    session.dispatch("doc.reload", json!({})).unwrap();
    let after = draw(&mut session, json!({"block": "b1"}));
    assert_eq!(drawn(&after, "b1").shapes.len(), 3);
}
