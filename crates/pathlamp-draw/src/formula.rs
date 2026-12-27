//! The TeX of a formula as an SVG of outlines.
//!
//! The only module that names `mathra`, which reads the TeX and sets it in
//! boxes. The SVG is written here: the library's own has the author's text,
//! classes and styles in it.
//!
//! **What a formula may cost.** The library has no limits, cannot be stopped,
//! and ends the program when it asks for more memory than there is. So the
//! formula is weighed between its two halves: it reads the TeX into a tree
//! ([`latex::read_with`]), whose growth by macros it does limit, and the
//! layout of a tree over the limit is never begun ([`load`]).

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
    if tex.len() > MAX_TEX || load::has_dots_that_grow(tex) {
        return Err(NotDrawn::TooLarge);
    }
    // MathML: as TeX it would be its tags, letter by letter.
    if tex.trim_start().starts_with("<math") {
        return Err(NotDrawn::Invalid);
    }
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
