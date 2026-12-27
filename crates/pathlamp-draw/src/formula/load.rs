//! What the layout of a formula may cost, weighed beforehand on its tree.
//!
//! The library gives the tree as JSON, and as that it is read here: as names,
//! texts and numbers, without a match on each of its fifty kinds of node.
//! The names are those of the version that `Cargo.toml` pins.
//!
//! The layout makes every part anew at each level it is in, so the unit is **a
//! part made once**: a node weighs as much as it is deep. Some weigh more
//! than they show, as they are drawn in as many pieces as they are long: a
//! high bracket, a dashed line. How long that is only the layout finds out, so
//! it is taken to be at most [`Load::extent`]. That is far too much for most,
//! but costs a formula nothing that has no such line and no great length.

use crate::NotDrawn;

/// The most work: half a second of a release build for the worst texts found,
/// high brackets by macros. The heaviest ordinary formula of 4 kB in the
/// tests, a table with a dashed line after each row, has two thirds of it.
const MAX_WORK: f64 = 1_500_000.0;

/// The longest length a formula may name, in em. One over the longest side of
/// a formula cannot be drawn anyway, and may ask for more memory than there
/// is.
const MAX_LENGTH: f64 = 1000.0;

/// The most pieces of the brackets of a node: 200 for each.
const BRACKETS: f64 = 400.0;

/// The dashes of an em of a line.
const DASHES: f64 = 1.25;

/// The most parts of a symbol the font lacks, which is composed of lines, and of
/// an arrow of a diagram.
const COMPOSED: f64 = 50.0;

/// The kinds of node with a sign that is as high or as wide as what is in it.
const STRETCHED: [&str; 8] = [
    "accent",
    "arrow",
    "brace",
    "delimited",
    "root",
    "stacked",
    "table",
    "vertical-arrow",
];

/// Whether the layout of `tree`, the JSON of a formula, may begin.
pub(super) fn allowed(tree: &str) -> Result<(), NotDrawn> {
    let mut load = Load {
        larger: 1.0,
        ..Load::default()
    };
    for token in Tokens::of(tree) {
        load.add(token)?;
    }
    if load.work() > MAX_WORK {
        return Err(NotDrawn::TooLarge);
    }
    Ok(())
}

#[derive(Default)]
struct Load<'a> {
    /// The name read last, which the texts and numbers after it are of.
    name: &'a str,
    depth: f64,
    /// The depths of the nodes around this one that make what is in them twice: a
    /// diagram, for arrows as wide as their column, and `\vdotswithin`.
    doubled: Vec<f64>,
    deepest: f64,
    nodes: f64,
    characters: f64,
    /// The nodes and characters, each by how deep it is.
    parts: f64,
    /// The nodes that are [`STRETCHED`], in the same way.
    stretched: f64,
    /// The dashed lines, and the lines that are drawn in very short pieces, each
    /// of which is looked for from the start of the line.
    dashed: f64,
    curved: f64,
    /// The sum of all lengths, in em.
    lengths: f64,
    /// How many times larger a part may be drawn than it is.
    larger: f64,
}

impl<'a> Load<'a> {
    /// How many times a node here is made.
    fn made(&self) -> f64 {
        self.depth * 2.0_f64.powi(self.doubled.len() as i32)
    }

    /// Adds what `token` tells. An error as soon as it is known.
    fn add(&mut self, token: Token<'a>) -> Result<(), NotDrawn> {
        match token {
            Token::Open => {
                self.depth += 1.0;
                self.deepest = self.deepest.max(self.depth);
                self.nodes += 1.0;
                self.parts += self.made();
                // A size in parts of the box's own, which is not known.
                if matches!(self.name, "width" | "height" | "depth") {
                    self.larger = f64::INFINITY;
                }
            }
            Token::Close => {
                self.doubled.pop_if(|depth| *depth == self.depth);
                self.depth -= 1.0;
            }
            Token::Name(name) => {
                self.name = name;
                match name {
                    "from" => self.parts += COMPOSED * self.made(),
                    "via" => self.curved += 1.0,
                    _ => {}
                }
            }
            Token::Text(text) => self.add_text(text)?,
            Token::Number(number) => self.add_number(number)?,
            Token::True if self.name == "dashed" => self.dashed += 1.0,
            Token::True => {}
        }
        if self.parts > MAX_WORK {
            return Err(NotDrawn::TooLarge);
        }
        Ok(())
    }

    fn add_text(&mut self, text: &str) -> Result<(), NotDrawn> {
        match (self.name, text) {
            // Its labels are TeX that only the layout reads.
            ("type", "chemistry") => return Err(NotDrawn::Invalid),
            ("type", kind) if STRETCHED.contains(&kind) => self.stretched += self.made(),
            ("shape", "diagram") | ("type", "vdots-within") => self.doubled.push(self.depth),
            // The box round what is turned or circled is larger than it.
            ("type", "rotated") | ("shape", "circle" | "phase") => self.larger *= 1.5,
            ("line", "dashed") => self.dashed += 1.0,
            ("line", "dotted" | "squiggly") | ("side", "on") => self.curved += 1.0,
            ("name" | "value", text) => {
                self.characters += text.len() as f64;
                self.parts += self.made() * text.len() as f64;
            }
            // The command of a sign that is composed.
            (_, sign) if sign.starts_with('\\') => self.parts += COMPOSED * self.made(),
            _ => {}
        }
        Ok(())
    }

    fn add_number(&mut self, number: f64) -> Result<(), NotDrawn> {
        let number = number.abs();
        match self.name {
            "em" | "width" | "height" | "depth" | "raise" | "thickness" | "padding" | "shift"
            | "sag" => {
                if number > MAX_LENGTH {
                    return Err(NotDrawn::TooLarge);
                }
                self.lengths += number;
            }
            "factor" | "vertical" | "stretch" | "colsep" => self.larger *= number.max(1.0),
            // The columns with a dashed line before them.
            "dashed" => self.dashed += 1.0,
            _ => {}
        }
        Ok(())
    }

    /// The most em the formula and all in it can be long, a node or a
    /// character being one.
    fn extent(&self) -> f64 {
        (self.nodes + self.characters + self.lengths) * self.larger
    }

    fn work(&self) -> f64 {
        let extent = self.extent();
        // Nothing times an extent without end is nothing.
        let pieces = |lines: f64, each: f64| if lines > 0.0 { lines * each } else { 0.0 };
        self.parts
            + pieces(self.stretched, extent.min(BRACKETS))
            + pieces(self.dashed * self.deepest, DASHES * extent)
            + pieces(self.curved, 2.0 * extent * extent)
    }
}

/// What a text of JSON has in it, but for what no weight hangs on.
enum Token<'a> {
    Open,
    Close,
    /// The name of a value of an object.
    Name(&'a str),
    /// A text, as it is written.
    Text(&'a str),
    /// A number. One without end is `null` in JSON.
    Number(f64),
    True,
}

struct Tokens<'a> {
    rest: &'a str,
}

impl<'a> Tokens<'a> {
    fn of(json: &'a str) -> Tokens<'a> {
        Tokens { rest: json }
    }

    /// The first `length` bytes of the rest, which begins after them.
    fn take(&mut self, length: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        taken
    }

    /// The text that begins after its quote.
    fn text(&mut self) -> Token<'a> {
        let mut escaped = false;
        let end = self.rest.bytes().position(|byte| {
            let ends = byte == b'"' && !escaped;
            escaped = byte == b'\\' && !escaped;
            ends
        });
        let text = self.take(end.unwrap_or(self.rest.len()));
        self.take(self.rest.len().min(1));
        if self.rest.starts_with(':') {
            Token::Name(text)
        } else {
            Token::Text(text)
        }
    }

    fn number(&mut self) -> Token<'a> {
        let within = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E');
        let end = self.rest.find(|c| !within(c)).unwrap_or(self.rest.len());
        Token::Number(self.take(end).parse().unwrap_or(f64::INFINITY))
    }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            let first = *self.rest.as_bytes().first()?;
            if matches!(first, b'0'..=b'9' | b'-') {
                return Some(self.number());
            }
            self.take(1);
            match first {
                b'{' => return Some(Token::Open),
                b'}' => return Some(Token::Close),
                b'"' => return Some(self.text()),
                b't' => return Some(Token::True),
                b'n' => return Some(Token::Number(f64::INFINITY)),
                _ => {}
            }
        }
    }
}
