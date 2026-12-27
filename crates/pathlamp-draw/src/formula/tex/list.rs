//! The commands and environments that are drawn, and what each takes.
//!
//! They are those of ordinary mathematics that KaTeX and the MathJax of GitHub
//! know, as far as the library draws them. A command is here only when its
//! reading in the library's source shows that it takes what is told here and no
//! more, reads it a bounded number of times, and writes none of it twice. A
//! command that is not here is not drawn: see `every_command_*` in the tests
//! before one is added.

use std::collections::HashMap;
use std::sync::LazyLock;

/// What a command takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Takes {
    /// Nothing: a symbol, a space, or a switch for the rest of the group.
    Nothing,
    /// Nothing, and it draws nothing: it is left out.
    LeftOut,
    /// A name that draws nothing. It is left out with it.
    Label,
    /// So many formulas.
    Formulas(usize),
    /// A formula in brackets, if it likes, and one.
    OptionAndFormula,
    /// `\frac` with the side of its numerator in brackets.
    SideAndFormulas,
    /// The part that is made flat, in brackets, and a formula.
    PartAndFormula,
    /// Two delimiters, a thickness, a style and two formulas.
    Fraction,
    /// The sign that it strikes.
    Struck,
    /// The rows of a small table.
    Rows,
    /// The delimiter of a bracket that is as high as what is in it.
    Left,
    /// A delimiter.
    Delimiter,
    /// A length: a space.
    Length,
    /// How far up in brackets, a width and a height.
    Rule,
    /// A colour, for the rest of the group.
    Colour,
    /// A colour and what is in it.
    Coloured,
    /// So many colours, and a text.
    ColouredBox(usize),
    /// So many names, of which nothing is drawn, and a formula.
    Named(usize),
    /// The name of a function.
    Function,
    /// A text, in a style of letters.
    Text(Style),
    /// A text, in a box of its own.
    Box,
    /// A length, and a text that is so much higher.
    Raised,
    /// One or two numbers, and a text.
    Scaled,
    /// An angle, and a text.
    Rotated,
    /// An address that is shown.
    Address,
    /// The number of a formula.
    Tag,
    /// A formula of chemistry.
    Chemistry,
    /// An environment.
    Begin,
}

/// The style of the letters of a text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Style {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) mono: bool,
}

pub(super) const PLAIN: Style = Style {
    bold: false,
    italic: false,
    mono: false,
};
const BOLD: Style = Style {
    bold: true,
    ..PLAIN
};
const ITALIC: Style = Style {
    italic: true,
    ..PLAIN
};
pub(super) const MONO: Style = Style {
    mono: true,
    ..PLAIN
};

/// The binary operators.
const OPERATORS: &str = "\
     cdot times div pm mp ast star circ bullet cup cap setminus smallsetminus oplus ominus \
     otimes odot oslash wedge land vee lor diamond bigcirc triangleleft triangleright amalg \
     uplus sqcup sqcap boxplus boxminus boxtimes boxdot circleddash circledast circledcirc And \
     bigtriangleup bigtriangledown wr intercal ltimes rtimes leftthreetimes rightthreetimes \
     barwedge veebar curlywedge curlyvee Cap doublecap Cup doublecup dotplus divideontimes \
     centerdot lhd rhd unlhd unrhd doublebarwedge dag dagger ddag ddagger";

const RELATIONS: &str = "\
     le leq ge geq leqslant geqslant ne neq approx coloneqq coloneq eqqcolon eqcolon Coloneqq \
     vcentcolon ratio dblcolon coloncolon colonequals equalscolon equiv sim simeq cong propto ll \
     gg doteq in notin ni owns subset supset subseteq supseteq subsetneq nsubseteq perp parallel \
     nparallel mid nmid models vdash asymp prec succ triangleq succeq preceq lesssim gtrsim \
     lessgtr vDash Vdash sqsubseteq sqsupseteq sqsubset sqsupset bowtie smile frown multimap \
     dashv Join lessapprox gtrapprox lesseqgtr gtreqless gtreqqless lesseqqgtr gtrless leqq geqq \
     lll llless ggg gggtr shortmid shortparallel vartriangleleft vartriangleright trianglelefteq \
     trianglerighteq preccurlyeq succcurlyeq precsim succsim precapprox succapprox curlyeqprec \
     curlyeqsucc eqslantless eqslantgtr lessdot gtrdot Vvdash Subset Supset eqcirc circeq bumpeq \
     Bumpeq thickapprox thicksim approxeq backsim backsimeq eqsim risingdotseq fallingdotseq \
     doteqdot Doteq between pitchfork varpropto smallsmile smallfrown supsetneq varsupsetneq \
     varsubsetneq subsetneqq varsubsetneqq supsetneqq varsupsetneqq subseteqq supseteqq \
     backepsilon therefore because lt gt";

/// The relations that are struck out.
const NEGATED: &str = "\
     nless ngtr nleq nleqslant nleqq ngeq ngeqslant ngeqq lneq gneq lneqq lvertneqq gneqq \
     gvertneqq lnsim gnsim lnapprox gnapprox nprec nsucc npreceq nsucceq precneqq succneqq \
     precnsim succnsim precnapprox succnapprox nsim ncong nshortmid nshortparallel nvdash nvDash \
     nVdash nVDash ntriangleleft ntriangleright ntrianglelefteq ntrianglerighteq nsupseteq \
     nsupseteqq nsubseteqq";

const ARROWS: &str = "\
     to rightarrow gets leftarrow leftrightarrow Rightarrow Leftarrow Leftrightarrow implies \
     impliedby iff longrightarrow longleftarrow longleftrightarrow Longrightarrow Longleftarrow \
     Longleftrightarrow mapsto longmapsto uparrow downarrow updownarrow Uparrow Downarrow \
     Updownarrow nearrow searrow nwarrow swarrow rightleftharpoons leftrightharpoons \
     rightharpoonup leftharpoonup rightharpoondown leftharpoondown rightleftarrows \
     leftrightarrows hookrightarrow hookleftarrow leadsto rightsquigarrow leftrightsquigarrow Lsh \
     Rsh looparrowleft looparrowright rightarrowtail leftarrowtail upuparrows downdownarrows \
     Lleftarrow Rrightarrow upharpoonright restriction upharpoonleft downharpoonright \
     downharpoonleft dashrightarrow dashleftarrow curvearrowright curvearrowleft \
     twoheadrightarrow twoheadleftarrow rightrightarrows leftleftarrows circlearrowright \
     circlearrowleft nleftarrow nrightarrow nleftrightarrow nLeftarrow nRightarrow \
     nLeftrightarrow";

const COMMANDS: &[(Takes, &str)] = &[
    // Greek.
    (
        Takes::Nothing,
        "alpha beta gamma delta epsilon varepsilon zeta eta theta vartheta iota kappa varkappa \
         lambda mu nu xi omicron pi varpi rho varrho sigma varsigma tau upsilon phi varphi chi psi \
         omega digamma Gamma Delta Theta Lambda Xi Pi Sigma Upsilon Phi Psi Omega Alpha Beta \
         Epsilon Zeta Eta Iota Kappa Mu Nu Omicron Rho Tau Chi varGamma varDelta varTheta \
         varLambda varXi varPi varSigma varUpsilon varPhi varPsi varOmega",
    ),
    // Between formulas.
    (Takes::Nothing, OPERATORS),
    (Takes::Nothing, RELATIONS),
    (Takes::Nothing, NEGATED),
    (Takes::Nothing, ARROWS),
    // Brackets and points.
    (
        Takes::Nothing,
        "colon lbrace rbrace langle rangle lfloor rfloor lceil rceil lvert rvert lVert rVert vert \
         Vert ulcorner urcorner llcorner lrcorner lbrack rbrack llbracket rrbracket lBrack rBrack \
         lgroup rgroup lmoustache rmoustache dots ldots dotsc dotso cdots dotsb dotsm dotsi vdots \
         ddots ldotp cdotp",
    ),
    // Other signs.
    (
        Takes::Nothing,
        "infty partial nabla forall exists nexists neg lnot emptyset varnothing angle measuredangle \
         sphericalangle Diamond surd hslash triangledown diagup diagdown backprime Finv Bbbk circledS \
         circledR triangle vartriangle square Box blacksquare degree prime hbar ell wp Re Im aleph top \
         bot checkmark S P clubsuit diamondsuit heartsuit spadesuit flat sharp natural backslash yen \
         pounds copyright Game complement gimel beth daleth eth mho bigstar blacktriangle \
         blacktriangledown blacktriangleright blacktriangleleft lozenge blacklozenge maltese imath \
         jmath AA textdollar textbackslash textdegree % # _",
    ),
    // Large operators and functions.
    (
        Takes::Nothing,
        "sum prod coprod bigcup bigcap bigoplus bigotimes bigodot bigvee bigwedge bigsqcup biguplus \
         int intop smallint iint iiint iiiint oint oiint oiiint limits nolimits",
    ),
    (
        Takes::Nothing,
        "sin cos tan cot sec csc arcsin arccos arctan sinh cosh tanh coth log lg ln exp arg deg dim \
         hom ker det gcd max min sup inf lim limsup liminf Pr argmax argmin plim tg ctg cotg cosec \
         arctg arcctg sh ch th cth bmod",
    ),
    // Spaces.
    (
        Takes::Nothing,
        ", thinspace : > medspace ; thickspace ! negthinspace negmedspace negthickspace quad qquad \
         enspace enskip strut mathstrut",
    ),
    // For the rest of the group.
    (
        Takes::Nothing,
        "displaystyle textstyle scriptstyle scriptscriptstyle bf rm it sf tt cal over choose atop \
         brack brace",
    ),
    (
        Takes::LeftOut,
        "relax nonumber notag nobreak allowbreak nolinebreak displaybreak protect tiny scriptsize \
         footnotesize small normalsize large Large LARGE huge Huge",
    ),
    (Takes::Label, "label require"),
    // Accents, and what is over, under and round a formula.
    (
        Takes::Formulas(1),
        "hat widehat check widecheck tilde widetilde bar acute grave breve dot ddot dddot ddddot \
         mathring vec overrightarrow overleftarrow overleftrightarrow Overrightarrow \
         overleftharpoon overrightharpoon overgroup undergroup overline underline overbrace \
         underbrace overbracket underbracket overparen underparen underrightarrow underleftarrow \
         underleftrightarrow utilde overlinesegment underlinesegment cancel bcancel xcancel sout \
         boxed angl phase textcircled phantom hphantom vphantom mathllap mathrlap mathclap vcenter \
         mathop mathrel mathbin mathord mathopen mathclose mathpunct mathinner pmod mod pod \
         shoveleft shoveright",
    ),
    // Letters.
    (
        Takes::Formulas(1),
        "mathrm mathit mathbf mathsf mathtt mathbb mathcal mathscr mathfrak mathnormal mathbfit \
         boldsymbol bm pmb Bbb",
    ),
    (
        Takes::Formulas(2),
        "frac dfrac tfrac binom dbinom tbinom overset underset stackrel cancelto",
    ),
    (Takes::Formulas(3), "sideset"),
    (
        Takes::OptionAndFormula,
        "sqrt xrightarrow xleftarrow xRightarrow xLeftarrow xleftrightarrow xLeftrightarrow \
         xrightleftharpoons xleftrightharpoons xmapsto xlongequal xhookrightarrow xhookleftarrow \
         xtwoheadrightarrow xtwoheadleftarrow xrightharpoonup xrightharpoondown xleftharpoonup \
         xleftharpoondown xtofrom",
    ),
    (Takes::SideAndFormulas, "cfrac"),
    (Takes::PartAndFormula, "smash"),
    (Takes::Fraction, "genfrac"),
    (Takes::Struck, "not centernot"),
    (Takes::Rows, "substack"),
    (Takes::Left, "left"),
    (
        Takes::Delimiter,
        "big Big bigg Bigg bigl Bigl biggl Biggl bigr Bigr biggr Biggr bigm Bigm biggm Biggm",
    ),
    (Takes::Length, "hspace mspace kern mkern hskip mskip"),
    (Takes::Rule, "rule"),
    (Takes::Colour, "color"),
    (Takes::Coloured, "textcolor"),
    (Takes::ColouredBox(1), "colorbox"),
    (Takes::ColouredBox(2), "fcolorbox"),
    (Takes::Named(0), "ensuremath"),
    (
        Takes::Named(1),
        "href class cssId style htmlClass htmlId htmlStyle htmlData",
    ),
    (Takes::Function, "operatorname"),
    (
        Takes::Text(PLAIN),
        "text textrm textsf textnormal textup textmd mbox hbox",
    ),
    (Takes::Text(BOLD), "textbf"),
    (Takes::Text(ITALIC), "textit emph"),
    (Takes::Text(MONO), "texttt"),
    (Takes::Box, "fbox reflectbox llap rlap clap"),
    (Takes::Raised, "raisebox"),
    (Takes::Scaled, "scalebox"),
    (Takes::Rotated, "rotatebox"),
    (Takes::Address, "url"),
    (Takes::Tag, "tag"),
    (Takes::Chemistry, "ce"),
    (Takes::Begin, "begin"),
];

/// Each command by its name.
static BY_NAME: LazyLock<HashMap<&str, Takes>> = LazyLock::new(|| commands().collect());

pub(super) fn commands() -> impl Iterator<Item = (&'static str, Takes)> {
    let each = |(takes, names): &(Takes, &'static str)| {
        let takes = *takes;
        names.split_whitespace().map(move |name| (name, takes))
    };
    COMMANDS.iter().flat_map(each)
}

/// What the command `name` takes. None when it is not drawn.
pub(super) fn command(name: &str) -> Option<Takes> {
    BY_NAME.get(name).copied()
}

/// Whether the command `name` is an operator or a relation between formulas.
pub(super) fn is_between(name: &str) -> bool {
    let mut names = [OPERATORS, RELATIONS, NEGATED, ARROWS, "not centernot"]
        .iter()
        .flat_map(|names| names.split_whitespace());
    names.any(|known| known == name)
}

/// The commands that are short for others: a name, how many arguments it has,
/// and what it stands for. The author may define them anew.
pub(super) const MACROS: &[(&str, usize, &str)] = &[
    ("N", 0, r"\mathbb{N}"),
    ("natnums", 0, r"\mathbb{N}"),
    ("R", 0, r"\mathbb{R}"),
    ("Reals", 0, r"\mathbb{R}"),
    ("reals", 0, r"\mathbb{R}"),
    ("Z", 0, r"\mathbb{Z}"),
    ("cnums", 0, r"\mathbb{C}"),
    ("Complex", 0, r"\mathbb{C}"),
    ("bold", 1, r"\mathbf{#1}"),
    ("frak", 1, r"\mathfrak{#1}"),
    ("thetasym", 0, r"\vartheta"),
    ("bra", 1, r"\mathinner{\langle{#1}|}"),
    ("ket", 1, r"\mathinner{|{#1}\rangle}"),
    ("braket", 1, r"\mathinner{\langle{#1}\rangle}"),
    ("Bra", 1, r"\left\langle{#1}\right|"),
    ("Ket", 1, r"\left|{#1}\right\rangle"),
    ("set", 1, r"\{\,{#1}\,\}"),
    ("Set", 1, r"\left\{\,{#1}\,\right\}"),
    ("prescript", 3, r"{}^{#1}_{#2}{#3}"),
    ("injlim", 0, r"\operatorname*{inj\,lim}"),
    ("projlim", 0, r"\operatorname*{proj\,lim}"),
    ("varinjlim", 0, r"\mathop{\underrightarrow{\mathrm{lim}}}"),
    ("varprojlim", 0, r"\mathop{\underleftarrow{\mathrm{lim}}}"),
    ("varliminf", 0, r"\mathop{\underline{\mathrm{lim}}}"),
    ("varlimsup", 0, r"\mathop{\overline{\mathrm{lim}}}"),
    ("operatornamewithlimits", 1, r"\operatorname*{#1}"),
    ("idotsint", 0, r"\int\!\cdots\!\int"),
];

/// What an environment is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Environment {
    /// A table, which may begin with where it stands: `[t]`.
    Table,
    /// A table that is given how many pairs of columns it has.
    Pairs,
    /// A table that is given its columns.
    Columns,
    /// A matrix, which may be given how all its columns stand: `[r]`.
    Matrix,
    /// A small matrix within brackets.
    Small(&'static str, &'static str),
    /// Equations in three columns.
    Equations,
    /// A formula.
    Formula,
}

const ENVIRONMENTS: &[(Environment, &str)] = &[
    (
        Environment::Table,
        "matrix pmatrix bmatrix Bmatrix vmatrix Vmatrix smallmatrix cases dcases rcases drcases \
         aligned align align* gathered gather gather* split multline multline* flalign flalign*",
    ),
    (Environment::Equations, "eqnarray eqnarray*"),
    (Environment::Pairs, "alignedat alignat alignat*"),
    (Environment::Columns, "array subarray"),
    (
        Environment::Matrix,
        "matrix* pmatrix* bmatrix* Bmatrix* vmatrix* Vmatrix*",
    ),
    (Environment::Small("(", ")"), "psmallmatrix"),
    (Environment::Small("[", "]"), "bsmallmatrix"),
    (Environment::Small(r"\lbrace ", r"\rbrace "), "Bsmallmatrix"),
    (Environment::Small("|", "|"), "vsmallmatrix"),
    (Environment::Small(r"\Vert ", r"\Vert "), "Vsmallmatrix"),
    (Environment::Formula, "equation equation* displaymath math"),
];

pub(super) fn environments() -> impl Iterator<Item = (&'static str, Environment)> {
    let each = |(kind, names): &(Environment, &'static str)| {
        let kind = *kind;
        names.split_whitespace().map(move |name| (name, kind))
    };
    ENVIRONMENTS.iter().flat_map(each)
}

/// The environment `name`, as it is written, and what it is.
pub(super) fn environment(name: &str) -> Option<(&'static str, Environment)> {
    environments().find(|(known, _)| *known == name)
}

/// Commands that may follow `\left` and `\big`. Signs that may are
/// [`DELIMITERS`].
pub(super) const DELIMITER_COMMANDS: [&str; 38] = [
    "lbrace",
    "rbrace",
    "langle",
    "rangle",
    "lfloor",
    "rfloor",
    "lceil",
    "rceil",
    "vert",
    "lvert",
    "rvert",
    "Vert",
    "lVert",
    "rVert",
    "lbrack",
    "rbrack",
    "llbracket",
    "rrbracket",
    "lBrack",
    "rBrack",
    "uparrow",
    "downarrow",
    "updownarrow",
    "Uparrow",
    "Downarrow",
    "Updownarrow",
    "lgroup",
    "rgroup",
    "lmoustache",
    "rmoustache",
    "backslash",
    "ulcorner",
    "urcorner",
    "llcorner",
    "lrcorner",
    "arrowvert",
    "Arrowvert",
    "bracevert",
];

pub(super) const DELIMITERS: &str = "()[]|/<>.⟨⟩‖";

/// The commands that are one sign of a text.
pub(super) const TEXT_SIGNS: &str = "ldots dots textellipsis textbackslash textasciitilde \
     textasciicircum textbar textbardbl textless textgreater textunderscore textbraceleft \
     textbraceright textdollar textdegree degree S P copyright dag ddag pounds textquoteleft \
     textquoteright textquotedblleft textquotedblright textendash textemdash lq rq textbullet \
     textperiodcentered ss ae AE oe OE o O aa AA i j L l quad qquad TeX LaTeX";

/// The accents of a text: a command before a letter.
pub(super) const TEXT_ACCENTS: &str = "' ` ^ ~ \" = . c u v H r k b d";

/// The commands within `\ce{…}`.
pub(super) const CHEMISTRY: &str = "alpha beta gamma delta epsilon theta kappa lambda mu nu pi \
     rho sigma tau phi chi psi omega eta Delta Sigma Omega Lambda circ degree bullet cdot pm times \
     infty";

/// The bonds of `\bond{…}`.
pub(super) const BONDS: [&str; 12] = [
    "-", "1", "=", "2", "#", "3", "~", "~-", "~=", "...", "->", "<-",
];
