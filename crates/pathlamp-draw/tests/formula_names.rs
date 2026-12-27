//! What the author of a formula names is not in its SVG (markdown 6,
//! formula-svg): no address, class, id or style, and of a colour only a name
//! or a number.

#![cfg(feature = "pictures")]

mod formula_common;

use formula_common::{draw, painted, same};
use pathlamp_draw::{NotDrawn, formula_svg};

/// The paints of `tex`, in the order they are used.
fn paints(tex: &str) -> Vec<String> {
    let shapes = draw(tex).shapes;
    shapes.into_iter().map(|s| s.paint).collect()
}

#[test]
fn an_address_a_class_an_id_and_a_style_leave_nothing() {
    let plain = draw("x");
    for tex in [
        r"\href{https://example.org/secret}{x}",
        r"\href{javascript:secret()}{x}",
        r"\class{secret}{x}",
        r"\htmlClass{secret}{x}",
        r"\htmlId{secret}{x}",
        r"\cssId{secret}{x}",
        r"\htmlData{secret=example}{x}",
        r"\htmlStyle{opacity:0.123}{x}",
        r"\htmlStyle{background:#5ec4e7}{x}",
        r"\style{background-color:secret}{x}",
        r"\class{secret}{\htmlId{example}{\htmlStyle{opacity:0.123}{x}}}",
    ] {
        let set = formula_svg(tex, true).unwrap_or_else(|why| panic!("{why:?}: {tex}"));
        let drawn = painted(&set).unwrap_or_else(|wrong| panic!("{wrong}: {tex}"));
        assert!(same(&drawn, &plain), "{tex}: {}", set.svg);
        for named in ["secret", "example", "0.123", "5ec4e7"] {
            assert!(!set.svg.contains(named), "{tex}: {}", set.svg);
        }
        assert_eq!(drawn.shapes[0].paint, "currentColor", "{tex}");
    }
    // An address that is shown is outlines like all else.
    let set = formula_svg(r"\url{https://example.org/secret}", true).unwrap();
    assert!(painted(&set).unwrap().shapes.len() >= 26);
    assert!(!set.svg.contains("example") && !set.svg.contains("secret"));
}

#[test]
fn a_colour_that_is_a_name_or_a_number_is_kept() {
    for (tex, right) in [
        (r"\color{red}x", vec!["red"]),
        (r"\textcolor{RoyalBlue}{x}", vec!["RoyalBlue"]),
        (
            r"\textcolor{red}{x}+y",
            vec!["red", "currentColor", "currentColor"],
        ),
        (r"\color{#12ab34}x", vec!["#12ab34"]),
        (r"\color[HTML]{12AB34}x", vec!["#12AB34"]),
        (r"\color[rgb]{1,0,0}x", vec!["#ff0000"]),
        (
            r"\definecolor{own}{HTML}{ABCDEF}\color{own}x",
            vec!["#ABCDEF"],
        ),
        (r"\color{red}\rule{1em}{1em}", vec!["red"]),
        (r"\textcolor{blue}{\cancel{x}}", vec!["blue", "blue"]),
        (r"\textcolor{blue}{\textcircled{a}}", vec!["blue", "blue"]),
    ] {
        let found = paints(tex);
        let lower = |s: &str| s.to_lowercase();
        let found: Vec<_> = found.iter().map(|s| lower(s)).collect();
        let right: Vec<_> = right.into_iter().map(lower).collect();
        assert_eq!(found, right, "{tex}");
    }
}

/// The library lets some of these through, and refuses others.
#[test]
fn a_colour_that_is_neither_leaves_nothing() {
    for colour in [
        "url(#a)",
        "rgb(1,2,3)",
        "example.org",
        "1 2",
        "#1.2",
        "(",
        "a,b",
        "#",
        "a#b",
        "##123456",
    ] {
        for what in ["x", r"\rule{1em}{1em}", r"\cancel{x}", r"\textcircled{a}"] {
            let tex = format!(r"\textcolor{{{colour}}}{{{what}}}");
            let found = paints(&tex);
            assert!(
                found.iter().all(|p| p == "currentColor"),
                "{tex}: {found:?}"
            );
        }
    }
    for colour in [
        "red;stroke:blue",
        "red\" onload=\"secret()",
        "var(--secret)",
        "url(https://example.org/a.svg#b)",
        "<script>",
        "&quot;",
        "å",
    ] {
        let tex = format!(r"\color{{{colour}}}x");
        match formula_svg(&tex, true) {
            Ok(set) => {
                let drawn = painted(&set).unwrap_or_else(|wrong| panic!("{wrong}: {tex}"));
                assert_eq!(drawn.shapes[0].paint, "currentColor", "{tex}");
            }
            Err(why) => assert_eq!(why, NotDrawn::Invalid, "{tex}"),
        }
    }
}
