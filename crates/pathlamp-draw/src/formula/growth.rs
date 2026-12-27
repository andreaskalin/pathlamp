//! How long the TeX of a formula becomes, before it is read.
//!
//! The library limits the growth of the text it began with, not of the parts
//! it reads on their own (`\substack`, `\text{$…$}`), so 500 bytes can ask for
//! more memory than there is. Only what is certain to stay short is let
//! through, by a scan of commands and braces that does not know TeX: a macro has
//! to be plain ([`Scan::define`]), and what repeats its arguments has them
//! within braces. What is not so is invalid, also when it is right.

use std::collections::{BTreeMap, BTreeSet};

use crate::NotDrawn;

/// The longest a formula may become, in characters.
const MAX_GROWN: f64 = 200_000.0;

/// A `\hdotsfor`, in characters: 6 nodes for each of up to 50 columns.
const DOTS: f64 = 300.0;

/// The most times a repeated column is read.
const MAX_COLUMNS: f64 = 50.0;

/// The commands that are not drawn: the definitions that are not plain, the
/// matrices of physics that are written by a command, and `\verb`, where a brace
/// is none.
const REFUSED: &str = " let futurelet gdef edef xdef DeclareRobustCommand newenvironment \
    renewenvironment DeclarePairedDelimiter DeclarePairedDelimiterX DeclarePairedDelimiterXPP \
    DeclareSIUnit sisetup newcolumntype Newextarrow definesubmol redefinesubmol imat \
    identitymatrix xmat xmatrix zmat zeromatrix dmat diagonalmatrix admat antidiagonalmatrix \
    chemfig schemestart verb ";

const DEFINITIONS: &str = "newcommand renewcommand providecommand def DeclareMathOperator";

/// The commands that give each value of their first argument the second.
const LISTS: &str = "SIlist qtylist SIproduct qtyproduct";

const DERIVATIVES: &str = "dv odv pdv derivative partialderivative pderivative pd fdv \
    functionalderivative fderivative";

/// The commands that write an argument up to four times, whether only with a
/// star, and how many arguments they need.
const REPEATED: [(&str, bool, u32); 6] = [
    (KETBRA, false, 1),
    ("Ketbra", false, 2),
    ("SIrange qtyrange", false, 3),
    (BRACKETS, true, 1),
    (COMMUTATORS, true, 2),
    ("mel matrixel matrixelement", true, 3),
];

const KETBRA: &str = "ketbra outerproduct dyad op expval ev expectationvalue";

const BRACKETS: &str = "abs absolutevalue norm pqty bqty vqty Bqty ket bra braket ip innerproduct";

const COMMUTATORS: &str = "comm commutator acomm acommutator anticommutator pb poissonbracket";

/// The commands that the library itself writes for others. One that is defined
/// anew would come where it cannot be seen.
const WRITTEN: &str = " Coloneqq Updownarrow addvspace approx arraycolsep begin begingroup \
    bfseries bigskip bm boldmath boldsymbol bond boxed cancel cdot cdots ce chemdown chemmove \
    dblcolon delimsize delta depth displaystyle downarrow dyad end endgroup ensuremath expval \
    frac genfrac hbar height hline hole hphantom hrule hspace htmlData i int itshape kern langle \
    lbrace lbrack left leftroot lgroup math mathbf mathcal mathclap mathclose mathllap mathop \
    mathopen mathord mathrel mathring mathrlap mathrm mathstrut medskip middle mkern nabla omit \
    operatorname overline overrightarrow overset partial phantom pm quad raisebox rangle rbrace \
    rbrack ref rgroup right rule schemestop scshape sim smallskip smash sqrt stackrel substack \
    tag text textcolor textrm textstyle textup tfrac times totalheight ttfamily underleftarrow \
    underline underrightarrow underset unicode uparrow uproot vcentcolon vdotswithin vphantom \
    vskip vspace wideparen width yng ";

/// The same, but often defined anew: with the commands they are written for.
const WRITTEN_FOR: [(&str, &str); 5] = [
    ("vec", " va vectorarrow "),
    ("hat", " vu vectorunit "),
    ("div", " divchave "),
    ("Re", " real "),
    ("Im", " imaginary "),
];

fn is_one_of(name: &str, names: &str) -> bool {
    names.split_ascii_whitespace().any(|one| one == name)
}

/// Whether `tex` may be read.
pub(super) fn allowed(tex: &str) -> Result<(), NotDrawn> {
    let tex = without_comments(tex)?;
    let tex = tex.replace(r"\begingroup", "{").replace(r"\endgroup", "}");
    let mut scan = Scan::of(&tex);
    let grown = scan.length(&tex, None)?.chars;
    for (name, by) in WRITTEN_FOR {
        if scan.macros.contains_key(name) && scan.used.iter().any(|used| is_one_of(used, by)) {
            return Err(NotDrawn::Invalid);
        }
    }
    if grown > MAX_GROWN {
        return Err(NotDrawn::TooLarge);
    }
    Ok(())
}

/// `tex` without its comments, which could hide a brace. In an address `%` is a
/// sign, so a formula may have only one of the two.
fn without_comments(tex: &str) -> Result<String, NotDrawn> {
    let (mut kept, mut escaped, mut comment, mut any) = (String::new(), false, false, false);
    for c in tex.chars() {
        comment = c != '\n' && (comment || (c == '%' && !escaped));
        escaped = c == '\\' && !escaped && !comment;
        any |= comment;
        if !comment {
            kept.push(c);
        }
    }
    if any && (tex.contains(r"\url") || tex.contains(r"\href")) {
        return Err(NotDrawn::Invalid);
    }
    Ok(kept)
}

/// What a text comes to.
#[derive(Clone, Copy)]
struct Length {
    chars: f64,
    /// The most times it repeats what is within braces in it, or follows it.
    times: f64,
}

const NOTHING: Length = Length {
    chars: 0.0,
    times: 1.0,
};

struct Scan<'a> {
    /// The macros, each with the number of its arguments.
    macros: BTreeMap<&'a str, (Length, u32)>,
    /// Every command and definition so far.
    used: BTreeSet<&'a str>,
    /// The values of the lists of the formula, all together.
    values: f64,
    /// The cells of a row of a diagram, whose rows are all made as long.
    cells: f64,
}

impl<'a> Scan<'a> {
    fn of(tex: &str) -> Scan<'a> {
        let diagram = ["tikzcd", "xymatrix", "CD"]
            .iter()
            .any(|name| tex.contains(name));
        Scan {
            macros: BTreeMap::new(),
            used: BTreeSet::new(),
            values: 1.0 + tex.matches([';', 'x']).count() as f64,
            cells: if diagram {
                tex.matches(['&', '@']).count() as f64
            } else {
                0.0
            },
        }
    }

    /// What `text` comes to: the formula, or the body of a macro of so many
    /// `arguments`.
    fn length(&mut self, text: &'a str, arguments: Option<u32>) -> Result<Length, NotDrawn> {
        let mut length = NOTHING;
        let mut given = BTreeSet::new();
        // How many times each group that is open is read, and the groups to come
        // in it.
        let mut around = Vec::new();
        let (mut now, mut next) = (1.0, 1.0);
        let mut rest = Tex(text);
        while let Some(piece) = rest.next() {
            length.chars += now * piece.len() as f64;
            match piece {
                "{" => {
                    around.push((now, next));
                    (now, next) = (now * next, 1.0);
                }
                "}" => (now, next) = around.pop().ok_or(NotDrawn::Invalid)?,
                // Any other is a sign, as in a colour.
                "#" => {
                    let number = rest.0.chars().next().and_then(|digit| digit.to_digit(10));
                    let number = number.filter(|n| (1..=arguments.unwrap_or(0)).contains(n));
                    if number.is_some_and(|n| !given.insert(n)) {
                        return Err(NotDrawn::Invalid);
                    }
                }
                "*" => next = f64::max(next, rest.columns()),
                r"\\" => length.chars += now * self.cells,
                _ => {
                    if let Some(name) = piece.strip_prefix('\\') {
                        let command = self.command(name, &mut rest, arguments.is_some())?;
                        length.chars += now * command.chars;
                        next = f64::max(next, command.times);
                    }
                }
            }
            length.times = length.times.max(now * next);
        }
        if around.is_empty() {
            Ok(length)
        } else {
            Err(NotDrawn::Invalid)
        }
    }

    /// What the command `name` adds to its own length. The library reads what
    /// is not within braces as one piece: a macro there would be repeated unseen.
    fn command(
        &mut self,
        name: &'a str,
        rest: &mut Tex<'a>,
        in_body: bool,
    ) -> Result<Length, NotDrawn> {
        self.used.insert(name);
        let mut found = NOTHING;
        let mut groups = 0;
        if let Some((known, arguments)) = self.macros.get(name) {
            (found, groups) = (*known, *arguments);
        } else if is_one_of(name, REFUSED) || (in_body && is_one_of(name, DEFINITIONS)) {
            return Err(NotDrawn::Invalid);
        } else if is_one_of(name, DEFINITIONS) {
            self.define(name, rest)?;
        } else if is_one_of(name, "hdotsfor dotsfor") {
            found.chars = DOTS;
        } else if is_one_of(name, LISTS) {
            (found.times, groups) = (self.values, 2);
        } else if is_one_of(name, DERIVATIVES) {
            // The order is written twice.
            let mut order = rest.clone();
            order.skip("*");
            let order = order.option().unwrap_or_default();
            if order.contains(['\\', '#', '{']) {
                return Err(NotDrawn::Invalid);
            }
        } else if let Some((_, _, count)) = REPEATED.iter().find(|(names, starred, _)| {
            is_one_of(name, names) && (!starred || rest.0.starts_with('*'))
        }) {
            (found.times, groups) = (4.0, *count);
        }
        if found.times > 1.0 && !rest.clone().has_groups(groups) {
            return Err(NotDrawn::Invalid);
        }
        Ok(found)
    }

    /// Reads what follows the command `by`, which has to be plain: the name is
    /// a command written out, new here and not met before; the body defines
    /// nothing, uses no macro that is defined after it, and has each argument once
    /// at the most. So a formula grows to a sum.
    fn define(&mut self, by: &str, rest: &mut Tex<'a>) -> Result<(), NotDrawn> {
        let (name, arguments, bodies) = rest.definition(by).ok_or(NotDrawn::Invalid)?;
        let mut length = NOTHING;
        for body in bodies {
            let body = self.length(body, Some(arguments))?;
            length.chars += body.chars;
            length.times = length.times.max(body.times);
        }
        if self.macros.contains_key(name) || self.used.contains(name) || is_one_of(name, WRITTEN) {
            return Err(NotDrawn::Invalid);
        }
        self.macros.insert(name, (length, arguments));
        Ok(())
    }
}

/// The rest of a text of TeX.
#[derive(Clone)]
struct Tex<'a>(&'a str);

impl<'a> Tex<'a> {
    fn take(&mut self, length: usize) -> &'a str {
        let (taken, rest) = self.0.split_at(length);
        self.0 = rest;
        taken
    }

    /// The next command, with its backslash, or character.
    fn next(&mut self) -> Option<&'a str> {
        let first = self.0.chars().next()?;
        if first != '\\' {
            return Some(self.take(first.len_utf8()));
        }
        let after = &self.0[1..];
        let letters = after.bytes().take_while(u8::is_ascii_alphabetic).count();
        let sign = after.chars().next().map_or(0, char::len_utf8);
        Some(self.take(1 + if letters == 0 { sign } else { letters }))
    }

    fn skip(&mut self, sign: &str) {
        let rest = self.0.trim_start();
        self.0 = rest.strip_prefix(sign).unwrap_or(rest);
    }

    /// What is within the braces that follow. None when none do.
    fn group(&mut self) -> Option<&'a str> {
        let all = self.0.trim_start().strip_prefix('{')?;
        let (mut rest, mut open) = (Tex(all), 1);
        while open > 0 {
            match rest.next()? {
                "{" => open += 1,
                "}" => open -= 1,
                _ => {}
            }
        }
        self.0 = rest.0;
        Some(&all[..all.len() - rest.0.len() - 1])
    }

    /// What is within the brackets that follow. None when none do.
    fn option(&mut self) -> Option<&'a str> {
        let all = self.0.trim_start().strip_prefix('[')?;
        let (option, rest) = all.split_once(']')?;
        self.0 = rest;
        Some(option)
    }

    /// Whether so many arguments follow, each within braces, after a star.
    fn has_groups(mut self, count: u32) -> bool {
        self.skip("*");
        (0..count).all(|_| self.group().is_some())
    }

    /// How many times the columns of a table are read when `*{…}{…}` stands
    /// for them, and once when the `*` is something else.
    fn columns(&self) -> f64 {
        let count = self.0.split('}').next().unwrap_or_default();
        if count.contains('#') {
            return MAX_COLUMNS;
        }
        let count = count.replace('{', "").trim().parse::<u32>();
        f64::from(count.unwrap_or(1)).clamp(1.0, MAX_COLUMNS)
    }

    /// The name, the number of arguments and the texts of the definition `by`.
    fn definition(&mut self, by: &str) -> Option<(&'a str, u32, Vec<&'a str>)> {
        self.skip("*");
        let name = self.group().or_else(|| self.next())?;
        let name = name.trim().strip_prefix('\\')?;
        if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_alphabetic()) {
            return None;
        }
        let mut arguments = 0;
        let mut bodies = Vec::new();
        match by {
            "def" => {
                let named = &self.0[..self.0.find('{')?];
                arguments = named.matches('#').count() as u32;
                let plain = (1..=arguments).map(|n| format!("#{n}")).collect::<String>();
                (named.trim() == plain).then_some(())?;
                self.take(named.len());
            }
            "DeclareMathOperator" => {}
            _ => {
                if let Some(count) = self.option() {
                    arguments = count.trim().parse().ok()?;
                    bodies.extend(self.option());
                }
            }
        }
        bodies.push(self.group()?);
        Some((name, arguments, bodies))
    }
}
