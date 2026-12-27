// The SVG of a formula, read and measured, for the tests of formulas as
// pictures (markdown 6, formula-svg). No crate has this file as part of it: a
// test takes it in with `#[path]`.
//
// * [`read`] is a reader of the XML such an SVG may be: elements, attributes
//   in double quotes and the five named references. A comment, a doctype, a
//   processing instruction, a CDATA section, a name with a colon and any text
//   but white space are errors, as is all that is not well formed.
// * [`checked`] holds the elements and attributes to a list, with nothing in
//   them that names a thing outside the SVG.
// * [`drawn`] walks what is painted, through every transform, and gives each
//   shape's colour and points. It measures the outlines themselves and knows
//   nothing of the program that wrote them.
//
// **Which way a measure errs.** The points of a shape are all on its ink: a
// curve is sampled, never boxed by its control points, which only hold it. So a
// box round the points is never larger than the ink, and smaller by less than
// a hundredth of the curve. A test that all points are within the size never
// fails for a formula that is right; one that the size is no larger than the
// points must leave some room.

#![allow(dead_code)]

use std::collections::HashMap;

/// SVG's namespace, the only address an SVG of ours has in it.
pub const NAMESPACE: &str = "http://www.w3.org/2000/svg";

const ELEMENTS: [&str; 8] = ["svg", "defs", "path", "g", "use", "rect", "line", "ellipse"];

/// What an attribute may be: where a shape is, how it is painted, and `id`.
/// `style`, `class` and what runs a script are not among them.
const ATTRIBUTES: [&str; 26] = [
    "xmlns",
    "viewBox",
    "width",
    "height",
    "id",
    "href",
    "d",
    "transform",
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "rx",
    "ry",
    "fill",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "overflow",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Element>,
}

impl Element {
    pub fn get(&self, name: &str) -> Option<&str> {
        let found = self.attributes.iter().find(|(of, _)| of == name);
        found.map(|(_, value)| value.as_str())
    }

    /// This element and all within it.
    pub fn all(&self) -> Vec<&Element> {
        let mut all = vec![self];
        let mut at = 0;
        while at < all.len() {
            all.extend(&all[at].children);
            at += 1;
        }
        all
    }

    fn number(&self, name: &str) -> Result<f64, String> {
        self.get(name).map_or(Ok(0.0), number)
    }
}

fn number(text: &str) -> Result<f64, String> {
    let number: f64 = text.trim().parse().map_err(|_| format!("number {text}"))?;
    let finite = number.is_finite() && !text.contains(|c: char| c.is_alphabetic() && c != 'e');
    finite.then_some(number).ok_or(format!("number {text}"))
}

/// The numbers of a list with white space, commas or signs between them.
fn numbers(text: &str) -> Result<Vec<f64>, String> {
    let mut found = Vec::new();
    let mut word = String::new();
    let mut end = |word: &mut String| -> Result<(), String> {
        if !word.is_empty() {
            found.push(number(word)?);
            word.clear();
        }
        Ok(())
    };
    for c in text.chars() {
        let exponent = word.ends_with('e');
        match c {
            ' ' | ',' | '\n' | '\t' | '\r' => end(&mut word)?,
            '-' | '+' if !exponent => {
                end(&mut word)?;
                word.push(c);
            }
            '.' if word.contains('.') => {
                end(&mut word)?;
                word.push(c);
            }
            'E' => word.push('e'),
            c => word.push(c),
        }
    }
    end(&mut word)?;
    Ok(found)
}

// ---- The XML ----

struct Reader<'a> {
    rest: &'a str,
}

/// The one element of `text`.
pub fn read(text: &str) -> Result<Element, String> {
    let allowed = |c: char| !c.is_control() || matches!(c, '\t' | '\n' | '\r');
    if let Some(c) = text
        .chars()
        .find(|c| !allowed(*c) || matches!(c, '\u{fffe}' | '\u{ffff}'))
    {
        return Err(format!("character {c:?}"));
    }
    let mut reader = Reader { rest: text };
    let root = reader.element()?;
    reader.space();
    match reader.rest {
        "" => Ok(root),
        rest => Err(format!("after the root: {}", start(rest))),
    }
}

fn start(text: &str) -> String {
    text.chars().take(60).collect()
}

impl Reader<'_> {
    fn space(&mut self) -> bool {
        let before = self.rest.len();
        self.rest = self.rest.trim_start_matches([' ', '\t', '\n', '\r']);
        self.rest.len() < before
    }

    fn take(&mut self, what: &str) -> bool {
        let rest = self.rest.strip_prefix(what);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn must(&mut self, what: &str) -> Result<(), String> {
        let found = self.take(what);
        found
            .then_some(())
            .ok_or_else(|| format!("no `{what}` at: {}", start(self.rest)))
    }

    fn name(&mut self) -> Result<String, String> {
        let within = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let end = self.rest.find(|c| !within(c)).unwrap_or(self.rest.len());
        let (name, rest) = self.rest.split_at(end);
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Err(format!("no name at: {}", start(self.rest)));
        }
        self.rest = rest;
        Ok(name.to_owned())
    }

    /// Recurses as deep as the elements do, which are few in a formula.
    fn element(&mut self) -> Result<Element, String> {
        self.must("<")?;
        let name = self.name()?;
        let mut element = Element {
            name,
            attributes: Vec::new(),
            children: Vec::new(),
        };
        loop {
            let spaced = self.space();
            if self.take("/>") {
                return Ok(element);
            }
            if self.take(">") {
                break;
            }
            if !spaced {
                return Err(format!("no space at: {}", start(self.rest)));
            }
            let name = self.name()?;
            self.must("=\"")?;
            let (value, rest) = self.rest.split_once('"').ok_or("a quote is open")?;
            self.rest = rest;
            if element.get(&name).is_some() {
                return Err(format!("two attributes `{name}`"));
            }
            element.attributes.push((name, plain(value)?));
        }
        loop {
            self.space();
            if self.take("</") {
                if self.name()? != element.name {
                    return Err(format!("`{}` is not closed", element.name));
                }
                self.space();
                self.must(">")?;
                return Ok(element);
            }
            element.children.push(self.element()?);
        }
    }
}

/// `value` with its references replaced.
fn plain(value: &str) -> Result<String, String> {
    if value.contains('<') {
        return Err(format!("`<` in the value {value}"));
    }
    let mut pieces = value.split('&');
    let mut plain = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        let (name, rest) = piece.split_once(';').ok_or("a reference is open")?;
        plain.push(match name {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => return Err(format!("reference `{name}`")),
        });
        plain.push_str(rest);
    }
    Ok(plain)
}

// ---- What may be in it ----

/// Whether `value` is a paint of ours: `none`, `currentColor`, a name or a
/// number after `#`.
fn is_paint(value: &str) -> bool {
    let name = value.strip_prefix('#').unwrap_or(value);
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric())
}

/// The SVG `text`, when it has only the elements and attributes that one of
/// ours may have, and nothing in it names a thing outside it.
pub fn checked(text: &str) -> Result<Element, String> {
    let root = read(text)?;
    if root.name != "svg" || root.get("xmlns") != Some(NAMESPACE) {
        return Err(format!("the root is {:?}", (root.name, root.attributes)));
    }
    let all = root.all();
    let mut ids: Vec<&str> = all.iter().filter_map(|e| e.get("id")).collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() < count {
        return Err("an id is there twice".into());
    }
    for (at, element) in all.iter().enumerate() {
        let name = element.name.as_str();
        if !ELEMENTS.contains(&name) || (name == "svg") != (at == 0) {
            return Err(format!("element `{name}`"));
        }
        for (of, value) in &element.attributes {
            let right = match of.as_str() {
                "xmlns" => at == 0 && value == NAMESPACE,
                "href" => {
                    let id = value.strip_prefix('#');
                    name == "use" && id.is_some_and(|id| ids.binary_search(&id).is_ok())
                }
                "fill" | "stroke" => is_paint(value),
                of => ATTRIBUTES.contains(&of) && !value.contains(['#', ':', ';', '&', '<', '"']),
            };
            // `matrix(…)` is the one thing with a parenthesis.
            if !right || (of != "transform" && value.contains('(')) || value.contains("url") {
                return Err(format!("`{name}` has {of}=\"{value}\""));
            }
        }
    }
    Ok(root)
}

// ---- What is painted ----

pub type Point = (f64, f64);

/// The corners of a box: the least x and y, and the greatest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Bounds {
    pub fn round(points: impl IntoIterator<Item = Point>) -> Option<Bounds> {
        points.into_iter().fold(None, |bounds, (x, y)| {
            let b = bounds.unwrap_or(Bounds {
                left: x,
                top: y,
                right: x,
                bottom: y,
            });
            Some(Bounds {
                left: b.left.min(x),
                top: b.top.min(y),
                right: b.right.max(x),
                bottom: b.bottom.max(y),
            })
        })
    }

    pub fn middle(self) -> Point {
        (
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        )
    }
}

/// One thing painted.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    /// The element: `path`, `rect`, `line` or `ellipse`.
    pub kind: String,
    /// The paint of its inside or its line, as it is written.
    pub paint: String,
    /// Points of its ink, y pointing down.
    pub points: Vec<Point>,
}

impl Shape {
    pub fn bounds(&self) -> Bounds {
        Bounds::round(self.points.iter().copied()).expect("a shape has points")
    }
}

/// What an SVG paints, in the units of its view.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub view: Bounds,
    /// In the order they are painted.
    pub shapes: Vec<Shape>,
}

impl Drawn {
    pub fn ink(&self) -> Option<Bounds> {
        let points = self.shapes.iter().flat_map(|s| s.points.iter().copied());
        Bounds::round(points)
    }

    /// How far the ink goes past the view, at the side where that is most.
    pub fn outside(&self) -> f64 {
        let Some(ink) = self.ink() else { return 0.0 };
        let view = self.view;
        [
            view.left - ink.left,
            view.top - ink.top,
            ink.right - view.right,
            ink.bottom - view.bottom,
        ]
        .into_iter()
        .fold(0.0, f64::max)
    }

    /// The same in em, from the left end of the baseline, for an SVG of this
    /// `width` and `depth` in em.
    pub fn in_em(&self, width: f64, depth: f64) -> Drawn {
        let scale = width / (self.view.right - self.view.left);
        let baseline = self.view.bottom - depth / scale;
        let left = self.view.left;
        let place = |(x, y): Point| ((x - left) * scale, (y - baseline) * scale);
        let (view_left, top) = place((self.view.left, self.view.top));
        let (right, bottom) = place((self.view.right, self.view.bottom));
        let shapes = self.shapes.iter().map(|shape| Shape {
            points: shape.points.iter().copied().map(place).collect(),
            ..shape.clone()
        });
        Drawn {
            view: Bounds {
                left: view_left,
                top,
                right,
                bottom,
            },
            shapes: shapes.collect(),
        }
    }
}

/// A length in em that is lost where numbers are written short.
pub const ROUNDING: f64 = 0.005;

/// What the SVG `text` of a formula paints, in em from the left end of its
/// baseline, when it is one that [`checked`] lets through and its size is
/// `width` by `height` em, `depth` of it below the baseline.
pub fn formula(text: &str, width: f64, height: f64, depth: f64) -> Result<Drawn, String> {
    let size = format!("{width} by {height}, {depth} below");
    let finite = [width, height, depth].iter().all(|n| n.is_finite());
    if !finite || width <= 0.0 || height <= 0.0 || depth < 0.0 || depth > height + ROUNDING {
        return Err(format!("the size is {size}"));
    }
    let drawn = drawn(&checked(text)?)?;
    if drawn.shapes.is_empty() {
        return Err("nothing is painted".into());
    }
    let drawn = drawn.in_em(width, depth);
    let view = drawn.view.bottom - drawn.view.top;
    if (view - height).abs() > ROUNDING + height / 1000.0 {
        return Err(format!("the view is {view} em high, the size is {size}"));
    }
    Ok(drawn)
}

/// `(x, y)` → `(a x + c y + e, b x + d y + f)`.
type Matrix = [f64; 6];

const SAME: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn through([a, b, c, d, e, f]: Matrix, (x, y): Point) -> Point {
    (a * x + c * y + e, b * x + d * y + f)
}

/// First `inner`, then `outer`.
fn after(outer: Matrix, [a, b, c, d, e, f]: Matrix) -> Matrix {
    let [oa, ob, oc, od, _, _] = outer;
    let (e, f) = through(outer, (e, f));
    [
        oa * a + oc * b,
        ob * a + od * b,
        oa * c + oc * d,
        ob * c + od * d,
        e,
        f,
    ]
}

fn transform(text: &str) -> Result<Matrix, String> {
    let mut whole = SAME;
    let mut rest = text.trim();
    while !rest.is_empty() {
        let wrong = || format!("transform {text}");
        let (name, after_name) = rest.split_once('(').ok_or_else(wrong)?;
        let (inner, after_it) = after_name.split_once(')').ok_or_else(wrong)?;
        let one = match (name.trim(), &numbers(inner)?[..]) {
            ("matrix", [a, b, c, d, e, f]) => [*a, *b, *c, *d, *e, *f],
            ("translate", [x]) => [1.0, 0.0, 0.0, 1.0, *x, 0.0],
            ("translate", [x, y]) => [1.0, 0.0, 0.0, 1.0, *x, *y],
            ("scale", [both]) => [*both, 0.0, 0.0, *both, 0.0, 0.0],
            ("scale", [x, y]) => [*x, 0.0, 0.0, *y, 0.0, 0.0],
            ("rotate", [angle]) => {
                let (sin, cos) = angle.to_radians().sin_cos();
                [cos, sin, -sin, cos, 0.0, 0.0]
            }
            _ => return Err(wrong()),
        };
        whole = after(whole, one);
        rest = after_it.trim_start_matches([' ', ',', '\n', '\t']);
    }
    Ok(whole)
}

/// What a shape takes from the elements it is in.
#[derive(Clone)]
struct Style {
    fill: String,
    stroke: String,
    stroke_width: f64,
    round: bool,
}

/// What the SVG paints, each `use` followed to what it names.
pub fn drawn(root: &Element) -> Result<Drawn, String> {
    let view = numbers(root.get("viewBox").ok_or("no viewBox")?)?;
    let [x, y, width, height] = view[..] else {
        return Err(format!("viewBox {view:?}"));
    };
    if width <= 0.0 || height <= 0.0 {
        return Err(format!("viewBox {view:?}"));
    }
    let all = root.all().into_iter();
    let mut painter = Painter {
        named: all.filter_map(|e| Some((e.get("id")?, e))).collect(),
        shapes: Vec::new(),
    };
    let style = Style {
        fill: "black".into(),
        stroke: "none".into(),
        stroke_width: 1.0,
        round: false,
    };
    painter.children(root, SAME, &style, 0)?;
    Ok(Drawn {
        view: Bounds {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        },
        shapes: painter.shapes,
    })
}

struct Painter<'a> {
    named: HashMap<&'a str, &'a Element>,
    shapes: Vec<Shape>,
}

impl Painter<'_> {
    fn children(&mut self, of: &Element, m: Matrix, style: &Style, uses: u8) -> Result<(), String> {
        for child in &of.children {
            self.paint(child, m, style, uses)?;
        }
        Ok(())
    }

    fn paint(&mut self, of: &Element, m: Matrix, style: &Style, uses: u8) -> Result<(), String> {
        let m = match of.get("transform") {
            Some(text) => after(m, transform(text)?),
            None => m,
        };
        let mut style = style.clone();
        if let Some(fill) = of.get("fill") {
            style.fill = fill.to_owned();
        }
        if let Some(stroke) = of.get("stroke") {
            style.stroke = stroke.to_owned();
        }
        if let Some(width) = of.get("stroke-width") {
            style.stroke_width = number(width)?;
        }
        if let Some(cap) = of.get("stroke-linecap") {
            style.round = cap == "round";
        }
        let n = |name| of.number(name);
        match of.name.as_str() {
            "defs" => {}
            "g" => self.children(of, m, &style, uses)?,
            "use" => {
                let id = of.get("href").and_then(|href| href.strip_prefix('#'));
                let named = id.and_then(|id| self.named.get(id).copied());
                let named = named.ok_or("`use` of nothing")?;
                if uses > 8 {
                    return Err("`use` in a ring".into());
                }
                let m = after(m, [1.0, 0.0, 0.0, 1.0, n("x")?, n("y")?]);
                self.paint(named, m, &style, uses + 1)?;
            }
            "path" => {
                // The line of an outline is not measured.
                if style.stroke != "none" {
                    return Err("a path with a line".into());
                }
                let points = outline(of.get("d").unwrap_or_default())?;
                self.add("path", &style.fill, points, m);
            }
            "rect" => {
                if style.stroke != "none" {
                    return Err("a rect with a line".into());
                }
                let (x, y, w, h) = (n("x")?, n("y")?, n("width")?, n("height")?);
                if w < 0.0 || h < 0.0 {
                    return Err(format!("a rect of {w} by {h}"));
                }
                if w > 0.0 && h > 0.0 {
                    let corners = vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
                    self.add("rect", &style.fill, corners, m);
                }
            }
            "line" => {
                let half = style.stroke_width / 2.0;
                let ends = [(n("x1")?, n("y1")?), (n("x2")?, n("y2")?)];
                let (dx, dy) = (ends[1].0 - ends[0].0, ends[1].1 - ends[0].1);
                let long = dx.hypot(dy);
                let mut points = Vec::new();
                for (x, y) in ends {
                    if style.round {
                        points.extend(ring(x, y, half, half));
                    } else if long > 0.0 {
                        let (sx, sy) = (-dy / long * half, dx / long * half);
                        points.extend([(x + sx, y + sy), (x - sx, y - sy)]);
                    }
                }
                self.add("line", &style.stroke, points, m);
            }
            "ellipse" => {
                let (cx, cy, rx, ry) = (n("cx")?, n("cy")?, n("rx")?, n("ry")?);
                if style.fill != "none" {
                    self.add("ellipse", &style.fill, ring(cx, cy, rx, ry), m);
                }
                if style.stroke != "none" {
                    // Its line ends no nearer than this between the axes.
                    let half = style.stroke_width / 2.0;
                    let outer = ring(cx, cy, rx + half, ry + half);
                    self.add("ellipse", &style.stroke, outer, m);
                }
            }
            name => return Err(format!("element `{name}`")),
        }
        Ok(())
    }

    fn add(&mut self, kind: &str, paint: &str, points: Vec<Point>, m: Matrix) {
        if paint != "none" && !points.is_empty() {
            self.shapes.push(Shape {
                kind: kind.to_owned(),
                paint: paint.to_owned(),
                points: points.into_iter().map(|p| through(m, p)).collect(),
            });
        }
    }
}

fn ring(cx: f64, cy: f64, rx: f64, ry: f64) -> Vec<Point> {
    let angle = |i: u32| (f64::from(i) * 5.0).to_radians();
    (0..72)
        .map(|i| (cx + rx * angle(i).cos(), cy + ry * angle(i).sin()))
        .collect()
}

/// How many points a curve is sampled at.
const SAMPLES: u32 = 24;

/// The points of the path `d`: the ends of its lines and samples of its
/// curves.
fn outline(d: &str) -> Result<Vec<Point>, String> {
    let mut points = Vec::new();
    let (mut at, mut first): (Point, Point) = ((0.0, 0.0), (0.0, 0.0));
    // The last control point, and whether it was of a cubic curve.
    let mut control: Option<(Point, bool)> = None;
    let mut rest = d.trim();
    if !rest.is_empty() && !rest.starts_with(['M', 'm']) {
        return Err(format!("path {}", start(rest)));
    }
    while let Some(command) = rest.chars().next() {
        if !command.is_ascii_alphabetic() {
            return Err(format!("path {}", start(rest)));
        }
        rest = &rest[1..];
        let end = rest.find(|c: char| c.is_ascii_alphabetic() && c != 'e');
        let (given, after_it) = rest.split_at(end.unwrap_or(rest.len()));
        rest = after_it;
        let given = numbers(given)?;
        let kind = command.to_ascii_uppercase();
        let takes = match kind {
            'Z' => 0,
            'H' | 'V' => 1,
            'M' | 'L' | 'T' => 2,
            'S' | 'Q' => 4,
            'C' => 6,
            _ => return Err(format!("path command {command}")),
        };
        if kind == 'Z' {
            at = first;
            control = None;
            continue;
        }
        if given.is_empty() || given.len() % takes != 0 {
            return Err(format!("path command {command} with {given:?}"));
        }
        for (i, given) in given.chunks(takes).enumerate() {
            let from = if command.is_ascii_lowercase() {
                at
            } else {
                (0.0, 0.0)
            };
            let p = |i: usize| (from.0 + given[i], from.1 + given[i + 1]);
            let mirrored = |cubic: bool| match control {
                Some(((x, y), of)) if of == cubic => (2.0 * at.0 - x, 2.0 * at.1 - y),
                _ => at,
            };
            let begin = at;
            let curve = match kind {
                'M' | 'L' => {
                    at = p(0);
                    if kind == 'M' && i == 0 {
                        first = at;
                        control = None;
                        // Nothing is painted by a move alone.
                        continue;
                    }
                    None
                }
                'H' => {
                    at.0 = from.0 + given[0];
                    None
                }
                'V' => {
                    at.1 = from.1 + given[0];
                    None
                }
                'C' => {
                    at = p(4);
                    Some((vec![begin, p(0), p(2), at], (p(2), true)))
                }
                'S' => {
                    let one = mirrored(true);
                    at = p(2);
                    Some((vec![begin, one, p(0), at], (p(0), true)))
                }
                'Q' => {
                    at = p(2);
                    Some((vec![begin, p(0), at], (p(0), false)))
                }
                _ => {
                    let one = mirrored(false);
                    at = p(0);
                    Some((vec![begin, one, at], (one, false)))
                }
            };
            points.push(begin);
            control = curve.as_ref().map(|(_, control)| *control);
            if let Some((held, _)) = curve {
                points.extend((1..SAMPLES).map(|i| on_curve(&held, i)));
            }
            points.push(at);
        }
    }
    Ok(points)
}

/// The point at `i` of [`SAMPLES`] on the curve that `held` holds.
fn on_curve(held: &[Point], i: u32) -> Point {
    let t = f64::from(i) / f64::from(SAMPLES);
    let mut held = held.to_vec();
    while held.len() > 1 {
        let between = |(a, b): (&Point, &Point)| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        held = held.iter().zip(&held[1..]).map(between).collect();
    }
    held[0]
}
