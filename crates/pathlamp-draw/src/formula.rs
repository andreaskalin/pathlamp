//! The TeX of a formula as an SVG of outlines.
//!
//! The only module that names `mathra`, which reads the TeX and sets it in
//! boxes. The SVG is written here: the library's own has the author's text,
//! classes and styles in it.
//!
//! **What a formula may cost.** The library has no limits, cannot be stopped,
//! and ends the program when it asks for more memory than there is. So the
//! formula is weighed before each of its two halves: what the macros make of
//! the TeX ([`growth`]) before that is read into a tree, and the tree
//! ([`load`]) before it is laid out.

mod growth;
mod load;

use std::collections::BTreeSet;
use std::fmt::Write;
use std::panic::catch_unwind;

use mathra::Locale;
use mathra::font::{Font, MathFont};
use mathra::input::latex;
use mathra::layout::{self, Item, MathBox};
use mathra::rules::Registry;

use crate::{FormulaSvg, MAX_TEX, NotDrawn};

/// The most parts (letters, lines, pieces of a bracket) of a formula.
const MAX_PARTS: usize = 10_000;

/// The longest side of a formula, in em.
const MAX_SIDE: f32 = 1000.0;

/// The font within the library. No other is loaded, so every glyph is its.
const FONT: MathFont = MathFont::StixTwo;

/// See [`formula_svg`](crate::formula_svg).
pub(crate) fn svg(tex: &str, block: bool) -> Result<FormulaSvg, NotDrawn> {
    if tex.len() > MAX_TEX {
        return Err(NotDrawn::TooLarge);
    }
    // MathML: as TeX it would be its tags, letter by letter.
    if tex.trim_start().starts_with("<math") {
        return Err(NotDrawn::Invalid);
    }
    growth::allowed(tex)?;
    // The library panics on some wrong TeX.
    catch_unwind(|| set(tex, block)).unwrap_or(Err(NotDrawn::Invalid))
}

fn set(tex: &str, block: bool) -> Result<FormulaSvg, NotDrawn> {
    let mut registry = Registry::default();
    let boxes = boxes(tex, block, &mut registry)?;
    let parts = parts(&boxes.items).ok_or(NotDrawn::Invalid)?;
    if parts > MAX_PARTS {
        return Err(NotDrawn::TooLarge);
    }
    let size = Size::of(&boxes)?;
    let svg = written(&boxes, &size).ok_or(NotDrawn::Invalid)?;
    Ok(FormulaSvg {
        svg,
        width: size.em(size.right - size.left),
        height: size.em(size.top + size.bottom),
        depth: size.em(size.bottom),
    })
}

/// The boxes of `tex`: read, weighed and laid out.
fn boxes(tex: &str, block: bool, registry: &mut Registry) -> Result<MathBox, NotDrawn> {
    let locale = Locale::default();
    let tree = latex::read_with(tex, locale, registry, true).map_err(|_| NotDrawn::Invalid)?;
    load::allowed(&tree.to_json())?;
    let style = if block {
        layout::Style::display()
    } else {
        layout::Style::text()
    };
    let mut context = layout::Context {
        locale,
        registry,
        strict: true,
        kerning: Default::default(),
        fallbacks: &[],
    };
    layout::compose_list(&tree, style.in_font(FONT), &mut context).map_err(|_| NotDrawn::Invalid)
}

/// How many parts `items` have, those that hold others included. None when a
/// place or a size is no number.
fn parts(items: &[Item]) -> Option<usize> {
    let mut count = items.len();
    for item in items {
        let finite = match item {
            Item::Glyph { x, y, scale, .. } => [x, y, scale].iter().all(|n| n.is_finite()),
            Item::Rule {
                x,
                y,
                width,
                height,
                ..
            } => [x, y, width, height].iter().all(|n| n.is_finite()),
            Item::Line {
                x1,
                y1,
                x2,
                y2,
                thickness,
                ..
            } => [x1, y1, x2, y2, thickness].iter().all(|n| n.is_finite()),
            Item::Ellipse {
                cx,
                cy,
                rx,
                ry,
                thickness,
                ..
            } => [cx, cy, rx, ry, thickness].iter().all(|n| n.is_finite()),
            Item::Transformed { matrix, items } => {
                count += parts(items)?;
                matrix.iter().all(|n| n.is_finite())
            }
            Item::Group { items, .. } => {
                count += parts(items)?;
                true
            }
        };
        if !finite {
            return None;
        }
    }
    Some(count)
}

/// How far a formula reaches from the left end of its baseline, in the units
/// of the font: `left` is at most 0, the others at least 0.
struct Size {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    unit: f32,
}

impl Size {
    /// The size that holds the box and all its ink, which may pass the box.
    fn of(boxes: &MathBox) -> Result<Size, NotDrawn> {
        let font = FONT.get();
        let (left, low, right, high) = boxes.ink(font).ok_or(NotDrawn::Invalid)?;
        let size = Size {
            left: left.min(0.0),
            right: right.max(boxes.width),
            top: high.max(boxes.height).max(0.0),
            bottom: (-low).max(boxes.depth).max(0.0),
            unit: font.units_per_em(),
        };
        let sides = [size.right - size.left, size.top + size.bottom];
        // Not `<=`: a side that is no number is wrong too.
        let right_way = boxes.width >= 0.0 && sides.iter().all(|side| *side > 0.0);
        if !right_way {
            return Err(NotDrawn::Invalid);
        }
        if sides.iter().any(|side| *side > MAX_SIDE * size.unit) {
            return Err(NotDrawn::TooLarge);
        }
        Ok(size)
    }

    fn em(&self, length: f32) -> f64 {
        f64::from(length) / f64::from(self.unit)
    }
}

/// The SVG of `boxes`, `size` large. None when they paint nothing.
fn written(boxes: &MathBox, size: &Size) -> Option<String> {
    let mut writer = Writer {
        font: FONT.get(),
        glyphs: BTreeSet::new(),
        outlines: String::new(),
        body: String::new(),
    };
    writer.items(&boxes.items);
    if !writer.painted() {
        return None;
    }
    // `y` points up in the boxes.
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\">\
         <defs>{}</defs><g fill=\"currentColor\" transform=\"scale(1 -1)\">{}</g></svg>",
        size.left,
        -size.top,
        size.right - size.left,
        size.top + size.bottom,
        writer.outlines,
        writer.body,
    ))
}

/// Writes boxes as elements. Each glyph's outline is written once and used
/// wherever the glyph is.
struct Writer {
    font: &'static Font,
    /// The numbers of the glyphs in `outlines`.
    glyphs: BTreeSet<u16>,
    outlines: String,
    body: String,
}

impl Writer {
    /// Whether anything is painted: groups alone are not.
    fn painted(&self) -> bool {
        ["<use", "<rect", "<line", "<ellipse"]
            .iter()
            .any(|element| self.body.contains(element))
    }

    fn write(&mut self, element: std::fmt::Arguments) {
        self.body
            .write_fmt(element)
            .expect("a string takes all that is written");
    }

    fn items(&mut self, items: &[Item]) {
        for item in items {
            self.item(item);
        }
    }

    fn item(&mut self, item: &Item) {
        match item {
            Item::Glyph {
                id,
                x,
                y,
                scale,
                color,
                flip,
                font: _,
            } => {
                let outline = self.font.outline(*id);
                if outline.is_empty() {
                    return;
                }
                let id = id.0;
                if self.glyphs.insert(id) {
                    let path = format!("<path id=\"g{id}\" d=\"{outline}\"/>");
                    self.outlines.push_str(&path);
                }
                let across = if *flip { -scale } else { *scale };
                let fill = fill(color);
                self.write(format_args!(
                    "<use href=\"#g{id}\" transform=\"matrix({across} 0 0 {scale} {x} {y})\"{fill}/>"
                ));
            }
            // TeX moves back by a rule with a side below zero, and paints nothing.
            Item::Rule {
                x,
                y,
                width,
                height,
                color,
            } if *width > 0.0 && *height > 0.0 => {
                let fill = fill(color);
                self.write(format_args!(
                    "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\"{fill}/>"
                ));
            }
            Item::Rule { .. } => {}
            Item::Line {
                x1,
                y1,
                x2,
                y2,
                thickness,
                color,
            } => {
                let stroke = paint(color);
                self.write(format_args!(
                    "<line x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" stroke=\"{stroke}\" \
                     stroke-width=\"{thickness}\" stroke-linecap=\"round\"/>"
                ));
            }
            Item::Ellipse {
                cx,
                cy,
                rx,
                ry,
                thickness,
                color,
            } => {
                let stroke = paint(color);
                self.write(format_args!(
                    "<ellipse cx=\"{cx}\" cy=\"{cy}\" rx=\"{rx}\" ry=\"{ry}\" fill=\"none\" \
                     stroke=\"{stroke}\" stroke-width=\"{thickness}\"/>"
                ));
            }
            Item::Transformed { matrix, items } => {
                let [a, b, c, d, e, f] = matrix;
                self.write(format_args!(
                    "<g transform=\"matrix({a} {b} {c} {d} {e} {f})\">"
                ));
                self.items(items);
                self.body.push_str("</g>");
            }
            // Its attributes are the author's text.
            Item::Group { items, .. } => self.items(items),
        }
    }
}

/// The attribute for an inside of the author's `color`; nothing for the
/// colour all has.
fn fill(color: &Option<String>) -> String {
    match named(color) {
        Some(color) => format!(" fill=\"{color}\""),
        None => String::new(),
    }
}

/// The paint of a line of the author's `color`.
fn paint(color: &Option<String>) -> &str {
    named(color).unwrap_or("currentColor")
}

/// The author's `color`, when it is a name, or a number after a `#`.
fn named(color: &Option<String>) -> Option<&str> {
    let color = color.as_deref()?;
    let name = color.strip_prefix('#').unwrap_or(color);
    let plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric());
    plain.then_some(color)
}

/// What a formula would cost, by its tree alone: none of these is laid out.
/// Each was seen to take seconds, gigabytes or the whole program.
#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the layout of `tex`, which is right, may begin.
    fn weighed(tex: &str) -> Result<(), NotDrawn> {
        let tree = latex::read_with(tex, Locale::default(), &mut Registry::default(), true);
        let tree = tree.unwrap_or_else(|wrong| panic!("{wrong}: {tex}"));
        load::allowed(&tree.to_json())
    }

    #[track_caller]
    fn too_large(tex: &str) {
        let shown: String = tex.chars().take(80).collect();
        assert_eq!(weighed(tex), Err(NotDrawn::TooLarge), "{shown}");
    }

    /// `part` 12 000 times by macros, within `levels` of `open` and
    /// `close`.
    fn grown(part: &str, open: &str, close: &str, levels: usize) -> String {
        format!(
            r"\def\p{{{}}}\def\q{{{}}}{}{}{}",
            part.repeat(20),
            r"\p".repeat(30),
            open.repeat(levels),
            r"\q".repeat(20),
            close.repeat(levels),
        )
    }

    #[test]
    fn a_formula_that_grows_by_macros_is_weighed_by_what_it_became() {
        too_large(&grown("x_1", r"\binom{", "}{x}", 30));
        too_large(&grown(r"\bigcurlyvee", r"\sqrt{", "}", 9));
        // Text is one node, whatever its length.
        let text = format!(
            r"\def\p#1{{#1#1#1#1}}\p{{\p{{\p{{\p{{\text{{{}}}}}}}}}}}",
            "x".repeat(500)
        );
        too_large(&format!(
            "{}{text}{}",
            r"\binom{".repeat(20),
            "}{x}".repeat(20)
        ));
    }

    /// A bracket is as many pieces as its content is high.
    #[test]
    fn high_brackets_weigh_more_than_low_ones() {
        let high = r"\left(\rule{1em}{999em}\right)";
        let some = format!(r"\def\p{{{}}}{}", high.repeat(20), r"\p".repeat(200));
        too_large(&some);
        let low = r"\left(\rule{1em}{1em}\right)".repeat(100);
        assert_eq!(weighed(&low), Ok(()));
    }

    #[test]
    fn a_length_over_the_longest_side_is_too_large() {
        for tex in [
            r"\rule{1em}{1001em}",
            r"\hspace{-10000000em}x",
            r"\raisebox{100000em}{x}",
            r"\genfrac(){2000em}{}{a}{b}",
        ] {
            too_large(tex);
        }
        assert_eq!(weighed(r"\rule{1em}{999em} 123456789"), Ok(()));
    }

    /// One dash for each em or less: the number of them is not in the tree.
    #[test]
    fn dashes_weigh_as_many_as_the_formula_is_long() {
        let high = r"\rule{1em}{999em}";
        for tex in [
            format!(
                r"{}\begin{{array}}{{{}}}{high}\end{{array}}{}",
                r"\binom{".repeat(20),
                ":c".repeat(50),
                "}{x}".repeat(20)
            ),
            format!(
                r"\begin{{array}}{{c}}{}\end{{array}}",
                r"\hdashline\rule{999em}{1em}\\".repeat(40)
            ),
            // Longer than its lengths, by what makes it larger.
            format!(
                r"\begin{{array}}{{c}}\hdashline{}xxxxx{}\end{{array}}",
                r"\scalebox{20}{".repeat(6),
                "}".repeat(6)
            ),
            r"\begin{array}{:c}\resizebox{!}{9em}{$\rule{1em}{0.00001em}$}\end{array}".into(),
            r"\begin{array}{:c}\raisebox{0em}[9\height]{$x$}\end{array}".into(),
        ] {
            too_large(&tex);
        }
        let rows = r"a & b \\ \hdashline ".repeat(20);
        let ordinary = format!(r"\left[\begin{{array}}{{c:c}}{rows}c & d\end{{array}}\right]");
        assert_eq!(weighed(&ordinary), Ok(()));
    }

    /// A line that is broken round a label, or is no straight one, takes time
    /// by the square of its length.
    #[test]
    fn long_arrows_that_are_not_plain_are_too_large() {
        for (line, label) in [("squiggly", ""), ("dotted", ""), ("", " description")] {
            let arrow = format!(r#"a\arrow[r,{line},"\rule{{99em}}{{1em}}"{label}]&"#);
            let long = format!(r"\begin{{tikzcd}}{}b\end{{tikzcd}}", arrow.repeat(20));
            too_large(&long.replace(",,", ","));
        }
        let ordinary = r#"\begin{tikzcd}
            A \arrow[r, "f"] \arrow[d, dashed, "g" description] & B \arrow[d, squiggly, "h"] \\
            C \arrow[r, dotted, "k"'] \arrow[ru, bend left, "l" description] & D
        \end{tikzcd}"#;
        assert_eq!(weighed(ordinary), Ok(()));
    }

    #[test]
    fn a_grid_of_empty_cells_weighs_what_its_cells_do() {
        let (across, down) = ("&".repeat(1500), r"\\".repeat(1200));
        too_large(&format!(r"\begin{{tikzcd}}a{across}{down}b\end{{tikzcd}}"));
    }

    /// Their labels are read in the layout: what they hold is not in the tree.
    #[test]
    fn structures_of_chemistry_are_not_drawn_and_formulas_of_it_are() {
        for tex in [
            r"\chemfig{A-B}",
            r"\schemestart A\arrow{->}B\schemestop",
            r"\frac{1}{\chemfig{A<:[:30,10000000]B}}",
        ] {
            assert_eq!(weighed(tex), Err(NotDrawn::Invalid), "{tex}");
        }
        assert_eq!(weighed(r"\ce{2H2 + O2 ->[\Delta] 2H2O}"), Ok(()));
        assert_eq!(weighed(r"\text{chemistry}"), Ok(()));
    }

    #[track_caller]
    fn all_are(expected: Result<(), NotDrawn>, texts: &[&str]) {
        for tex in texts {
            assert_eq!(growth::allowed(tex), expected, "{tex}");
        }
    }

    #[test]
    fn macros_as_people_write_them_are_drawn() {
        for tex in [
            r"\newcommand{\R}{\mathbb{R}}\text{for $x \in \R$} f\colon \R \to \R",
            r"\newcommand{\norm}[1]{\left\lVert #1 \right\rVert} \norm{\norm{x} + \frac{y}{2}}",
            r"\newcommand*\pair[2][x]{(#1, #2)} \pair{a} + \pair[y]{b}",
            r"\DeclareMathOperator*{\argmax}{arg\,max} \argmax_x f(x)",
            r"\renewcommand{\vec}[1]{\mathbf{#1}} \vec{a} \cdot \vec{b}",
            r"\providecommand{\d}{\mathrm{d}} \int x \, \d x",
            r"\def\half{\tfrac12}\def\f #1#2{\half #1 + #2} \f{a}{b}",
            r"\newcommand{\red}[1]{\textcolor{#ff0000}{#1}} \red{x} + {\color{#123456} y}",
            r"\renewcommand{\arraystretch}{1.5}\begin{array}{c|c}a & b \\ c & d\end{array}",
            "x % \\def\\a{\\a}\n",
        ] {
            assert_eq!(growth::allowed(tex), Ok(()), "{tex}");
            assert!(svg(tex, true).is_ok(), "{tex}");
        }
    }

    /// Each could be repeated where the scan does not see it.
    #[test]
    fn a_macro_that_is_not_plain_is_invalid() {
        all_are(
            Err(NotDrawn::Invalid),
            &[
                // Defined twice, after its use, by itself, or by another.
                r"\def\a{x}\def\a{y}\a",
                r"\a\def\a{x}",
                r"\def\a{\b}\def\b{x}\a",
                r"\def\a{\substack{x\a}}\a",
                r"\def\a{\def\b{x}}\a\b",
                r"\text{\def\a{\a}}",
                // An argument twice, or not in order.
                r"\newcommand{\a}[1]{#1#1}\a{x}",
                r"\def\a#2{x}\a{x}",
                // A name that is not written out, or no command of letters.
                r"\def\d#1{\def#1{x}}\d\p",
                r"\def\d{\def}\d\p{x}",
                r"\def\\{x}",
                r"\newcommand{a}{x}",
                r"\newcommand{\a\b}{x}",
                // The other definitions.
                r"\let\a\b",
                r"\edef\a{x}\a",
                r"\newenvironment{e}{x}{y}\begin{e}\end{e}",
                r"\DeclarePairedDelimiter{\abs}{|}{|}\abs{x}",
                r"\DeclareSIUnit{\a}{\metre\metre}\si{\a}",
            ],
        );
    }

    #[test]
    fn a_command_that_the_library_writes_is_not_defined_anew() {
        all_are(
            Err(NotDrawn::Invalid),
            &[
                r"\renewcommand{\left}{xxxx}\abs{x}",
                r"\renewcommand{\begin}{x}",
                r"\renewcommand{\vec}[1]{\va{#1}}\va{x}",
            ],
        );
    }

    /// The commands of physics and siunitx that write what they are given more
    /// than once are weighed so.
    #[test]
    fn what_repeats_its_arguments_grows_by_it() {
        let nested = |open: &str, levels: usize| {
            format!(
                "{}{}{}",
                open.repeat(levels),
                "x".repeat(500),
                "}".repeat(levels)
            )
        };
        for open in [r"\ketbra{", r"\abs*{", r"\ev{x}{", r"\braket*{"] {
            assert_eq!(
                growth::allowed(&nested(open, 12)),
                Err(NotDrawn::TooLarge),
                "{open}"
            );
            assert_eq!(growth::allowed(&nested(open, 2)), Ok(()), "{open}");
        }
        // By a chain of macros, of which none has it within braces.
        let chain: String = ('b'..'z')
            .map(|c| format!(r"\def\x{c}{{\ketbra{{\x{}}}}}", char::from(c as u8 - 1)))
            .collect();
        let chain = format!(r"\def\xa{{x}}{chain}\xy");
        assert_eq!(growth::allowed(&chain), Err(NotDrawn::TooLarge));
        let columns = format!(
            r"\begin{{array}}{{{}|{}}}x\end{{array}}",
            r"*{50}{".repeat(5),
            "}".repeat(5)
        );
        assert_eq!(growth::allowed(&columns), Err(NotDrawn::TooLarge));
        let list = format!(r"\SIlist{{{}}}{{{}}}", "1;".repeat(1000), "m".repeat(1000));
        assert_eq!(growth::allowed(&list), Err(NotDrawn::TooLarge));
        all_are(
            Err(NotDrawn::Invalid),
            &[
                r"\def\a{x}\ketbra\a",
                r"\def\k{\ketbra}\k{x}",
                r"\def\k#1{\dv[#1]{f}{x}}\k{\k{2}}",
                r"\dv[{]}\ket{x}]{f}{x}",
                r"\xmat{x}{64}{64}",
                r"\pmqty{\dmat{a,b}}",
                r"\verb|{|",
                r"\url{%}x",
            ],
        );
        for tex in [
            r"\ketbra{\psi}{\phi} + \dv[2]{f}{x} + \abs*{\frac{x}{2}} + \ev{A}{\psi}",
            r"\SIlist{1;2;3}{\metre}",
            r"\begin{array}{*{3}{c|}c}1&2&3&4\end{array}",
        ] {
            assert_eq!(growth::allowed(tex), Ok(()), "{tex}");
            assert!(svg(tex, true).is_ok(), "{tex}");
        }
    }

    #[test]
    fn macros_that_grow_too_much_are_too_large_unread() {
        let dots = r"\def\p{\hdotsfor{50}}\def\q{\p\p\p\p\p\p\p\p}\def\r{\q\q\q\q\q\q\q\q}";
        let long = format!(
            r"\def\p{{{}}}\substack{{{}}}",
            "x".repeat(2000),
            r"\p".repeat(200)
        );
        let grid = format!(
            r"\begin{{tikzcd}}a{}{}b\end{{tikzcd}}",
            "&".repeat(1500),
            r"\\".repeat(1200)
        );
        for tex in [dots.to_owned() + &r"\r".repeat(20), long, grid] {
            assert_eq!(growth::allowed(&tex), Err(NotDrawn::TooLarge), "{tex}");
        }
    }

    /// The label of an arrow is laid out twice, and one in it four times: 20 of
    /// them take seconds.
    #[test]
    fn arrows_of_diagrams_in_each_other_weigh_twice_as_much_each() {
        let nested = |levels: usize| {
            let (open, close) = (r"\begin{CD}x@>{", r"}>>x\end{CD}");
            format!("{}x{}", open.repeat(levels), close.repeat(levels))
        };
        too_large(&nested(20));
        assert_eq!(weighed(&nested(3)), Ok(()));
        // Beside each other they are only two.
        let apart = r"\begin{CD}x@>a>>x\end{CD}".repeat(100);
        assert_eq!(weighed(&apart), Ok(()));
    }

    /// `\vdotswithin` is as wide as what is in it, which is made once for that.
    #[test]
    fn dots_within_each_other_weigh_twice_as_much_each() {
        let nested = |levels| format!("{}x{}", r"\vdotswithin{".repeat(levels), "}".repeat(levels));
        too_large(&nested(25));
        assert_eq!(weighed(&nested(3)), Ok(()));
    }

    /// 4 kB as they are written, without macros or great lengths.
    #[test]
    fn a_long_ordinary_formula_is_drawn() {
        for (open, part, close) in [
            ("", r"\frac{a_1^2 + \sqrt{b}}{\left( c + d \right)} + ", "x"),
            (
                "",
                r"\int_0^\infty e^{-x^2} \, dx = \sum_{k=1}^{n} \alpha_k + ",
                "x",
            ),
            (
                r"\begin{aligned}",
                r"f(x) &= \left( \frac{x}{y} \right)^2 + \ln x \\ ",
                r"\end{aligned}",
            ),
            (
                r"\left[\begin{array}{c:c:c}",
                r"a_{11} & \frac12 & \sqrt{x} \\ \hdashline ",
                r"x\end{array}\right]",
            ),
            ("", r"\ce{2H2 + O2 ->[\Delta] 2H2O} \\ ", "x"),
        ] {
            let times = (MAX_TEX - open.len() - close.len()) / part.len();
            let tex = format!("{open}{}{close}", part.repeat(times));
            assert!(tex.len() > MAX_TEX - 100);
            assert!(
                svg(&tex, true).is_ok(),
                "{part}: {:?}",
                svg(&tex, true).err()
            );
        }
    }
}
