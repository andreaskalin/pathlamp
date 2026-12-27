// Markdown with formulas, prices and shell variables in it, made at random,
// for the tests of formulas (markdown 6, formulas-in-the-model). No crate has
// this file as part of it: a test takes it in with `#[path]`.
//
// [`documents`] gives three things of the same length, byte for byte:
//
// * `md`, the markdown;
// * `plain`, the same markdown as a parser reads it that knows no formulas,
//   with nothing left in a formula that such a parser takes for markdown:
//   every dollar sign is a `%`, which is punctuation as well and means
//   nothing, and what is markup within a formula is a capital letter that is
//   written nowhere else ([`MARKUP`]); one stands in the language `math` of a
//   fence too. So markdown within a formula is told
//   apart by where it was written, not by what came of it. [`restored`] puts
//   back the characters in what came of `plain`;
// * `formulas`, where each formula is, in order, and its TeX.
//
// Where a formula may stand is the rule's own: a dollar sign that opens one
// takes the first dollar sign after it that is not escaped, and that is no
// closing one after a space or before a narrow letter, a digit, `{` or `(`.
// So each formula here has a space before it, or starts with such a letter or
// digit: no price before it can take its dollar sign.

#![allow(dead_code)]

use proptest::prelude::*;
use std::ops::Range;

/// What is markup within a formula, and the capital that stands for it.
/// No other text that is made here has these capitals.
pub const MARKUP: [(char, char); 13] = [
    ('*', 'D'),
    ('_', 'F'),
    ('`', 'G'),
    ('\\', 'I'),
    ('[', 'J'),
    (']', 'K'),
    ('<', 'L'),
    ('>', 'Y'),
    ('&', 'Q'),
    ('!', 'R'),
    ('~', 'V'),
    ('@', 'W'),
    ('#', 'X'),
];

/// Stands for a dollar sign.
const DOLLAR: char = '%';

/// Stands for the language `math`.
const LANGUAGE: &str = "mZth";

/// What is written, for a text that comes of `plain`.
pub fn restored(text: &str) -> String {
    text.chars()
        .map(|c| match MARKUP.iter().find(|(_, capital)| *capital == c) {
            Some((markup, _)) => *markup,
            None if c == DOLLAR => '$',
            None if c == 'Z' => 'a',
            None => c,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// `$…$`, `` $`…`$ ``, or `$$…$$` with something beside it in its
    /// paragraph.
    Inline,
    /// `$$…$$` alone in its paragraph.
    Alone,
    /// A fence of the language `math`.
    Fenced,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formula {
    pub form: Form,
    /// Its bytes, marks included.
    pub source: Range<usize>,
    pub tex: String,
}

#[derive(Debug, Clone, Default)]
pub struct Written {
    pub md: String,
    pub plain: String,
    pub formulas: Vec<Formula>,
}

/// TeX without a mark of markdown in it, on one line.
const TEX: [&str; 7] = ["x", "x^2", "a + b", "1", "f(日)", "e\u{301} = {y}", "k-1"];

/// TeX that a parser without formulas finds markdown in.
const MARKED_TEX: [&str; 17] = [
    "a_1 + b_1",
    "x*y*z",
    "a \\_ b",
    "x\\$5",
    "x\\\\ y",
    "a<b>c",
    "x &amp; y",
    "x &= y",
    "a ~~b~~",
    "f[a](b)",
    "x]0,1[",
    "n!![a](b)",
    "x`y",
    "a@b.co",
    "x\\_",
    "l&#35;",
    "g'",
];

/// No formula, and nothing a formula could end with.
const MONEY: [&str; 24] = [
    "$5",
    "$1,000",
    "$3.50,",
    "US$5",
    "$HOME",
    "$HOME/bin:$PATH",
    "$A$B",
    "$A$B$A",
    "$",
    "a$b",
    "\\$x\\$",
    "\\$5",
    "&#36;x&#36;",
    "$*x*",
    "kill $$",
    "\"$\"",
    "\"$@\"",
    "($)",
    "{$}",
    "($/kg)",
    "${HOME}/bin:${PATH}",
    "$(id)-$(date)",
    "${A}",
    "\"$(ls $HOME)\"",
];

/// Ordinary markdown, some of it with dollar signs that are none of ours.
const ORDINARY: [&str; 20] = [
    "word",
    "日本",
    "e\u{301}te",
    "b,",
    "*em*",
    "_em $5_",
    "**strong**",
    "~~old~~",
    "`code`",
    "`$x$`",
    "``a ` $x$``",
    "[text](u)",
    "[text $5](u$x$ \"t $y$\")",
    "![alt](i$x$)",
    "<http://a.b/$x$>",
    "http://a.b/$x$",
    "c <b t=\"$x$\">d</b>",
    "\\* \\\\",
    "[ref][r]",
    "[^n]",
];

/// What is around a formula, before and after it.
const AROUND: [(&str, &str); 13] = [
    ("", ""),
    ("", ""),
    ("", ","),
    ("(", ")"),
    ("*", "*"),
    ("**a ", "**"),
    ("~~", "~~"),
    ("[", "](u)"),
    ("*b **", "** c*"),
    ("-", "."),
    ("变量", "是"),
    ("값", "는 *b*"),
    ("か\u{3099}", "１"),
];

#[derive(Debug, Clone)]
enum Piece {
    Text(&'static str),
    Formula {
        tex: Vec<&'static str>,
        marks: Marks,
        around: (&'static str, &'static str),
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marks {
    One,
    Two,
    Code,
}

/// What a [`Line`] is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Lines of a paragraph.
    Paragraph,
    /// The one line of a heading.
    Heading,
    /// A cell of a table, which has one line and no bar that is not escaped.
    Cell,
}

/// Pieces, and whether a line ends before each.
type Line = Vec<(Piece, bool)>;

#[derive(Debug, Clone)]
enum Part {
    Paragraph(Line),
    Heading(Line),
    List(Vec<Line>),
    Task(Line),
    Quote(Line, Box<Part>),
    Alert(Line),
    Table(Vec<Vec<Line>>),
    /// `$$…$$` alone, its lines, and whether the marks have lines of their own.
    Alone(Vec<&'static str>, bool),
    /// The same on lines of its own right under a line of text, and right
    /// above one or not.
    Under(Vec<&'static str>, bool),
    /// A `math` fence.
    Fenced(Vec<&'static str>),
    /// What holds no formula, whatever is written in it.
    Other(&'static str),
}

const OTHER: [&str; 5] = [
    "```sh\necho $A$ $x$\n```",
    "<div>\n$x$\n</div>",
    "[z]: /u$x$ \"t $y$\"",
    "***",
    "```\n$$x$$\n```",
];

fn one_of(of: &'static [&'static str]) -> impl Strategy<Value = &'static str> {
    prop::sample::select(of)
}

fn tex() -> impl Strategy<Value = &'static str> {
    prop_oneof![one_of(&TEX), one_of(&MARKED_TEX)]
}

fn piece() -> impl Strategy<Value = Piece> {
    let marks = prop::sample::select(&[Marks::One, Marks::One, Marks::Two, Marks::Code][..]);
    let formula = (
        prop::collection::vec(tex(), 1..3),
        marks,
        prop::sample::select(&AROUND[..]),
    )
        .prop_map(|(tex, marks, around)| Piece::Formula { tex, marks, around });
    prop_oneof![
        2 => one_of(&MONEY).prop_map(Piece::Text),
        2 => one_of(&ORDINARY).prop_map(Piece::Text),
        3 => formula,
    ]
}

fn line() -> impl Strategy<Value = Line> {
    prop::collection::vec((piece(), prop::bool::weighted(0.2)), 1..7)
}

fn part() -> impl Strategy<Value = Part> {
    let lines = || prop::collection::vec(tex(), 1..3);
    let leaf = prop_oneof![
        4 => line().prop_map(Part::Paragraph),
        1 => line().prop_map(Part::Heading),
        2 => (lines(), any::<bool>()).prop_map(|(tex, own)| Part::Alone(tex, own)),
        1 => (lines(), any::<bool>()).prop_map(|(tex, above)| Part::Under(tex, above)),
        1 => lines().prop_map(Part::Fenced),
        1 => one_of(&OTHER).prop_map(Part::Other),
        1 => line().prop_map(Part::Alert),
        2 => prop::collection::vec(prop::collection::vec(line(), 2), 2..4).prop_map(Part::Table),
    ];
    leaf.prop_recursive(2, 8, 2, |inner| {
        prop_oneof![
            prop::collection::vec(line(), 1..3).prop_map(Part::List),
            line().prop_map(Part::Task),
            (line(), inner).prop_map(|(line, part)| Part::Quote(line, Box::new(part))),
        ]
    })
}

/// Documents with formulas of all forms in all places, among prices and
/// shell variables, in ordinary markdown, with one kind of line ending.
pub fn documents() -> impl Strategy<Value = Written> {
    let parts = prop::collection::vec(part(), 1..5);
    (parts, any::<bool>()).prop_map(|(parts, crlf)| {
        let mut out = Writer {
            end: if crlf { "\r\n" } else { "\n" },
            ..Writer::default()
        };
        for part in &parts {
            out.part(part);
            out.blank();
        }
        out.ordinary("[r]: /r$x$\n\n[^n]: note $5");
        out.new_line();
        out.written
    })
}

#[derive(Default)]
struct Writer {
    written: Written,
    end: &'static str,
    /// What the containers put before each line but their first.
    prefix: String,
}

impl Writer {
    /// `text` as it is, its line endings the document's, with the prefix.
    fn ordinary(&mut self, text: &str) {
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                self.new_line();
            }
            self.written.md.push_str(line);
            self.written.plain.push_str(&line.replace('$', "%"));
        }
    }

    fn new_line(&mut self) {
        for text in [&mut self.written.md, &mut self.written.plain] {
            text.push_str(self.end);
            text.push_str(&self.prefix);
        }
    }

    /// An empty line, and the start of the next.
    fn blank(&mut self) {
        self.new_line();
        self.new_line();
    }

    /// Text within a formula: of what is markup only capitals are plain. An
    /// escaped bar is one in a table's cell whatever is around it.
    fn within(&mut self, text: &str) {
        if let Some((before, after)) = text.split_once("\\|") {
            self.within(before);
            self.ordinary("\\|");
            return self.within(after);
        }
        self.written.md.push_str(text);
        let capital = |c| match MARKUP.iter().find(|(markup, _)| *markup == c) {
            Some((_, capital)) => *capital,
            None if c == '$' => DOLLAR,
            None => c,
        };
        self.written.plain.extend(text.chars().map(capital));
    }

    /// The lines `tex` between `open` and `close`, whose TeX is `tex` joined
    /// by line endings.
    fn formula(&mut self, form: Form, open: &str, tex: &[&str], close: &str, own_lines: bool) {
        let start = self.written.md.len();
        self.within(open);
        for (i, line) in tex.iter().enumerate() {
            if i > 0 || own_lines {
                self.new_line();
            }
            self.within(line);
        }
        if own_lines {
            self.new_line();
        }
        self.within(close);
        self.written.formulas.push(Formula {
            form,
            source: start..self.written.md.len(),
            tex: tex.join("\n"),
        });
    }

    /// The pieces of `line`.
    fn line(&mut self, line: &Line, place: Place) {
        // A display formula alone would be a block.
        if let [(Piece::Formula { marks, .. }, _)] = &line[..]
            && *marks == Marks::Two
        {
            self.ordinary("so ");
        }
        for (i, (piece, breaks)) in line.iter().enumerate() {
            match (i, breaks) {
                (0, _) => {}
                (_, true) if place == Place::Paragraph => self.new_line(),
                _ => self.ordinary(" "),
            }
            match piece {
                Piece::Text(text) => self.ordinary(text),
                Piece::Formula { tex, marks, around } => {
                    self.inline(tex, *marks, *around, place);
                }
            }
        }
    }

    fn inline(&mut self, tex: &[&str], marks: Marks, around: (&str, &str), place: Place) {
        // At the start of a line this would be a list.
        let starts_line = self.written.md.ends_with(['\n', ' ']);
        let before = match around.0 {
            "-" if starts_line => "a-",
            before => before,
        };
        self.ordinary(before);
        let after_space = before.is_empty() || before.ends_with(' ');
        // After a space nothing before can take the opening dollar sign for
        // its closing one; else a letter must follow it.
        let (open, close) = match marks {
            _ if !after_space => ("$", "$"),
            Marks::One => ("$", "$"),
            Marks::Two => ("$$", "$$"),
            Marks::Code => ("$`", "`$"),
        };
        let lines = if place == Place::Paragraph {
            tex.len()
        } else {
            1
        };
        let mut tex = tex[..lines].to_vec();
        let bar = "a\\|b";
        if place == Place::Cell && tex[0] == "k-1" {
            tex[0] = bar;
        }
        if open == "$`" {
            for tex in tex.iter_mut().filter(|tex| tex.contains('`')) {
                *tex = "x";
            }
        }
        self.formula(Form::Inline, open, &tex, close, false);
        if tex[0] == bar {
            self.written.formulas.last_mut().unwrap().tex = "a|b".into();
        }
        self.ordinary(around.1);
    }

    fn part(&mut self, part: &Part) {
        match part {
            Part::Paragraph(line) => self.line(line, Place::Paragraph),
            Part::Heading(line) => {
                self.ordinary("## ");
                self.line(line, Place::Heading);
            }
            Part::List(items) => {
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        self.new_line();
                    }
                    self.item("- ", item);
                }
            }
            Part::Task(line) => self.item("- [x] ", line),
            Part::Quote(line, part) => {
                self.ordinary("> ");
                self.contained("> ", |out| {
                    out.line(line, Place::Paragraph);
                    out.blank();
                    out.part(part);
                });
            }
            Part::Alert(line) => {
                self.ordinary("> [!NOTE]");
                self.contained("> ", |out| {
                    out.new_line();
                    out.line(line, Place::Paragraph);
                });
            }
            Part::Table(rows) => {
                for (i, row) in rows.iter().enumerate() {
                    if i > 0 {
                        self.new_line();
                    }
                    if i == 1 {
                        self.ordinary("| --- | --- |");
                        self.new_line();
                    }
                    for cell in row {
                        self.ordinary("| ");
                        self.line(cell, Place::Cell);
                        self.ordinary(" ");
                    }
                    self.ordinary("|");
                }
            }
            Part::Alone(tex, own) => self.formula(Form::Alone, "$$", tex, "$$", *own),
            Part::Under(tex, above) => {
                self.ordinary("costs $5\n");
                self.formula(Form::Inline, "$$", tex, "$$", true);
                if *above {
                    self.ordinary("\nor $6");
                }
            }
            Part::Fenced(tex) => {
                let start = self.written.md.len();
                self.written.md.push_str("```math");
                self.written.plain.push_str(&format!("```{LANGUAGE}"));
                for line in tex {
                    self.new_line();
                    self.ordinary(line);
                }
                self.new_line();
                self.ordinary("```");
                self.written.formulas.push(Formula {
                    form: Form::Fenced,
                    source: start..self.written.md.len(),
                    tex: tex.join("\n"),
                });
            }
            Part::Other(text) => self.ordinary(text),
        }
    }

    fn item(&mut self, marker: &str, line: &Line) {
        self.ordinary(marker);
        self.contained("  ", |out| out.line(line, Place::Paragraph));
    }

    fn contained(&mut self, prefix: &str, write: impl FnOnce(&mut Self)) {
        let outer = self.prefix.len();
        self.prefix.push_str(prefix);
        write(self);
        self.prefix.truncate(outer);
    }
}
