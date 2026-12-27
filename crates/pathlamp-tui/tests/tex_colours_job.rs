//! The colours of TeX come from the one job a document has for its colours
//! (markdown 6, tex-colours): none before it, both views of it after,
//! whatever is switched while it runs; and a new text has them from its own.

mod source_colours_common;
mod tex_colours_common;

use pathlamp_term::ColorDepth;
use serde_json::json;
use source_colours_common::gate::Gate;
use source_colours_common::*;
use tex_colours_common::*;

const TEXT: &str = "\
# Head $E_0$

so $x_1 + \\alpha$ is

> $$
> \\frac{a}{b} = 2
> $$

```math
y^3
```

end
";

fn formulas() -> [Formula<'static>; 4] {
    let heading = Formula {
        written: "$E_0$",
        tex: "E_0",
        class: "heading.1.math.inline",
    };
    [
        heading,
        inline("$x_1 + \\alpha$", "x_1 + \\alpha"),
        block("$$\n> \\frac{a}{b} = 2\n> $$", "\\frac{a}{b} = 2"),
        block("```math\ny^3\n```", "y^3"),
    ]
}

/// The formulas without the colours of their TeX.
fn uncoloured(text: &str, formulas: &[Formula<'_>]) -> Vec<Place> {
    let coloured = places_of_formulas(text, formulas);
    let base = |at: usize| {
        let formula = formulas
            .iter()
            .find(|of| place_of(text, of.written).contains(&at));
        formula.unwrap().class.to_owned()
    };
    let places = coloured.into_iter();
    places.map(|(at, _)| (at.clone(), base(at.start))).collect()
}

/// A viewer on `text` whose colouring jobs wait at the gate, which is closed,
/// and the first of them is there.
fn held(text: &str) -> (Viewer, Gate) {
    let gate = Gate::default();
    gate.close();
    let hook = gate.hook();
    let colours = caps(ColorDepth::Rgb);
    let v = viewer_prepared(&[("doc.md", text)], colours, TALL, |session| {
        session.hold_highlighting(hook);
    });
    gate.wait_arrived(1);
    (v, gate)
}

#[track_caller]
fn assert_in(v: &mut Viewer, text: &str, places: &[Place]) {
    v.ok("view.goto", json!({"target": "bottom"}));
    assert_formulas_painted(v, "dark", text, places);
}

#[test]
fn switches_while_the_job_runs_lose_no_colour_and_start_no_other() {
    let (before, after) = (
        uncoloured(TEXT, &formulas()),
        places_of_formulas(TEXT, &formulas()),
    );
    for ends_written in [true, false] {
        let (mut v, gate) = held(TEXT);
        for _ in 0..2 {
            v.write_out();
            assert_in(&mut v, TEXT, &before);
            v.render();
            assert_in(&mut v, TEXT, &before);
        }
        if ends_written {
            v.write_out();
        }
        gate.open();
        v.settle();
        for _ in 0..3 {
            assert_in(&mut v, TEXT, &after);
            v.ok("view.format", json!({}));
        }
        v.settle();
        assert_eq!((v.colourings(), gate.arrived()), (1, 1));
    }
}

/// The text of a reload: the formulas are elsewhere, and others.
const AFTER: &str = "\
# A longer head

Now $x_1 + \\alpha$ and $z^5$.

$$
2 = b_7
$$

end
";

fn formulas_after() -> [Formula<'static>; 3] {
    [
        inline("$x_1 + \\alpha$", "x_1 + \\alpha"),
        inline("$z^5$", "z^5"),
        block("$$\n2 = b_7\n$$", "2 = b_7"),
    ]
}

#[test]
fn a_reload_colours_the_tex_of_the_new_text() {
    let after = places_of_formulas(AFTER, &formulas_after());
    for written in [true, false] {
        let mut v = viewer(TEXT, TALL);
        if written {
            v.write_out();
        }
        v.settle();
        v.save(AFTER);
        v.ok("doc.reload", json!({}));
        v.settle();
        assert_in(&mut v, AFTER, &after);
        v.ok("view.format", json!({}));
        assert_in(&mut v, AFTER, &after);
        v.settle();
        assert_eq!(v.colourings(), 2, "one for each text");
    }
}

/// The job of the text before the reload brings nothing to the one after.
#[test]
fn a_reload_while_the_job_runs_colours_the_new_text_only() {
    let formulas = formulas_after();
    for written in [true, false] {
        let (mut v, gate) = held(TEXT);
        if written {
            v.write_out();
        }
        v.save(AFTER);
        v.ok("doc.reload", json!({}));
        gate.wait_arrived(2);
        assert_in(&mut v, AFTER, &uncoloured(AFTER, &formulas));
        gate.open();
        v.settle();
        assert_eq!((v.colourings(), gate.arrived()), (2, 2));
        assert_in(&mut v, AFTER, &places_of_formulas(AFTER, &formulas));
    }
}

/// One job, wherever in the document the reader goes when it is done.
#[test]
fn a_document_of_2000_formulas_has_one_job() {
    let forms = |n: usize| match n % 4 {
        0 => format!("so $x_{n} + 1$ is\n\n"),
        1 => format!("$$\ny_{n} = 2\n$$\n\n"),
        2 => format!("```math\nz_{n}\n```\n\n"),
        _ => format!("- $a_{n}$ and $b^{n}$\n\n"),
    };
    let text: String = (0..1_600).map(forms).collect::<String>() + "end\n";
    let mut v = viewer(&text, TALL);
    v.settle();
    assert_eq!(v.colourings(), 1);
    for n in [0, 800, 1_200, 1_500] {
        let written = [
            format!("$x_{n} + 1$"),
            format!("$$\ny_{} = 2\n$$", n + 1),
            format!("```math\nz_{}\n```", n + 2),
            format!("$a_{}$", n + 3),
        ];
        let tex = [
            format!("x_{n} + 1"),
            format!("y_{} = 2", n + 1),
            format!("z_{}", n + 2),
            format!("a_{}", n + 3),
        ];
        let places = places_of_formulas(
            &text,
            &[
                inline(&written[0], &tex[0]),
                block(&written[1], &tex[1]),
                block(&written[2], &tex[2]),
                inline(&written[3], &tex[3]),
            ],
        );
        // The line comes to the top, and the others are under it.
        let line = text[..places[0].0.start].matches('\n').count() + 1;
        v.ok("view.goto", json!({"target": "line", "value": line}));
        for _ in 0..2 {
            assert_formulas_painted(&mut v, "dark", &text, &places);
            v.ok("view.format", json!({}));
        }
    }
    v.settle();
    assert_eq!(v.colourings(), 1);
}
