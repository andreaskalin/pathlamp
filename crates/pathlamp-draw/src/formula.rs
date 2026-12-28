//! The TeX of a formula as an SVG of outlines.
//!
//! The only module that names `mathra`, which reads the TeX and sets it in
//! boxes. The SVG is written here: the library's own has the author's text,
//! classes and styles in it.
//!
//! **What a formula may cost.** The library has no limits, cannot be stopped,
//! and ends the program when it asks for more memory than there is. So it gets
//! no text but one that is written here, of commands on a list ([`tex`]), and
//! the tree it reads that into is weighed before it is laid out ([`load`]).

mod load;
mod tex;

use std::collections::BTreeSet;
use std::fmt::Write;

use mathra::Locale;
use mathra::font::{Font, MathFont};
use mathra::input::latex;
use mathra::layout::{self, Item, MathBox};
use mathra::rules::Registry;

use crate::{FormulaSvg, MAX_TEX, NotDrawn, forced, net};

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
    let written = tex::written(tex)?;
    // The library panics on some wrong TeX.
    let drawn = net::caught(|| {
        forced::check(tex);
        set(&written, block)
    });
    drawn.unwrap_or(Err(NotDrawn::Invalid))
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
            // A box without a ground has it as a rule too.
            Item::Rule {
                x,
                y,
                width,
                height,
                color,
            } if *width > 0.0 && *height > 0.0 && color.as_deref() != Some(tex::NO_GROUND) => {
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

#[cfg(test)]
mod tests {
    use super::tex::{Argument, samples, samples_within};
    use super::*;

    /// The tree of `tex`, as the library gives it.
    #[track_caller]
    fn tree(tex: &str) -> String {
        let written = tex::written(tex).unwrap_or_else(|why| panic!("{why:?}: {tex}"));
        let tree = latex::read_with(&written, Locale::default(), &mut Registry::default(), true);
        let tree = tree.unwrap_or_else(|wrong| panic!("{wrong}: {tex}, as {written}"));
        tree.to_json()
    }

    /// What a formula would cost by its tree alone: it is not laid out. Each
    /// that is too large was seen to take seconds, or gigabytes.
    #[track_caller]
    fn weighed(tex: &str) -> Result<(), NotDrawn> {
        load::allowed(&tree(tex))
    }

    #[track_caller]
    fn too_large(tex: &str) {
        let shown: String = tex.chars().take(80).collect();
        assert_eq!(weighed(tex), Err(NotDrawn::TooLarge), "{shown}");
    }

    /// The list tells the truth of what the library takes: what comes after it
    /// is read as it is without the command.
    #[test]
    fn every_command_takes_no_more_than_the_list_tells() {
        let rest = r"{+}[=]*(,)|/|";
        let row = tree(&format!("1{rest}"));
        let after = row.split_once(r#""value":"1""#).unwrap().1;
        let after = &after[after.find("},{").unwrap() + 2..after.rfind(']').unwrap()];
        for sample in samples(Argument::Letter) {
            let found = tree(&format!("{sample}{rest}"));
            assert!(found.contains(after), "{sample}: {found}\nhas no {after}");
        }
    }

    /// One that wrote an argument twice would do so at each level.
    #[test]
    fn every_command_has_in_its_tree_once_what_it_is_given() {
        for sample in samples(Argument::Sign) {
            let given = tex::written(&sample).unwrap().matches(r"\aleph").count();
            let found = tree(&sample).matches('ℵ').count();
            assert_eq!(found, given, "{sample}");
        }
    }

    #[test]
    fn every_command_on_the_list_is_drawn() {
        for sample in samples(Argument::Letter).chain(samples_within()) {
            let tex = format!("x {sample} x");
            for block in [true, false] {
                let drawn = svg(&tex, block);
                assert!(drawn.is_ok(), "{tex}: {:?}", drawn.err());
            }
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
            assert!(svg(tex, true).is_ok(), "{tex}");
        }
    }

    /// Each level copies all that is in it.
    #[test]
    fn what_is_deep_weighs_more_than_what_is_beside_each_other() {
        // A bracket is as many pieces as its content is high.
        let high = |bracket: &str, times: usize, levels: usize| {
            let (open, close) = (r"\binom{".repeat(levels), "}{x}".repeat(levels));
            format!("{open}{}{close}", bracket.repeat(times))
        };
        too_large(&high(r"\left(\rule{1em}{999em}\right)", 400, 10));
        assert_eq!(
            weighed(&high(r"\left(\rule{1em}{1em}\right)", 100, 1)),
            Ok(())
        );
        let letters = "x".repeat(3_000);
        let grown = format!(r"\def\p{{{letters}}}");
        too_large(&(grown.clone() + &high(r"\p\p\p\p\p", 1, 30)));
        assert_eq!(weighed(&(grown + r"\p\p\p\p\p")), Ok(()));
    }

    /// It is as high as the brackets round it.
    #[test]
    fn a_sign_in_the_middle_weighs_as_a_bracket() {
        let signs = |times: usize| {
            let (open, close) = (r"\binom{".repeat(10), "}{x}".repeat(10));
            let signs = r"\middle|".repeat(times);
            format!(r"{open}\left(\rule{{1em}}{{999em}}{signs}\right){close}")
        };
        too_large(&signs(400));
        assert_eq!(weighed(&signs(10)), Ok(()));
    }

    #[test]
    fn a_length_over_the_longest_side_is_too_large() {
        for tex in [r"\rule{1em}{1001em}", r"\hspace{-10000000em}x"] {
            let read = latex::read_with(tex, Locale::default(), &mut Registry::default(), true);
            let weighed = load::allowed(&read.unwrap().to_json());
            assert_eq!(weighed, Err(NotDrawn::TooLarge), "{tex}");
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
        ] {
            too_large(&tex);
        }
        let rows = r"a & b \\ \hdashline ".repeat(20);
        let ordinary = format!(r"\left[\begin{{array}}{{c:c}}{rows}c & d\end{{array}}\right]");
        assert_eq!(weighed(&ordinary), Ok(()));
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
