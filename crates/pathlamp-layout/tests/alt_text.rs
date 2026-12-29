//! What an image shows of its alt text, and the source of each character:
//! the markup in it renders nothing, and what follows it is not lost. The
//! `[image: ` and `]` round it have no source.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout};

fn lay(md: &str, join_lines: bool) -> Layout {
    let options = LayoutOptions {
        join_lines,
        ..LayoutOptions::default()
    };
    layout(&doc(md), 80, &options, Glyphs::Unicode)
}

/// Checks that `md` is shown as `shown`, a line for each of it, and where
/// the characters start in the first of its bytes: under the marks of
/// `starts`. Link definitions can follow the image in `md`.
fn alt_starts(md: &str, shown: &[&str], starts: &str) {
    let l = lay(md, true);
    assert_eq!(texts(&l), shown, "{md:?}");
    let mut marked = vec![b' '; md.len()];
    let mut units = 0;
    for unit in (0..l.lines.len()).flat_map(|line| l.map.units(line)) {
        marked[unit.offset] = b'^';
        units += 1;
    }
    let marked = String::from_utf8(marked).unwrap();
    assert_eq!(marked.trim_end(), starts, "{md:?}");
    assert_eq!(
        units,
        starts.matches('^').count(),
        "{md:?}: every character has a source of its own"
    );
}

#[test]
fn a_code_span() {
    alt_starts(
        "![a `b\nc` d``](y)``e](y)",
        &["[image: a b c d](y)e]"],
        "  ^^ ^^^ ^^  ^^^^  ^",
    );
    alt_starts("![x`  a ` b](y)", &["[image: x a b]"], "  ^  ^^  ^^");
}

#[test]
fn an_image() {
    alt_starts("![![x](x)x](y)", &["[image: xx]"], "    ^    ^");
    alt_starts("![[a![b](c) c](u)](y)", &["[image: ab c]"], "   ^  ^    ^^");
    alt_starts("![[a![](b)](u)b](y)", &["[image: ab]"], "   ^          ^");
}

#[test]
fn a_reference() {
    alt_starts(
        "![r[r][r] r](y)\n\n[r]: u",
        &["[image: rr r]"],
        "  ^ ^    ^^",
    );
    alt_starts(
        "![r[r][] r![r][r]r[r]&lt;](y)\n\n[r]: u",
        &["[image: rr rrrr<]"],
        "  ^ ^   ^^  ^    ^ ^ ^",
    );
    // Not defined, so text.
    alt_starts("![[a][r]&lt;](y)", &["[image: [a][r]<]"], "  ^^^^^^^");
    alt_starts(
        "![[[a] b](u)&lt;](y)",
        &["[image: [a] b<]"],
        "   ^^^^^    ^",
    );
}

#[test]
fn a_reference_to_a_footnote_shows_nothing() {
    let l = lay("![a[^r]r](y)\n\n[^r]: b", true);
    assert_eq!(texts(&l)[0], "[image: ar]");
    let starts: Vec<usize> = l.map.units(0).map(|u| u.offset).collect();
    assert_eq!(starts, [2, 7]);
}

#[test]
fn an_autolink() {
    alt_starts("![<xy:b>>](y)", &["[image: xy:b>]"], "   ^^^^ ^");
    alt_starts(
        "![<x-y://[a](b)`_&amp;[c`>>](y)",
        &["[image: x-y://[a](b)`_&[c`>]"],
        "   ^^^^^^^^^^^^^^^    ^^^ ^",
    );
    alt_starts("![<a.b@c.d>>](y)", &["[image: a.b@c.d>]"], "   ^^^^^^^ ^");
    alt_starts(
        "![<a: [b](u)>&copy;](y)",
        &["[image: <a: b>©]"],
        "  ^^^^ ^    ^^",
    );
}

#[test]
fn emphasis() {
    alt_starts(
        "![*a* _b_ ~~c~~ **d*e](y)",
        &["[image: a b c **d*e]"],
        "   ^ ^ ^ ^  ^  ^^^^^^",
    );
    alt_starts(
        "![**\\*&copy;b** c](y)",
        &["[image: *©b c]"],
        "     ^^     ^  ^^",
    );
    alt_starts("![***\\*a**](y)", &["[image: **a]"], "  ^   ^^");
}

#[test]
fn markup_in_a_tag_is_text() {
    alt_starts(
        "![&copy;<a b=\"[x](y)\">c](z)",
        &["[image: ©<a b=\"[x](y)\">c]"],
        "  ^     ^^^^^^^^^^^^^^^",
    );
}

#[test]
fn a_line_ending_ends_the_line_also_where_lines_are_joined() {
    let md = "x ![a \r\n\\>&copy;\\\n[b](u)*  \n\t*c*](y)";
    for join in [true, false] {
        let l = lay(md, join);
        assert_eq!(texts(&l), ["x [image: a", ">©", "b*", "c]"], "join {join}");
        let starts: Vec<usize> = (0..4)
            .flat_map(|line| l.map.units(line).map(|u| u.offset).collect::<Vec<_>>())
            .collect();
        let at = |s: &str| md.find(s).unwrap();
        let want = [0, 1, 4, at(">"), at("&"), at("b]"), at("*  "), at("c*]")];
        assert_eq!(starts, want, "join {join}");
    }
}

#[test]
fn all_of_an_image_has_its_class_and_link() {
    let md = "**x ![a *b* `c` <i> [d](u)\n~~e~~](y)**";
    let l = lay(md, true);
    let runs: Vec<(&str, &str, bool)> = l
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .map(|r| (r.text.as_str(), r.class.as_str(), r.link.is_some()))
        .collect();
    assert_eq!(
        runs,
        [
            ("x ", "strong", false),
            ("[image: a b c <i> d", "image", true),
            ("e]", "image", true)
        ]
    );
}

#[test]
fn an_escaped_pipe_in_a_table_cell() {
    let md = "| h |\n|---|\n| ![a\\|`b\\|c`*d*](y) e |\n";
    let l = lay(md, true);
    let line = texts(&l)
        .iter()
        .position(|t| t.contains("[image: a|b|cd] e"))
        .unwrap();
    let cells: Vec<&str> = l
        .map
        .units(line)
        .map(|u| &md[u.offset..=u.offset])
        .collect();
    assert_eq!(cells.concat(), "a|b|cd e", "{:?}", texts(&l));
}
