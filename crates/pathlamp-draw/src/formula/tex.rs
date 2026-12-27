//! The TeX of an author, written anew.
//!
//! The library that draws formulas reads TeX without limits, and in ways that
//! its author did not mean to be used by strangers. So it never gets a text
//! that pathlamp has not written: the TeX is read here into commands, signs and
//! groups ([`tokens`]), its macros are put in, each command is looked up in a
//! list ([`list`]) that tells what it takes, and what was read is written in one
//! form for each. What is not on the list is not drawn.
//!
//! In what is written,
//! * a command is followed by a blank or a brace, so nothing joins it;
//! * an argument is in braces, also where TeX could do without;
//! * a brace is always one of a group: as a sign it is `\lbrace`;
//! * there is no comment, no macro, and no `$`: a formula within a text is
//!   `\ensuremath{…}`;
//! * a length is in em, and a colour is a name or `#rrggbb`;
//! * nothing is left of an address, a class, an id or a style.
//!
//! This module does not know the library.

mod colour;
mod list;
mod number;
mod tokens;

use list::{Environment, MONO, PLAIN, Style, Takes};
use tokens::{Input, Token};

use crate::NotDrawn;

/// The longest text that is written, in bytes: five times the longest source.
const MAX_WRITTEN: usize = 20_000;

/// How deep groups, environments and arguments may be in each other.
const MAX_DEPTH: usize = 65;

/// How deep the groups of a formula of chemistry may be in each other.
const MAX_CHEMISTRY: usize = 4;

/// The most cells of all tables, the empty ones at the ends of their rows
/// included, and what is between their columns in each row.
const MAX_CELLS: usize = 10_000;

/// The most times that columns are repeated.
const MAX_REPEATED: usize = 50;

/// How deep a row of a table is at least, in em, for an `\arraystretch` of 1.
const ROW_DEPTH: f64 = 0.36;

/// The colour of the ground of a box that has none.
pub(super) const NO_GROUND: &str = "none";

type Read<T = ()> = Result<T, NotDrawn>;

/// `tex` as it is given to the library.
pub(super) fn written(tex: &str) -> Read<String> {
    let mut writer = Writer {
        input: Input::of(tex)?,
        out: String::new(),
        depth: 0,
        optional: None,
        cells: 0,
    };
    if let Some(stretch) = &writer.input.defined.stretch {
        writer.out = format!(r"\renewcommand{{\arraystretch}}{{{stretch}}}");
    }
    loop {
        match writer.formula(None)? {
            Stop::End => return Ok(writer.out),
            Stop::Row => writer.row()?,
            _ => return Err(NotDrawn::Invalid),
        }
    }
}

/// What ends a formula, and is taken with it.
#[derive(Debug, PartialEq)]
enum Stop {
    /// Nothing is left.
    End,
    /// A closing brace, or the sign that was to end it.
    Close,
    /// `\)`.
    Parenthesis,
    Cell,
    Row,
    /// A line between two rows, by its command.
    Line(&'static str),
    /// A line below some columns.
    PartOfLine,
    EndEnvironment,
    Middle,
    Right,
}

impl Stop {
    fn of(token: Token, until: Option<char>) -> Option<Stop> {
        Some(match token {
            Token::Sign(c) if Some(c) == until => Stop::Close,
            Token::Close if until.is_none() => Stop::Close,
            Token::Sign('&') => Stop::Cell,
            Token::Command(name) => match name {
                "\\" | "cr" | "newline" => Stop::Row,
                "hline" => Stop::Line(r"\hline "),
                "hdashline" => Stop::Line(r"\hdashline "),
                "cline" => Stop::PartOfLine,
                "end" => Stop::EndEnvironment,
                "middle" => Stop::Middle,
                "right" => Stop::Right,
                ")" => Stop::Parenthesis,
                _ => return None,
            },
            _ => return None,
        })
    }
}

struct Writer<'a> {
    input: Input<'a>,
    out: String,
    depth: usize,
    /// The length of `out` where a bracket would be read as an option of what
    /// is written last.
    optional: Option<usize>,
    /// The cells of the tables that are written.
    cells: usize,
}

impl<'a> Writer<'a> {
    fn put(&mut self, text: &str) {
        self.out.push_str(text);
    }

    /// Writes `text`, which would take a bracket after it for its own.
    fn put_before_bracket(&mut self, text: &str) {
        self.put(text);
        self.optional = Some(self.out.len());
    }

    /// The next token, with the blanks before it gone.
    fn take(&mut self) -> Read<Token<'a>> {
        self.input.skip_blanks()?;
        self.input.take()?.ok_or(NotDrawn::Invalid)
    }

    fn within_depth<T>(&mut self, read: impl FnOnce(&mut Self) -> Read<T>) -> Read<T> {
        if self.depth == MAX_DEPTH {
            return Err(NotDrawn::Invalid);
        }
        self.depth += 1;
        let read = read(self)?;
        self.depth -= 1;
        Ok(read)
    }

    /// Checked before each token that is written.
    fn within_length(&self) -> Read {
        if self.out.len() > MAX_WRITTEN {
            return Err(NotDrawn::TooLarge);
        }
        Ok(())
    }

    /// Writes a formula up to what ends it: the sign `until`, or a closing
    /// brace when there is none, or a part of what is round it.
    fn formula(&mut self, until: Option<char>) -> Read<Stop> {
        self.within_depth(|writer| {
            loop {
                writer.within_length()?;
                let Some(token) = writer.input.take()? else {
                    return Ok(Stop::End);
                };
                if let Some(stop) = Stop::of(token, until) {
                    return Ok(stop);
                }
                writer.token(token)?;
            }
        })
    }

    /// Writes the formula within a group whose brace is taken, in braces.
    fn group(&mut self) -> Read {
        self.put("{");
        self.closed(None)?;
        self.put("}");
        Ok(())
    }

    /// Whether nothing is left of the formula that is read, but blanks.
    fn is_at_stop(&mut self) -> Read<bool> {
        self.input.skip_blanks()?;
        let next = self.input.peek()?;
        Ok(next.is_none_or(|token| Stop::of(token, None).is_some()))
    }

    fn closed(&mut self, until: Option<char>) -> Read {
        match self.formula(until)? {
            Stop::Close => Ok(()),
            _ => Err(NotDrawn::Invalid),
        }
    }

    /// Writes a token of a formula, and what it takes.
    fn token(&mut self, token: Token<'a>) -> Read {
        match token {
            Token::Open => self.group(),
            Token::Blank => {
                self.blank();
                Ok(())
            }
            Token::Sign(c) => self.sign(c),
            Token::Command(name) => self.command(name),
            Token::Close | Token::Address(_) | Token::Argument(_) => Err(NotDrawn::Invalid),
        }
    }

    fn blank(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with(' ') {
            self.put(" ");
        }
    }

    fn sign(&mut self, sign: char) -> Read {
        match sign {
            '#' | '$' | '&' => return Err(NotDrawn::Invalid),
            '^' | '_' => {
                self.out.push(sign);
                return self.argument();
            }
            // At the very beginning it could be read as the tag of MathML.
            '<' => self.put(r"\lt "),
            '>' => self.put(r"\gt "),
            '[' => {
                if self.optional == Some(self.out.len()) {
                    self.put(r"\relax ");
                }
                self.put("[");
            }
            sign => self.out.push(sign),
        }
        Ok(())
    }

    /// Writes the formula that a command is given, in braces: a group, a sign,
    /// or a command with what it takes.
    fn argument(&mut self) -> Read {
        match self.take()? {
            Token::Open => self.group(),
            Token::Sign('^' | '_' | '\'') => Err(NotDrawn::Invalid),
            token if Stop::of(token, None).is_some() => Err(NotDrawn::Invalid),
            token => {
                self.put("{");
                self.within_depth(|writer| writer.token(token))?;
                self.put("}");
                Ok(())
            }
        }
    }

    fn arguments(&mut self, count: usize) -> Read {
        (0..count).try_for_each(|_| self.argument())
    }

    /// Whether there is a bracket, which is taken.
    fn bracket(&mut self) -> Read<bool> {
        self.input.skip_blanks()?;
        self.input.take_if(Token::Sign('['))
    }

    /// The signs of an argument, which is no TeX: a name, a number.
    fn plain(&mut self) -> Read<String> {
        match self.take()? {
            Token::Open => self.plain_until(Token::Close),
            Token::Sign(c) => Ok(c.to_string()),
            _ => Err(NotDrawn::Invalid),
        }
    }

    /// The same in brackets, if there are any.
    fn plain_option(&mut self) -> Read<Option<String>> {
        let some = self.bracket()?;
        some.then(|| self.plain_until(Token::Sign(']'))).transpose()
    }

    fn plain_until(&mut self, end: Token) -> Read<String> {
        let mut text = String::new();
        loop {
            match self.input.take()?.ok_or(NotDrawn::Invalid)? {
                token if token == end => return Ok(text.trim().to_owned()),
                Token::Sign(c) => text.push(c),
                Token::Blank => text.push(' '),
                _ => return Err(NotDrawn::Invalid),
            }
        }
    }

    fn command(&mut self, name: &'a str) -> Read {
        // The signs that would be more than a sign to a reader of text.
        let name = match name {
            " " | "&" => {
                self.put(if name == " " { r"\ " } else { r"{\And }" });
                return Ok(());
            }
            "{" => "lbrace",
            "}" => "rbrace",
            "|" => "Vert",
            "$" => "textdollar",
            "dots" if self.is_before_operator()? => "cdots",
            "dots" => "ldots",
            name => name,
        };
        let takes = list::command(name).ok_or(NotDrawn::Invalid)?;
        match takes {
            Takes::Nothing => self.put(&format!(r"\{name} ")),
            Takes::LeftOut => {}
            Takes::Label => drop(self.input.argument()?),
            Takes::Formulas(count) => {
                self.put(&format!(r"\{name}"));
                self.arguments(count)?;
            }
            Takes::OptionAndFormula => {
                self.put(&format!(r"\{name}"));
                if self.bracket()? {
                    self.put("[");
                    let from = self.out.len();
                    self.closed(Some(']'))?;
                    let within = &self.out[from..];
                    let end = within.len().wrapping_sub(1);
                    if !within.starts_with('{') || tokens::closing_brace(within) != Some(end) {
                        self.out.insert(from, '{');
                        self.put("}");
                    }
                    self.put("]");
                }
                self.argument()?;
            }
            Takes::SideAndFormulas => self.with_letter(name, "lcr", 2)?,
            Takes::PartAndFormula => self.with_letter(name, "tb", 1)?,
            Takes::Fraction => self.fraction()?,
            Takes::Struck => self.struck(name)?,
            Takes::Rows => {
                self.put(&format!(r"\{name}{{"));
                if self.take()? != Token::Open {
                    return Err(NotDrawn::Invalid);
                }
                self.cells(Stop::Close, 1, "")?;
                self.put("}");
            }
            Takes::Left => self.left()?,
            Takes::Delimiter => self.delimiter(name)?,
            Takes::Length => {
                let length = self.length()?;
                self.put(&format!(r"\hspace{{{length}}}"));
            }
            Takes::Rule => {
                let raise = self.plain_option()?.map(|text| number::length(&text));
                let raise = raise.transpose()?.map(|raise| format!("[{raise}]"));
                let (width, height) = (self.length()?, self.length()?);
                let raise = raise.unwrap_or_default();
                self.put(&format!(r"\rule{raise}{{{width}}}{{{height}}}"));
            }
            Takes::Colour => {
                if let Some(colour) = self.colour()? {
                    self.put(&format!(r"\color{{{colour}}}"));
                }
            }
            Takes::Coloured => {
                if let Some(colour) = self.colour()? {
                    self.put(&format!(r"\textcolor{{{colour}}}"));
                }
                self.argument()?;
            }
            Takes::Named(count) => {
                for _ in 0..count {
                    self.input.argument()?;
                }
                self.argument()?;
            }
            Takes::Function => self.function()?,
            Takes::Text(style) => {
                self.put(r"\text{");
                self.text(style)?;
                self.put("}");
            }
            Takes::Chemistry => self.chemistry()?,
            Takes::Begin => self.environment()?,
            Takes::Address => {
                let mut letters = Letters::default();
                self.put(r"\text{");
                self.address(&mut letters)?;
                self.close_letters(&mut letters);
                self.put("}");
            }
            Takes::Tag => {
                let starred = self.input.take_if(Token::Sign('*'))?;
                self.put(r"\hspace{2em}\text{");
                self.put(if starred { "" } else { "(" });
                self.text(PLAIN)?;
                self.put(if starred { "}" } else { ")}" });
            }
            Takes::Box | Takes::ColouredBox(_) | Takes::Raised | Takes::Scaled | Takes::Rotated => {
                self.boxed(name, takes, PLAIN)?
            }
        }
        Ok(())
    }

    /// Whether an operator or a relation is next, for `\dots` as amsmath has it.
    fn is_before_operator(&mut self) -> Read<bool> {
        self.input.skip_blanks()?;
        Ok(match self.input.peek()? {
            Some(Token::Sign(c)) => "+-*=<>:".contains(c),
            Some(Token::Command(name)) => list::is_between(name),
            _ => false,
        })
    }

    /// `\name`, one of `letters` in brackets if there is one, and `count`
    /// formulas.
    fn with_letter(&mut self, name: &str, letters: &str, count: usize) -> Read {
        self.put(&format!(r"\{name}"));
        if let Some(letter) = self.plain_option()? {
            if letter.len() != 1 || !letters.contains(&letter) {
                return Err(NotDrawn::Invalid);
            }
            self.put(&format!("[{letter}]"));
        }
        self.arguments(count)
    }

    fn fraction(&mut self) -> Read {
        self.put(r"\genfrac");
        for _ in 0..2 {
            let delimiter = match self.take()? {
                Token::Open => {
                    self.input.skip_blanks()?;
                    match self.take()? {
                        Token::Close => String::new(),
                        token => {
                            let delimiter = delimiter(token)?;
                            if self.take()? != Token::Close {
                                return Err(NotDrawn::Invalid);
                            }
                            delimiter
                        }
                    }
                }
                token => delimiter(token)?,
            };
            self.put(&format!("{{{delimiter}}}"));
        }
        let thickness = self.plain()?;
        let thickness = match thickness.as_str() {
            "" => String::new(),
            thickness => number::length(thickness)?,
        };
        let style = self.plain()?;
        if !matches!(style.as_str(), "" | "0" | "1" | "2" | "3") {
            return Err(NotDrawn::Invalid);
        }
        self.put(&format!("{{{thickness}}}{{{style}}}"));
        self.arguments(2)
    }

    /// `\not`: the sign after it is no group, or it would be no relation.
    fn struck(&mut self, name: &str) -> Read {
        self.put(&format!(r"\{name} "));
        match self.take()? {
            Token::Open => self.group(),
            Token::Sign('^' | '_' | '\'' | '[') => Err(NotDrawn::Invalid),
            Token::Sign(c) => self.sign(c),
            Token::Command(name) if list::command(name) == Some(Takes::Nothing) => {
                self.command(name)
            }
            _ => Err(NotDrawn::Invalid),
        }
    }

    fn left(&mut self) -> Read {
        self.delimiter("left")?;
        loop {
            match self.formula(None)? {
                Stop::Middle => self.delimiter("middle")?,
                Stop::Right => return self.delimiter("right"),
                _ => return Err(NotDrawn::Invalid),
            }
        }
    }

    fn delimiter(&mut self, name: &str) -> Read {
        let delimiter = delimiter(self.take()?)?;
        self.put(&format!(r"\{name}{delimiter}"));
        Ok(())
    }

    /// A length, in braces or not.
    fn length(&mut self) -> Read<String> {
        self.input.skip_blanks()?;
        self.input.take_if(Token::Sign('*'))?;
        self.input.skip_blanks()?;
        if self.input.peek()? == Some(Token::Open) {
            return number::length(&self.plain()?);
        }
        let mut text = String::new();
        while let Some(Token::Sign(c @ ('0'..='9' | '.' | ',' | '+' | '-'))) = self.input.peek()? {
            self.input.take()?;
            text.push(c);
        }
        for _ in 0..2 {
            let Token::Sign(letter) = self.take()? else {
                return Err(NotDrawn::Invalid);
            };
            text.push(letter);
        }
        number::length(&text)
    }

    /// A colour. None when it is no name and no number: then there is none.
    fn colour(&mut self) -> Read<Option<String>> {
        let model = self.plain_option()?;
        let value = self.plain()?;
        let defined = &self.input.defined.colours;
        Ok(colour::read(model.as_deref(), &value, defined))
    }

    /// The name of a function. One that is more than letters is a formula.
    fn function(&mut self) -> Read {
        let starred = self.input.take_if(Token::Sign('*'))?;
        let tokens = self.input.argument()?;
        let name = tokens.iter().map(|token| match token {
            Token::Sign(c) if c.is_ascii_alphanumeric() || *c == '-' => Some(c.to_string()),
            Token::Blank => Some(String::new()),
            Token::Command("," | " ") => Some(r"\,".to_owned()),
            _ => None,
        });
        let name: Option<String> = name.collect();
        let star = if starred { "*" } else { "" };
        if let Some(name) = name.filter(|name| name.contains(|c: char| c.is_alphanumeric())) {
            self.put(&format!(r"\operatorname{star}{{{name}}}"));
            return Ok(());
        }
        self.input.put_back(tokens);
        self.put(r"\mathop{\mathrm");
        self.argument()?;
        self.put(if starred { "}" } else { r"}\nolimits " });
        Ok(())
    }

    /// The end of a row, `\\` being taken. The length after it is a strut in the
    /// row, as deep as the row is and that length more.
    fn row(&mut self) -> Read {
        self.input.take_if(Token::Sign('*'))?;
        if self.input.take_if(Token::Sign('['))? {
            let below = number::em(&self.plain_until(Token::Sign(']'))?)?;
            if below > 0.0 {
                let stretch = self.input.defined.stretch.as_deref();
                let stretch = stretch.and_then(number::read).unwrap_or(1.0);
                let depth = number::written(number::within(ROW_DEPTH * stretch + below)?);
                // Of a class with no space before it, but after a comma.
                self.put(&format!(
                    r"\mathclose{{\rule[-{depth}em]{{0em}}{{{depth}em}}}}"
                ));
            }
        }
        self.put_before_bracket(r"\\ ");
        Ok(())
    }

    /// The rows of a table up to `end`, which is taken. A row has at least
    /// `widest` parts, and a cell that is not empty begins with `style`.
    fn cells(&mut self, end: Stop, mut widest: usize, style: &str) -> Read {
        let (mut rows, mut cells) = (1, 1);
        loop {
            if !style.is_empty() && !self.is_at_stop()? {
                self.put(style);
            }
            let stop = self.formula(None)?;
            // Those of the tables within this one are in `self.cells` by now.
            let all = self.cells + rows * widest;
            if all > MAX_CELLS {
                return Err(NotDrawn::TooLarge);
            }
            match stop {
                stop if stop == end => {
                    self.cells = all;
                    return Ok(());
                }
                Stop::Cell => {
                    cells += 1;
                    widest = widest.max(cells);
                    self.put("& ");
                }
                Stop::Row => {
                    rows += 1;
                    cells = 1;
                    self.row()?;
                }
                Stop::Line(line) => self.put_before_bracket(line),
                Stop::PartOfLine => {
                    let columns = self.plain()?;
                    let (from, to) = columns.split_once('-').ok_or(NotDrawn::Invalid)?;
                    for column in [from, to] {
                        if !matches!(column.parse(), Ok(1..=99_u8)) {
                            return Err(NotDrawn::Invalid);
                        }
                    }
                    self.put(&format!(r"\cline{{{columns}}}"));
                }
                _ => return Err(NotDrawn::Invalid),
            }
        }
    }

    fn environment(&mut self) -> Read {
        let name = self.plain()?;
        let (name, kind) = list::environment(&name).ok_or(NotDrawn::Invalid)?;
        let end = |writer: &mut Self| match writer.plain()? == name {
            true => Ok(()),
            false => Err(NotDrawn::Invalid),
        };
        match kind {
            Environment::Formula => {
                self.put("{");
                if self.formula(None)? != Stop::EndEnvironment {
                    return Err(NotDrawn::Invalid);
                }
                self.put("}");
                return end(self);
            }
            Environment::Small(open, close) => {
                self.put(&format!(r"\left{open}\begin{{smallmatrix}}"));
                self.cells(Stop::EndEnvironment, 1, "")?;
                self.put(&format!(r"\end{{smallmatrix}}\right{close}"));
                return end(self);
            }
            // The library would set them as it does `align`.
            Environment::Equations => {
                self.place()?;
                self.put(r"\begin{array}{rcl}");
                self.cells(Stop::EndEnvironment, 3, r"\displaystyle ")?;
                self.put(r"\end{array}");
                return end(self);
            }
            _ => self.put(&format!(r"\begin{{{name}}}")),
        }
        let mut widest = 1;
        match kind {
            Environment::Pairs => {
                self.place()?;
                let count: u8 = self.plain()?.parse().map_err(|_| NotDrawn::Invalid)?;
                self.put(&format!("{{{count}}}"));
            }
            Environment::Columns => {
                self.place()?;
                widest = self.columns()?;
            }
            Environment::Matrix => {
                let side = self.plain_option()?.unwrap_or("c".to_owned());
                if !matches!(side.as_str(), "l" | "c" | "r") {
                    return Err(NotDrawn::Invalid);
                }
                self.put(&format!("[{side}]"));
            }
            _ => {
                self.place()?;
                self.put_before_bracket("");
            }
        }
        self.cells(Stop::EndEnvironment, widest, "")?;
        self.put(&format!(r"\end{{{name}}}"));
        end(self)
    }

    /// Where a table stands on its line, in brackets if it is told. The library
    /// does not know it, so it is left out.
    fn place(&mut self) -> Read {
        if !self.input.take_if(Token::Sign('['))? {
            return Ok(());
        }
        match self.plain_until(Token::Sign(']'))?.as_str() {
            "t" | "c" | "b" => Ok(()),
            _ => Err(NotDrawn::Invalid),
        }
    }

    /// The columns of a table: how each stands, lines, and signs between them.
    /// Gives how many parts that is in each row.
    fn columns(&mut self) -> Read<usize> {
        if self.take()? != Token::Open {
            return Err(NotDrawn::Invalid);
        }
        self.put("{");
        let from = self.out.len();
        self.columns_up_to_close(false)?;
        let parts = self.out.len() - from;
        self.put("}");
        Ok(parts)
    }

    /// Writes columns up to the brace that closes them, which is taken.
    /// `repeated` are those of a `*{…}{…}`, which may not hold another.
    fn columns_up_to_close(&mut self, repeated: bool) -> Read {
        loop {
            self.within_length()?;
            match self.take()? {
                Token::Close => return Ok(()),
                Token::Sign(column @ ('l' | 'c' | 'r' | '|' | ':')) => self.out.push(column),
                Token::Sign(between @ ('@' | '!')) => {
                    self.out.push(between);
                    self.between()?;
                }
                Token::Sign('*') if !repeated => {
                    let times = self.plain()?.parse().map_err(|_| NotDrawn::Invalid)?;
                    if !(1..=MAX_REPEATED).contains(&times) || self.take()? != Token::Open {
                        return Err(NotDrawn::Invalid);
                    }
                    let from = self.out.len();
                    self.columns_up_to_close(true)?;
                    let columns = self.out.split_off(from);
                    if columns.len() * times > MAX_WRITTEN {
                        return Err(NotDrawn::TooLarge);
                    }
                    self.put(&columns.repeat(times));
                }
                _ => return Err(NotDrawn::Invalid),
            }
        }
    }

    /// What is between two columns. The library makes it anew for each row, so
    /// it is only signs and spaces: a table there would double at each level.
    fn between(&mut self) -> Read {
        if self.take()? != Token::Open {
            return Err(NotDrawn::Invalid);
        }
        self.put("{");
        loop {
            self.within_length()?;
            let token = self.input.take()?.ok_or(NotDrawn::Invalid)?;
            let is_simple = match token {
                Token::Close => break,
                Token::Command(name) => {
                    let takes = list::command(name);
                    name == " " || matches!(takes, Some(Takes::Nothing | Takes::Length))
                }
                Token::Sign(c) => !matches!(c, '^' | '_' | '\'' | '&'),
                token => token == Token::Blank,
            };
            if !is_simple {
                return Err(NotDrawn::Invalid);
            }
            self.token(token)?;
        }
        self.put("}");
        Ok(())
    }

    /// Writes the text that a command is given, without braces round it.
    fn text(&mut self, style: Style) -> Read {
        let mut letters = Letters::of(style);
        match self.take()? {
            Token::Open => self.text_group(&mut letters)?,
            token => self.text_token(token, &mut letters)?,
        }
        self.close_letters(&mut letters);
        Ok(())
    }

    /// The text up to the brace that closes the group it is in, which is taken.
    fn text_group(&mut self, letters: &mut Letters) -> Read {
        let style = letters.wanted;
        self.within_depth(|writer| {
            loop {
                writer.within_length()?;
                match writer.input.take()?.ok_or(NotDrawn::Invalid)? {
                    Token::Close => break Ok(()),
                    token => writer.text_token(token, letters)?,
                }
            }
        })?;
        letters.wanted = style;
        Ok(())
    }

    fn text_token(&mut self, token: Token<'a>, letters: &mut Letters) -> Read {
        match token {
            Token::Open => self.text_group(letters),
            Token::Blank => {
                self.open_letters(letters);
                self.blank();
                Ok(())
            }
            Token::Sign('$') => {
                self.put(r"\ensuremath{");
                self.closed(Some('$'))?;
                self.put("}");
                Ok(())
            }
            Token::Sign(c) => {
                self.open_letters(letters);
                self.text_sign(c)
            }
            Token::Command(name) => self.text_command(name, letters),
            Token::Close | Token::Address(_) | Token::Argument(_) => Err(NotDrawn::Invalid),
        }
    }

    fn text_sign(&mut self, sign: char) -> Read {
        match sign {
            '#' | '$' | '&' => return Err(NotDrawn::Invalid),
            '_' => self.put(r"\_{}"),
            '^' => self.put(r"\textasciicircum{}"),
            sign => self.out.push(sign),
        }
        Ok(())
    }

    fn text_command(&mut self, name: &'a str, letters: &mut Letters) -> Read {
        let is_one_of = |names: &str| names.split_whitespace().any(|other| other == name);
        let sign = match name {
            "{" => "textbraceleft",
            "}" => "textbraceright",
            "$" => "textdollar",
            "%" | "#" | "&" | "_" | " " | "," | ";" | ":" | "!" => name,
            _ if is_one_of(list::TEXT_SIGNS) => name,
            "(" => {
                self.put(r"\ensuremath{");
                if self.formula(None)? != Stop::Parenthesis {
                    return Err(NotDrawn::Invalid);
                }
                self.put("}");
                return Ok(());
            }
            _ if is_one_of(list::TEXT_ACCENTS) => return self.accent(name, letters),
            _ => "",
        };
        if !sign.is_empty() {
            self.open_letters(letters);
            self.put(&format!(r"\{sign}{{}}"));
            return Ok(());
        }
        let was = letters.wanted;
        match (list::command(name).ok_or(NotDrawn::Invalid)?, name) {
            // For the rest of the group.
            (_, "bf") => letters.wanted.bold = true,
            (_, "it") => letters.wanted.italic = true,
            (_, "tt") => letters.wanted.mono = true,
            (_, "rm" | "sf") => {}
            (Takes::LeftOut, _) => {}
            (Takes::Text(style), _) => {
                letters.wanted = Style {
                    bold: was.bold || style.bold,
                    italic: was.italic || style.italic,
                    mono: was.mono || style.mono,
                };
                match self.take()? {
                    Token::Open => self.text_group(letters)?,
                    token => self.within_depth(|writer| writer.text_token(token, letters))?,
                }
                letters.wanted = was;
            }
            (Takes::Address, _) => self.address(letters)?,
            (Takes::Named(1), "href") => {
                self.input.argument()?;
                match self.take()? {
                    Token::Open => self.text_group(letters)?,
                    _ => return Err(NotDrawn::Invalid),
                }
            }
            (takes @ (Takes::Colour | Takes::Coloured), _) => {
                let colour = self.colour()?;
                if takes == Takes::Coloured && self.take()? != Token::Open {
                    return Err(NotDrawn::Invalid);
                }
                self.coloured(takes, colour, letters)?;
            }
            (Takes::Named(0), _) => {
                self.put(r"\ensuremath{");
                match self.take()? {
                    Token::Open => self.closed(None)?,
                    token => self.within_depth(|writer| writer.token(token))?,
                }
                self.put("}");
            }
            (Takes::Length | Takes::Chemistry, _) => {
                self.put(r"\ensuremath{");
                self.command(name)?;
                self.put("}");
            }
            (
                takes @ (Takes::Box
                | Takes::ColouredBox(_)
                | Takes::Raised
                | Takes::Scaled
                | Takes::Rotated),
                _,
            ) => {
                self.put(r"\ensuremath{");
                self.within_depth(|writer| writer.boxed(name, takes, was))?;
                self.put("}");
            }
            _ => return Err(NotDrawn::Invalid),
        }
        Ok(())
    }

    /// The rest of a group in a colour. Within a formula, so that the library
    /// does not write the style of the letters round it again.
    fn coloured(&mut self, takes: Takes, colour: Option<String>, letters: &mut Letters) -> Read {
        let mut within = Letters::of(letters.wanted);
        if let Some(colour) = &colour {
            self.put(&format!(r"\ensuremath{{\textcolor{{{colour}}}{{\text{{"));
        } else {
            self.close_letters(letters);
        }
        self.text_group(&mut within)?;
        self.close_letters(&mut within);
        if colour.is_some() {
            self.put("}}}");
        }
        // The brace that ended it is that of the group round it.
        if takes == Takes::Colour {
            self.input.put_back_close();
        }
        Ok(())
    }

    /// A letter with an accent.
    fn accent(&mut self, name: &str, letters: &mut Letters) -> Read {
        let letter = match self.take()? {
            Token::Open => {
                let letter = self.take()?;
                if self.take()? != Token::Close {
                    return Err(NotDrawn::Invalid);
                }
                letter
            }
            token => token,
        };
        let letter = match letter {
            Token::Sign(c) if c.is_ascii_alphabetic() => c,
            Token::Command("i") => 'i',
            Token::Command("j") => 'j',
            _ => return Err(NotDrawn::Invalid),
        };
        self.open_letters(letters);
        self.put(&format!(r"\{name}{{{letter}}}"));
        Ok(())
    }

    /// An address, as text in letters of one width.
    fn address(&mut self, letters: &mut Letters) -> Read {
        let Some(Token::Address(address)) = self.input.take()? else {
            return Err(NotDrawn::Invalid);
        };
        let was = std::mem::replace(&mut letters.wanted, MONO);
        if !address.is_empty() {
            self.open_letters(letters);
        }
        for c in address.chars() {
            self.within_length()?;
            match c {
                '\\' => {}
                '{' => self.put(r"\textbraceleft{}"),
                '}' => self.put(r"\textbraceright{}"),
                '$' => self.put(r"\textdollar{}"),
                '#' | '%' | '&' => self.put(&format!(r"\{c}{{}}")),
                '~' => self.put(r"\textasciitilde{}"),
                c if c.is_whitespace() => self.blank(),
                c => self.text_sign(c)?,
            }
        }
        letters.wanted = was;
        Ok(())
    }

    /// A text in a box, with what the command `name` is given before it.
    fn boxed(&mut self, name: &str, takes: Takes, style: Style) -> Read {
        let number = |text: &str| {
            let number = number::read(text).filter(|n| n.abs() <= 1000.0);
            number.map(number::written).ok_or(NotDrawn::Invalid)
        };
        let mut before = format!(r"\{name}");
        match takes {
            Takes::ColouredBox(count) => {
                let mut colours = (0..count)
                    .map(|_| self.colour())
                    .collect::<Read<Vec<_>>>()?;
                // Its text is the ink too, and would not be seen on it.
                let ground = colours.last_mut().and_then(Option::as_mut);
                if let Some(ground) = ground.filter(|ground| *ground == colour::INK) {
                    *ground = NO_GROUND.to_owned();
                }
                // A box without a colour is only its text.
                let colours: Option<Vec<_>> = colours.into_iter().collect();
                before = colours.map_or(r"\text".to_owned(), |colours| {
                    format!("{before}{{{}}}", colours.join("}{"))
                });
            }
            Takes::Raised => before += &format!("{{{}}}", self.length()?),
            Takes::Scaled => {
                before += &format!("{{{}}}", number(&self.plain()?)?);
                if let Some(high) = self.plain_option()? {
                    before += &format!("[{}]", number(&high)?);
                }
            }
            Takes::Rotated => {
                if let Some(option) = self.plain_option()? {
                    let origin = option.strip_prefix("origin=").ok_or(NotDrawn::Invalid)?;
                    if origin.is_empty() || !origin.chars().all(|c| "lrctbB".contains(c)) {
                        return Err(NotDrawn::Invalid);
                    }
                    before += &format!("[{option}]");
                }
                before += &format!("{{{}}}", number(&self.plain()?)?);
            }
            _ => {}
        }
        self.put(&before);
        self.put("{");
        self.text(style)?;
        self.put("}");
        Ok(())
    }

    /// Opens the style that is wanted for the letters that follow.
    fn open_letters(&mut self, letters: &mut Letters) {
        if letters.open == letters.wanted {
            return;
        }
        self.close_letters(letters);
        letters.open = letters.wanted;
        for command in letters.open.commands() {
            self.put(&format!(r"\{command}{{"));
        }
    }

    fn close_letters(&mut self, letters: &mut Letters) {
        for _ in letters.open.commands() {
            self.put("}");
        }
        letters.open = PLAIN;
    }

    /// `\ce{…}`, whose braces, letters and signs are read by rules of its own.
    fn chemistry(&mut self) -> Read {
        if self.take()? != Token::Open {
            return Err(NotDrawn::Invalid);
        }
        self.put(r"\ce{");
        self.chemistry_group(0)?;
        self.put("}");
        Ok(())
    }

    /// Up to the brace that closes the group, which is taken. A macro is none
    /// here, but may have brought all of it.
    fn chemistry_group(&mut self, depth: usize) -> Read {
        if depth > MAX_CHEMISTRY {
            return Err(NotDrawn::Invalid);
        }
        loop {
            self.within_length()?;
            match self.input.take_unexpanded().ok_or(NotDrawn::Invalid)? {
                Token::Close => return Ok(()),
                Token::Open => {
                    self.put("{");
                    self.chemistry_group(depth + 1)?;
                    self.put("}");
                }
                Token::Blank => self.blank(),
                Token::Sign(c) if c.is_ascii_alphanumeric() || "+-=#()[].,;:/*^_<>".contains(c) => {
                    self.out.push(c);
                }
                Token::Command(name) => self.chemistry_command(name, depth)?,
                _ => return Err(NotDrawn::Invalid),
            }
        }
    }

    fn chemistry_command(&mut self, name: &str, depth: usize) -> Read {
        match name {
            "bond" => {
                let bond = self.plain()?;
                if !list::BONDS.contains(&bond.as_str()) {
                    return Err(NotDrawn::Invalid);
                }
                self.put(&format!(r"\bond{{{bond}}}"));
            }
            "frac" => {
                self.put(r"\frac");
                for _ in 0..2 {
                    if self.input.take_unexpanded() != Some(Token::Open) {
                        return Err(NotDrawn::Invalid);
                    }
                    self.put("{");
                    self.chemistry_group(depth + 1)?;
                    self.put("}");
                }
            }
            "text" => {
                let text = self.plain()?;
                let right = |c: char| c.is_ascii_alphanumeric() || " .,-+()/".contains(c);
                if !text.chars().all(right) {
                    return Err(NotDrawn::Invalid);
                }
                self.put(&format!(r"\text{{{text}}}"));
            }
            name if list::CHEMISTRY.split_whitespace().any(|n| n == name) => {
                self.put(&format!(r"\{name}{{}}"));
                // The braces that part it from a letter, as they are written
                // here too.
                let mut taken = |token| self.input.take_unexpanded_if(token);
                if taken(Token::Open) && !taken(Token::Close) {
                    return Err(NotDrawn::Invalid);
                }
            }
            _ => return Err(NotDrawn::Invalid),
        }
        Ok(())
    }
}

/// The style of the letters of a text: the one they should have, and the one
/// whose commands are open in what is written.
#[derive(Default)]
struct Letters {
    wanted: Style,
    open: Style,
}

impl Letters {
    fn of(wanted: Style) -> Letters {
        Letters {
            wanted,
            ..Letters::default()
        }
    }
}

impl Style {
    /// The commands of this style, the outermost first.
    fn commands(self) -> impl Iterator<Item = &'static str> {
        let all = [
            (self.bold, "textbf"),
            (self.italic, "textit"),
            (self.mono, "texttt"),
        ];
        all.into_iter()
            .filter_map(|(is, command)| is.then_some(command))
    }
}

/// A delimiter as it is written after `\left`.
fn delimiter(token: Token) -> Read<String> {
    let name = match token {
        Token::Sign(c) if list::DELIMITERS.contains(c) => return Ok(c.to_string()),
        Token::Command("{") => "lbrace",
        Token::Command("}") => "rbrace",
        Token::Command("|") => "Vert",
        Token::Command(name) => name,
        _ => return Err(NotDrawn::Invalid),
    };
    if !list::DELIMITER_COMMANDS.contains(&name) {
        return Err(NotDrawn::Invalid);
    }
    Ok(format!(r"\{name} "))
}

#[cfg(test)]
#[path = "tex/tests.rs"]
mod tests;

#[cfg(test)]
pub(super) use tests::{Argument, samples, samples_within};
