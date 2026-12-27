//! The reader and the measure that the tests of formulas trust
//! (`test-support/svg.rs`): what it refuses, and shapes of a known size.

#[path = "../../../test-support/svg.rs"]
mod svg;

use svg::{Bounds, checked, drawn, formula, read};

fn within(inner: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">{inner}</svg>"#)
}

#[test]
fn what_is_not_an_svg_of_ours_is_refused() {
    let id = r#"<defs><path id="a" d="M0 0L1 1"/></defs>"#;
    let good = within(&format!(
        r##"{id}<g fill="currentColor"><use href="#a" transform="scale(1,-1)"/></g>"##
    ));
    checked(&good).unwrap();
    for bad in [
        "",
        "text",
        "<svg/>",
        "<svg></g>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/><svg/>",
        "<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    ] {
        assert!(checked(bad).is_err(), "{bad}");
    }
    for bad in [
        "word",
        "&amp;",
        "<!-- c -->",
        "<![CDATA[x]]>",
        "<text/>",
        "<title/>",
        "<style/>",
        "<script/>",
        "<svg/>",
        "<g>",
        "<g/ >",
        "<g id=\"a\"id2=\"b\"/>",
        "<g id=a/>",
        "<g id=\"a\" id=\"b\"/>",
        "<g id=\"a\"/><g id=\"a\"/>",
        "<g id=\"&nbsp;\"/>",
        "<g id=\"<\"/>",
        "<g class=\"a\"/>",
        "<g style=\"color:red\"/>",
        "<g onload=\"x\"/>",
        "<g xlink:href=\"#a\"/>",
        "<g data-a=\"b\"/>",
        "<g fill=\"url(#a)\"/>",
        "<g fill=\"rgb(1,2,3)\"/>",
        "<g fill=\"\"/>",
        "<g id=\"http://a.b\"/>",
        "<use href=\"#none\"/>",
        "<use href=\"a.svg#a\"/>",
        "<use href=\"https://a.b/c\"/>",
    ] {
        let bad = within(bad);
        assert!(checked(&bad).is_err(), "{bad}");
    }
    assert!(read(&within("\u{1}")).is_err());
}

fn ink(inner: &str) -> Bounds {
    let drawn = drawn(&checked(&within(inner)).unwrap()).unwrap();
    drawn.ink().unwrap()
}

fn close(a: Bounds, b: [f64; 4]) {
    let all = [a.left - b[0], a.top - b[1], a.right - b[2], a.bottom - b[3]];
    assert!(all.iter().all(|d| d.abs() < 0.01), "{a:?} is not {b:?}");
}

#[test]
fn shapes_have_the_bounds_they_have_in_a_browser() {
    let rect = r#"<rect x="1" y="2" width="3" height="4"/>"#;
    close(ink(rect), [1.0, 2.0, 4.0, 6.0]);
    let turned = format!(r#"<g transform="translate(1 0) scale(2,-1)">{rect}</g>"#);
    close(ink(&turned), [3.0, -6.0, 9.0, -2.0]);
    let turned = format!(r#"<g transform="matrix(0 1 -1 0 0 0)">{rect}</g>"#);
    close(ink(&turned), [-6.0, 1.0, -2.0, 4.0]);

    let line = r#"<line x1="0" y1="0" x2="4" y2="0" stroke="red" stroke-width="2""#;
    close(ink(&format!("{line}/>")), [0.0, -1.0, 4.0, 1.0]);
    let round = format!(r#"{line} stroke-linecap="round"/>"#);
    close(ink(&round), [-1.0, -1.0, 5.0, 1.0]);
    let ring =
        r#"<ellipse cx="0" cy="0" rx="3" ry="2" fill="none" stroke="red" stroke-width="2"/>"#;
    close(ink(ring), [-4.0, -3.0, 4.0, 3.0]);

    // Twice as far as its curve goes, the control point is no ink.
    let curve = r#"<path d="M0 0Q2 4 4 0Z"/>"#;
    close(ink(curve), [0.0, 0.0, 4.0, 2.0]);
    let relative = r#"<path d="m1,1h2v2l-2-1zm5 5c0 2 2 2 2 0s2-2 2 0"/>"#;
    close(ink(relative), [1.0, 1.0, 10.0, 7.5]);
    let used = r##"<defs><path id="a" d="M0 0H1V1Z"/></defs><use href="#a" x="3" y="4"/>"##;
    close(ink(used), [3.0, 4.0, 4.0, 5.0]);
}

/// A view of 10 by 10 units that is 5 em wide: its baseline is 2 units up when
/// 1 em is below it.
#[test]
fn a_formula_is_measured_from_its_baseline() {
    let text = within(r#"<rect x="2" y="6" width="4" height="3"/>"#);
    let found = formula(&text, 5.0, 5.0, 1.0).unwrap();
    close(found.shapes[0].bounds(), [1.0, -1.0, 3.0, 0.5]);
    assert_eq!(found.outside(), 0.0);
    for (width, height, depth) in [
        (5.0, 6.0, 1.0),
        (0.0, 0.0, 0.0),
        (5.0, 5.0, -1.0),
        (5.0, 5.0, 6.0),
        (f64::NAN, 5.0, 1.0),
    ] {
        assert!(formula(&text, width, height, depth).is_err());
    }
    assert!(formula(&within(""), 5.0, 5.0, 1.0).is_err());
    let past = within(r#"<rect x="-2" y="6" width="4" height="3"/>"#);
    assert_eq!(formula(&past, 5.0, 5.0, 1.0).unwrap().outside(), 1.0);
}
