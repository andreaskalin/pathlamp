//! TeX as commands, signs and groups, and the macros of its author.

use std::collections::{BTreeMap, BTreeSet};

use super::{colour, list, number};
use crate::NotDrawn;

/// What TeX is read as. A comment is nothing, and any number of blanks is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Token<'a> {
    /// A command, by its name: letters, or one other character.
    Command(&'a str),
    Sign(char),
    Blank,
    Open,
    Close,
    /// The address of a link with its braces, in which `%` and `#` are signs.
    Address(&'a str),
    /// The argument of the macro whose body this is in, counted from 0.
    Argument(usize),
}

/// The most tokens that may be put in place of macros, all in all.
const MAX_EXPANDED: usize = 200_000;

/// The commands that define.
const DEFINITIONS: [&str; 9] = [
    "DeclareMathOperator",
    "def",
    "definecolor",
    "gdef",
    "global",
    "let",
    "newcommand",
    "providecommand",
    "renewcommand",
];

pub(super) fn tokens(tex: &str) -> Result<Vec<Token<'_>>, NotDrawn> {
    let mut tokens = Vec::new();
    let mut rest = tex;
    while let Some(first) = rest.chars().next() {
        rest = &rest[first.len_utf8()..];
        let token = match first {
            '\\' => {
                let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
                let length = match rest.chars().next() {
                    _ if letters > 0 => letters,
                    Some(c) => c.len_utf8(),
                    None => return Err(NotDrawn::Invalid),
                };
                let (name, after) = rest.split_at(length);
                rest = after;
                let blank = name.trim().is_empty();
                if letters > 0 || blank {
                    rest = rest.trim_start();
                }
                tokens.push(Token::Command(if blank { " " } else { name }));
                if !matches!(name, "url" | "href") || !rest.starts_with('{') {
                    continue;
                }
                let end = closing_brace(rest).ok_or(NotDrawn::Invalid)?;
                let address = &rest[1..end];
                rest = &rest[end + 1..];
                Token::Address(address)
            }
            '%' => {
                rest = rest.split_once('\n').map_or("", |(_, next)| next);
                rest = rest.trim_start_matches([' ', '\t']);
                continue;
            }
            '{' => Token::Open,
            '}' => Token::Close,
            c if c.is_whitespace() => {
                rest = rest.trim_start();
                Token::Blank
            }
            // The library marks its text with characters of private use.
            c if c.is_control() || matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..) => {
                return Err(NotDrawn::Invalid);
            }
            c => Token::Sign(c),
        };
        tokens.push(token);
    }
    Ok(tokens)
}

/// Where the brace is that closes the one `text` begins with.
pub(super) fn closing_brace(text: &str) -> Option<usize> {
    let (mut depth, mut escaped) = (0, false);
    text.bytes().position(|byte| {
        match byte {
            _ if escaped => {}
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        escaped = byte == b'\\' && !escaped;
        depth == 0
    })
}

/// Tokens that are taken from the front.
struct Source<'a> {
    /// The last is the first.
    reversed: Vec<Token<'a>>,
}

impl<'a> Source<'a> {
    fn of(mut tokens: Vec<Token<'a>>) -> Source<'a> {
        tokens.reverse();
        Source { reversed: tokens }
    }

    fn peek(&self) -> Option<Token<'a>> {
        self.reversed.last().copied()
    }

    fn take(&mut self) -> Option<Token<'a>> {
        self.reversed.pop()
    }

    fn put_back(&mut self, tokens: impl DoubleEndedIterator<Item = Token<'a>>) {
        self.reversed.extend(tokens.rev());
    }

    /// Takes the next token if it is `token`.
    fn take_if(&mut self, token: Token) -> bool {
        self.reversed.pop_if(|next| *next == token).is_some()
    }

    fn skip_blanks(&mut self) {
        while self.take_if(Token::Blank) {}
    }

    /// What a macro is given: the tokens of a group, or one.
    fn argument(&mut self) -> Result<Vec<Token<'a>>, NotDrawn> {
        self.skip_blanks();
        match self.take() {
            Some(Token::Open) => self.until(Token::Close),
            Some(Token::Close) | None => Err(NotDrawn::Invalid),
            Some(token) => Ok(vec![token]),
        }
    }

    /// What is between brackets, if there is a bracket.
    fn option(&mut self) -> Result<Option<Vec<Token<'a>>>, NotDrawn> {
        self.skip_blanks();
        let some = self.take_if(Token::Sign('['));
        some.then(|| self.until(Token::Sign(']'))).transpose()
    }

    /// The tokens up to `end` outside groups, which is taken as well.
    fn until(&mut self, end: Token) -> Result<Vec<Token<'a>>, NotDrawn> {
        let mut within = Vec::new();
        let mut depth = 0;
        while let Some(token) = self.take() {
            match token {
                token if depth == 0 && token == end => return Ok(within),
                Token::Open => depth += 1,
                Token::Close if depth == 0 => break,
                Token::Close => depth -= 1,
                _ => {}
            }
            within.push(token);
        }
        Err(NotDrawn::Invalid)
    }
}

struct Macro<'a> {
    arguments: usize,
    /// What the first argument is when it is not given in brackets.
    default: Option<Vec<Token<'a>>>,
    body: Vec<Token<'a>>,
    built_in: bool,
}

/// What the author of a formula defines in it.
#[derive(Default)]
pub(super) struct Definitions<'a> {
    macros: BTreeMap<&'a str, Macro<'a>>,
    /// The colours, as `#rrggbb`.
    pub(super) colours: BTreeMap<String, String>,
    /// How high the rows of a table are, a number.
    pub(super) stretch: Option<String>,
}

impl<'a> Definitions<'a> {
    /// Takes the definition by the command `how` from `source`. `met` are the
    /// commands before it.
    fn add(
        &mut self,
        how: &str,
        source: &mut Source<'a>,
        met: &BTreeSet<&str>,
    ) -> Result<(), NotDrawn> {
        if how == "definecolor" {
            let [name, model, value] = [(); 3].map(|()| source.argument().and_then(|t| plain(&t)));
            let value = colour::numbers(&model?, &value?).ok_or(NotDrawn::Invalid)?;
            self.colours.insert(name?, value);
            return Ok(());
        }
        source.skip_blanks();
        let how = match how {
            "gdef" => "def",
            // All definitions are global here.
            "global" => match source.take() {
                Some(Token::Command("def" | "gdef")) => "def",
                Some(Token::Command("let")) => "let",
                _ => return Err(NotDrawn::Invalid),
            },
            how => how,
        };
        if how == "let" {
            let (name, body) = same(source)?;
            return self.insert(name, 0, None, vec![body], met);
        }
        let starred = how != "def" && source.take_if(Token::Sign('*'));
        let name = source.argument()?;
        let mut name = name.iter().filter(|token| **token != Token::Blank);
        let (Some(Token::Command(name)), None) = (name.next(), name.next()) else {
            return Err(NotDrawn::Invalid);
        };
        let (mut arguments, mut default) = (0, None);
        match how {
            "def" => arguments = numbered(source)?,
            "DeclareMathOperator" => {}
            _ => {
                if let Some(count) = source.option()? {
                    arguments = plain(&count)?.parse().map_err(|_| NotDrawn::Invalid)?;
                    default = source.option()?;
                }
            }
        }
        if arguments > 9 || (default.is_some() && arguments == 0) {
            return Err(NotDrawn::Invalid);
        }
        let mut body = with_arguments(&source.argument()?, arguments);
        if how == "DeclareMathOperator" {
            let star = starred.then_some(Token::Sign('*'));
            let before = [Token::Command("operatorname")].into_iter().chain(star);
            let group = [Token::Open].into_iter().chain(body).chain([Token::Close]);
            body = before.chain(group).collect();
        }
        if *name == "arraystretch" {
            let stretch = number::read(&plain(&body)?).filter(|n| (0.1..=10.0).contains(n));
            self.stretch = Some(number::written(stretch.ok_or(NotDrawn::Invalid)?));
            return Ok(());
        }
        let is_known = self.macros.contains_key(name) || list::command(name).is_some();
        if how == "providecommand" && is_known {
            return Ok(());
        }
        self.insert(name, arguments, default, body, met)
    }

    /// Adds a macro that is defined once, before its use.
    fn insert(
        &mut self,
        name: &'a str,
        arguments: usize,
        default: Option<Vec<Token<'a>>>,
        body: Vec<Token<'a>>,
        met: &BTreeSet<&str>,
    ) -> Result<(), NotDrawn> {
        let known = self.macros.get(name);
        if !name.starts_with(|c: char| c.is_ascii_alphabetic())
            || body.iter().any(is_definition)
            || met.contains(name)
            || known.is_some_and(|known| !known.built_in)
        {
            return Err(NotDrawn::Invalid);
        }
        let new = Macro {
            arguments,
            default,
            body,
            built_in: false,
        };
        self.macros.insert(name, new);
        Ok(())
    }

    /// Whether a macro comes back to itself.
    fn is_endless(&self) -> bool {
        let mut done = BTreeSet::new();
        self.macros
            .keys()
            .any(|name| self.returns(name, &mut Vec::new(), &mut done))
    }

    /// Whether the macro `name`, which those in `within` use, comes to one of
    /// them or to itself.
    fn returns(
        &self,
        name: &'a str,
        within: &mut Vec<&'a str>,
        done: &mut BTreeSet<&'a str>,
    ) -> bool {
        let Some(found) = self.macros.get(name) else {
            return false;
        };
        if within.contains(&name) {
            return true;
        }
        if done.contains(name) {
            return false;
        }
        within.push(name);
        let used = found.body.iter().chain(found.default.iter().flatten());
        for token in used {
            if let Token::Command(used) = token
                && self.returns(used, within, done)
            {
                return true;
            }
        }
        within.pop();
        done.insert(name);
        false
    }
}

fn is_definition(token: &Token) -> bool {
    matches!(token, Token::Command(name) if DEFINITIONS.contains(name))
}

/// What `\let` is given: a name, and the command it is another name of.
fn same<'a>(source: &mut Source<'a>) -> Result<(&'a str, Token<'a>), NotDrawn> {
    let Some(Token::Command(name)) = source.take() else {
        return Err(NotDrawn::Invalid);
    };
    source.skip_blanks();
    source.take_if(Token::Sign('='));
    source.skip_blanks();
    match source.take() {
        Some(command @ Token::Command(_)) => Ok((name, command)),
        _ => Err(NotDrawn::Invalid),
    }
}

/// How many arguments `\def` is given before its body: `#1#2`, in order.
fn numbered(source: &mut Source) -> Result<usize, NotDrawn> {
    let mut count = 0;
    while source.peek() != Some(Token::Open) {
        if source.take_if(Token::Blank) {
            continue;
        }
        let next = [source.take(), source.take()];
        let right = char::from_digit(count as u32 + 1, 10).map(Token::Sign);
        if next != [Some(Token::Sign('#')), right] {
            return Err(NotDrawn::Invalid);
        }
        count += 1;
    }
    Ok(count)
}

/// `body` with its `#1`, `#2` and so on as arguments, up to `count`. Another
/// `#` is a sign, as in a colour.
fn with_arguments<'a>(body: &[Token<'a>], count: usize) -> Vec<Token<'a>> {
    let mut read = Vec::with_capacity(body.len());
    for token in body {
        let number = match token {
            Token::Sign(c) if read.last() == Some(&Token::Sign('#')) => c.to_digit(10),
            _ => None,
        };
        match number {
            Some(number) if (1..=count).contains(&(number as usize)) => {
                read.pop();
                read.push(Token::Argument(number as usize - 1));
            }
            _ => read.push(*token),
        }
    }
    read
}

/// The text of `tokens` that are signs and blanks.
fn plain(tokens: &[Token]) -> Result<String, NotDrawn> {
    let text = tokens.iter().map(|token| match token {
        Token::Sign(c) => Ok(*c),
        Token::Blank => Ok(' '),
        _ => Err(NotDrawn::Invalid),
    });
    let text: String = text.collect::<Result<_, _>>()?;
    Ok(text.trim().to_owned())
}

/// The tokens of a formula without its definitions, and with what each macro
/// stands for in its place.
pub(super) struct Input<'a> {
    source: Source<'a>,
    pub(super) defined: Definitions<'a>,
    expanded: usize,
}

impl<'a> Input<'a> {
    pub(super) fn of(tex: &'a str) -> Result<Input<'a>, NotDrawn> {
        let mut defined = Definitions::default();
        for (name, arguments, body) in list::MACROS {
            let new = Macro {
                arguments: *arguments,
                default: None,
                body: with_arguments(&tokens(body)?, *arguments),
                built_in: true,
            };
            defined.macros.insert(name, new);
        }
        let mut source = Source::of(tokens(tex)?);
        let (mut rest, mut met, mut depth) = (Vec::new(), BTreeSet::new(), 0);
        while let Some(token) = source.take() {
            match token {
                Token::Command(how) if is_definition(&token) => {
                    if depth != 0 {
                        return Err(NotDrawn::Invalid);
                    }
                    defined.add(how, &mut source, &met)?;
                    continue;
                }
                Token::Command(name) => {
                    met.insert(name);
                }
                Token::Open => depth += 1,
                Token::Close => depth -= 1,
                _ => {}
            }
            rest.push(token);
        }
        if defined.is_endless() {
            return Err(NotDrawn::Invalid);
        }
        Ok(Input {
            source: Source::of(rest),
            defined,
            expanded: 0,
        })
    }

    /// The next token, which is no macro.
    pub(super) fn peek(&mut self) -> Result<Option<Token<'a>>, NotDrawn> {
        while let Some(Token::Command(name)) = self.source.peek() {
            let Some(found) = self.defined.macros.get(name) else {
                break;
            };
            self.source.take();
            let mut given = Vec::with_capacity(found.arguments);
            if let Some(default) = &found.default {
                given.push(self.source.option()?.unwrap_or_else(|| default.clone()));
            }
            while given.len() < found.arguments {
                given.push(self.source.argument()?);
            }
            let mut body = Vec::new();
            for token in &found.body {
                match token {
                    Token::Argument(number) => body.extend_from_slice(&given[*number]),
                    token => body.push(*token),
                }
                if self.expanded + body.len() > MAX_EXPANDED {
                    return Err(NotDrawn::TooLarge);
                }
            }
            // One more, so that a macro of nothing counts too.
            self.expanded += body.len() + 1;
            self.source.put_back(body.into_iter());
        }
        Ok(self.source.peek())
    }

    pub(super) fn take(&mut self) -> Result<Option<Token<'a>>, NotDrawn> {
        self.peek()?;
        Ok(self.source.take())
    }

    /// Takes the next token if it is `token`.
    pub(super) fn take_if(&mut self, token: Token) -> Result<bool, NotDrawn> {
        self.peek()?;
        Ok(self.source.take_if(token))
    }

    /// The next token as it is written, also when it is a macro.
    pub(super) fn take_unexpanded(&mut self) -> Option<Token<'a>> {
        self.source.take()
    }

    pub(super) fn take_unexpanded_if(&mut self, token: Token) -> bool {
        self.source.take_if(token)
    }

    pub(super) fn skip_blanks(&mut self) -> Result<(), NotDrawn> {
        while self.take_if(Token::Blank)? {}
        Ok(())
    }

    /// The tokens of an argument, with its macros as they are.
    pub(super) fn argument(&mut self) -> Result<Vec<Token<'a>>, NotDrawn> {
        self.peek()?;
        self.source.argument()
    }

    /// Puts back the brace that was taken last.
    pub(super) fn put_back_close(&mut self) {
        self.source.put_back([Token::Close].into_iter());
    }

    /// Puts `tokens` before what is left, as a group.
    pub(super) fn put_back(&mut self, tokens: Vec<Token<'a>>) {
        self.source.put_back([Token::Close].into_iter());
        self.source.put_back(tokens.into_iter());
        self.source.put_back([Token::Open].into_iter());
    }
}
