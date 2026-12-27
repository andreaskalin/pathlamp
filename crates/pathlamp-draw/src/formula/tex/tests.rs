use super::*;
use proptest::prelude::*;

/// What the commands of [`samples`] are given.
#[derive(Clone, Copy)]
pub(in crate::formula) enum Argument {
    Letter,
    /// A sign that no command draws of itself, but `\aleph`.
    Sign,
}

/// Each command and environment on the list once, as it should be used.
pub(in crate::formula) fn samples(argument: Argument) -> impl Iterator<Item = String> {
    let (math, text) = match argument {
        Argument::Letter => ("{x}", "{x}"),
        Argument::Sign => (r"{\aleph}", r"{$\aleph$}"),
    };
    let commands = list::commands().map(move |(name, takes)| {
        let given = match takes {
            Takes::Nothing | Takes::LeftOut => String::new(),
            Takes::Label => "{x}".into(),
            Takes::Formulas(count) => math.repeat(count),
            Takes::OptionAndFormula => format!("[{math}]{math}"),
            Takes::SideAndFormulas => format!("[l]{math}{math}"),
            Takes::PartAndFormula => format!("[b]{math}"),
            Takes::Fraction => format!("{{(}}{{)}}{{1pt}}{{0}}{math}{math}"),
            Takes::Struck => "=".into(),
            Takes::Rows => format!(r"{{{math}\\{math}}}"),
            Takes::Left => format!(r"({math}\middle|{math}\right)"),
            Takes::Delimiter => "(".into(),
            Takes::Length => "{1em}".into(),
            Takes::Rule => "[1em]{1em}{1em}".into(),
            Takes::Colour => "{red}".into(),
            Takes::Coloured => format!("{{red}}{math}"),
            Takes::ColouredBox(count) => "{red}".repeat(count) + text,
            Takes::Named(count) => "{x}".repeat(count) + math,
            Takes::Function => "{x}".into(),
            Takes::Text(_) | Takes::Box => text.into(),
            Takes::Raised => format!("{{1em}}{text}"),
            Takes::Scaled => format!("{{2}}[3]{text}"),
            Takes::Rotated => format!("[origin=c]{{45}}{text}"),
            Takes::Address => "{x}".into(),
            Takes::Tag => text.into(),
            Takes::Chemistry => "{H2O}".into(),
            Takes::Begin => format!("{{matrix}}{math}\\end{{matrix}}"),
        };
        format!(r"\{name}{given}")
    });
    let environments = list::environments().map(move |(name, kind)| {
        let given = match kind {
            Environment::Pairs => "{1}",
            Environment::Columns => "{|c@{=}:*{2}{c|}}",
            Environment::Matrix => "[r]",
            _ => "",
        };
        format!(r"\begin{{{name}}}{given}{math}\end{{{name}}}")
    });
    commands.chain(environments)
}

/// Every sign and accent of a text, and of chemistry, is one the library reads.
pub(in crate::formula) fn samples_within() -> impl Iterator<Item = String> {
    let names = |names: &'static str| names.split_whitespace();
    let signs = names(list::TEXT_SIGNS).chain(names("% # & _ { } $ , ; : !"));
    let signs = signs.map(|name| format!(r"\text{{x\{name} x}}"));
    let accents = names(list::TEXT_ACCENTS).map(|name| format!(r"\text{{\{name}{{e}}}}"));
    let chemistry = names(list::CHEMISTRY).map(|name| format!(r"\ce{{A\{name} B}}"));
    let bonds = list::BONDS.map(|bond| format!(r"\ce{{A\bond{{{bond}}}B}}"));
    let delimiters = list::DELIMITER_COMMANDS.map(|name| format!(r"\left\{name} x\right."));
    let signs_as = list::DELIMITERS
        .chars()
        .map(|c| format!(r"\left{c}x\right{c}"));
    let macros = list::MACROS
        .iter()
        .map(|(name, count, _)| format!(r"\{name}{}", "{x}".repeat(*count)));
    let others = [
        r"\begin{matrix}x\\[1em]x\end{matrix}",
        r"x+\dots+x, \dots, x",
        r"\let\a\frac\a{x}{x}",
        r"\global\def\a{x}\gdef\b#1{#1}\b\a",
        r"\require{cancel}\cancel{x}",
    ];
    signs
        .chain(others.map(str::to_owned))
        .chain(accents)
        .chain(chemistry)
        .chain(bonds)
        .chain(delimiters)
        .chain(signs_as)
        .chain(macros)
}

#[track_caller]
fn is_written(tex: &str, right: &str) {
    assert_eq!(written(tex).as_deref(), Ok(right), "{tex}");
}

#[track_caller]
fn all_are(why: NotDrawn, texts: &[&str]) {
    for tex in texts {
        assert_eq!(written(tex), Err(why), "{tex}");
    }
}

#[test]
fn each_piece_is_written_in_one_form() {
    for (tex, right) in [
        ("x  +\n y", "x + y"),
        ("1,000.5", "1,000.5"),
        (r"\alpha x", r"\alpha x"),
        (r"\alpha+\beta", r"\alpha +\beta "),
        ("x^2_i", "x^{2}_{i}"),
        (r"x^\alpha", r"x^{\alpha }"),
        (r"\frac12", r"\frac{1}{2}"),
        (r"\frac {a} \beta", r"\frac{a}{\beta }"),
        (r"\hat\frac12", r"\hat{\frac{1}{2}}"),
        (r"\sqrt [3] x", r"\sqrt[{3}]{x}"),
        (r"\sqrt{[}", r"\sqrt{[}"),
        (r"\{x\}", r"\lbrace x\rbrace "),
        (
            r"\left\{ x \middle| y \right.",
            r"\left\lbrace x \middle| y \right.",
        ),
        (r"\big<", r"\big<"),
        ("a<b>c", r"a\lt b\gt c"),
        (r"a \not= b \not\in c", r"a \not = b \not \in c"),
        (r"a\&b", r"a{\And }b"),
        (r"\operatorname{arg\,max}", r"\operatorname{arg\,max}"),
        (
            r"\operatorname{\mathbf{E}}",
            r"\mathop{\mathrm{\mathbf{E}}}\nolimits ",
        ),
        (r"x \label{a_b} \nonumber", "x "),
        (r"x\tag{1}", r"x\hspace{2em}\text{(1)}"),
        (r"\ensuremath x", "{x}"),
        (r"\R", r"\mathbb{R}"),
    ] {
        is_written(tex, right);
    }
}

#[test]
fn a_comment_goes_with_its_line_break_and_parts_a_command() {
    is_written("x % \\frac{\n  + y", "x + y");
    is_written("\\alpha%\nx", r"\alpha x");
    is_written(r"50\% x", r"50\% x");
    is_written("x%", "x");
}

#[test]
fn a_length_is_in_em_and_a_number_in_one_form() {
    for (tex, right) in [
        (r"\kern-3em x", r"\hspace{-3em} x"),
        (r"\hspace*{10pt}", r"\hspace{1em}"),
        (r"\mkern 18mu", r"\hspace{1em}"),
        (r"\rule[-.5em]{1,5em}{20 pt}", r"\rule[-0.5em]{1.5em}{2em}"),
        (r"\rule{0.0000001em}{-0em}", r"\rule{0em}{0em}"),
        (r"\scalebox{02.50}{x}", r"\scalebox{2.5}{x}"),
        (r"\raisebox{1ex}{x}", r"\raisebox{0.45em}{x}"),
    ] {
        is_written(tex, right);
    }
    all_are(
        NotDrawn::Invalid,
        &[
            r"\hspace{1}",
            r"\hspace{em}",
            r"\hspace{1em plus 1em}",
            r"\hspace{\width}",
            r"\hspace{--1em}",
            r"\hspace{1.2.3em}",
            r"\hspace{infem}",
            r"\scalebox{nan}{x}",
            r"\rotatebox{1e9}{x}",
        ],
    );
    all_are(
        NotDrawn::TooLarge,
        &[r"\hspace{1001em}", r"\rule{1em}{-99999999999999999999pt}"],
    );
}

#[test]
fn a_colour_is_a_name_or_numbers_or_none() {
    for (tex, right) in [
        (r"\color{red}x", r"\color{red}x"),
        (r"\textcolor{ red }x", r"\textcolor{red}{x}"),
        (r"\color[rgb]{1,0,.5}x", r"\color{#ff0080}x"),
        (r"\color[HTML]{12AB34}x", r"\color{#12AB34}x"),
        (r"\color{red!40!blue}x", r"\color{red!40!blue}x"),
        (
            r"\definecolor{own}{gray}{1}\color{own}x",
            r"\color{#ffffff}x",
        ),
        (r"\textcolor{url(#a)}{x}", "{x}"),
        (r"\color{red;stroke:blue}x", "x"),
        (r"\color[own]{x}x", "x"),
        (r"\colorbox{red}{x}", r"\colorbox{red}{x}"),
        (r"\fcolorbox{red}{(}{x}", r"\text{x}"),
        (
            r"\text{\textbf{a\textcolor{red}{b}} {\color{blue}c}d}",
            r"\text{\textbf{a\ensuremath{\textcolor{red}{\text{\textbf{b}}}}} \ensuremath{\textcolor{blue}{\text{c}}}d}",
        ),
    ] {
        is_written(tex, right);
    }
    all_are(
        NotDrawn::Invalid,
        &[r"\color{\alpha}x", r"\color{{red}}x", r"\color"],
    );
}

#[test]
fn nothing_is_left_of_what_names_something() {
    for tex in [
        r"\href{https://example.org/%#{}}{x}",
        r"\class{a}{x}",
        r"\htmlStyle{background:#5ec4e7}{x}",
        r"\htmlData{a=\b}{x}",
        r"\cssId a x",
    ] {
        is_written(tex, "{x}");
    }
    is_written(
        r"\url{a.b/%_#~}",
        r"\text{\texttt{a.b/\%{}\_{}\#{}\textasciitilde{}}}",
    );
}

#[test]
fn a_text_has_rules_of_its_own() {
    for (tex, right) in [
        (r"\text{ if  $x$ }", r"\text{ if \ensuremath{x} }"),
        (r"\text{a \(x\) b}", r"\text{a \ensuremath{x} b}"),
        (
            r"\text{$\text{$x$}$}",
            r"\text{\ensuremath{\text{\ensuremath{x}}}}",
        ),
        (r"\text x", r"\text{x}"),
        (
            r"\textbf{a \textit{b} c}",
            r"\text{\textbf{a }\textbf{\textit{b}}\textbf{ c}}",
        ),
        (
            r"\text{\bf a {\it b}} c",
            r"\text{\textbf{a }\textbf{\textit{b}}} c",
        ),
        (
            r"\text{\ldots a\_b\&\{}",
            r"\text{\ldots{}a\_{}b\&{}\textbraceleft{}}",
        ),
        (r"\text{\'e \c{c}}", r"\text{\'{e} \c{c}}"),
        (r"\text{\ce{H2O}}", r"\text{\ensuremath{\ce{H2O}}}"),
        (
            r"\rotatebox{45}{a $x$}",
            r"\rotatebox{45}{a \ensuremath{x}}",
        ),
        (r"\text{a} b", r"\text{a} b"),
    ] {
        is_written(tex, right);
    }
    all_are(
        NotDrawn::Invalid,
        &[
            r"\text{a & b}",
            r"\text{a \\ b}",
            r"\text{\frac{a}{b}}",
            r"\text{\alpha}",
            r"\text{$x}",
            r"\text{\(x$}",
            r"\text{x",
            r"\text{\hphantom\textcolor{blue}{x}}",
            r"\text{\begin{matrix}x\end{matrix}}",
            r"\text{\'\alpha}",
        ],
    );
}

#[test]
fn an_environment_has_its_cells_and_its_end() {
    for (tex, right) in [
        (
            r"\begin{matrix}a&b\\[2pt]c&d\end{matrix}",
            r"\begin{matrix}a& b\mathclose{\rule[-0.56em]{0em}{0.56em}}\\ c& d\end{matrix}",
        ),
        (
            r"\begin{array}[t]{ c | c @{\,} r }\hline a\cline{1-2}\end{array}",
            r"\begin{array}{c|c@{\, }r}\hline a\cline{1-2}\end{array}",
        ),
        (
            r"\begin{alignat*}{2}a&=b\end{alignat*}",
            r"\begin{alignat*}{2}a& =b\end{alignat*}",
        ),
        (
            r"\begin{pmatrix*}[r]a\end{pmatrix*}",
            r"\begin{pmatrix*}[r]a\end{pmatrix*}",
        ),
        (
            r"\begin{Bsmallmatrix}a\end{Bsmallmatrix}",
            r"\left\lbrace \begin{smallmatrix}a\end{smallmatrix}\right\rbrace ",
        ),
        (r"\begin{equation}x\end{equation}", "{x}"),
        (
            r"\begin{eqnarray}[t]\hline y&=&[x]\\ \hdashline&&{}^2\end{eqnarray}",
            r"\begin{array}{rcl}\hline \displaystyle y& \displaystyle =& \displaystyle [x]\\ \hdashline & & \displaystyle {}^{2}\end{array}",
        ),
        (
            r"\begin{eqnarray*}y\end{eqnarray*}",
            r"\begin{array}{rcl}\displaystyle y\end{array}",
        ),
        (r"\substack{a\\b}", r"\substack{a\\ b}"),
        (r"a \\ b", r"a \\ b"),
        // A bracket that is no option.
        (r"a\\ [b]", r"a\\ \relax [b]"),
        (
            r"\begin{aligned}\relax[t]\end{aligned}",
            r"\begin{aligned}\relax [t]\end{aligned}",
        ),
        (
            r"\renewcommand{\arraystretch}{1.50}\begin{matrix}a\end{matrix}",
            r"\renewcommand{\arraystretch}{1.5}\begin{matrix}a\end{matrix}",
        ),
    ] {
        is_written(tex, right);
    }
    all_are(
        NotDrawn::Invalid,
        &[
            r"\begin{matrix}a\end{pmatrix}",
            r"\begin{eqnarray}a\end{array}",
            r"\begin{matrix}a",
            r"\begin{matrix}{a&b}\end{matrix}",
            r"\begin{matrix}\left(a&b\right)\end{matrix}",
            r"\begin{array}{p{1em}}a\end{array}",
            r"\begin{array}a\end{array}",
            r"\begin{array}{c}\cline{1-9999999999}\end{array}",
            r"\begin{tikzcd}a\end{tikzcd}",
            r"\begin{CD}a\end{CD}",
            r"\begin{matrix}a\\[1]b\end{matrix}",
            "a&b",
            r"{a\\b}",
            r"\end{matrix}",
        ],
    );
}

#[test]
fn columns_that_are_repeated_are_written_out() {
    let table = |columns: &str, rows: usize| {
        let rows = r"\\".repeat(rows - 1);
        written(&format!(r"\begin{{array}}{{{columns}}}{rows}\end{{array}}"))
    };
    for (columns, right) in [
        ("*{3}{c}", "ccc"),
        ("|*{2}{c|} r", "|c|c|r"),
        ("*2{ l @{\\,} }", "l@{\\, }l@{\\, }"),
        ("*{1}{c}*{ 2 }{r}", "crr"),
        ("*{4}{}c", "c"),
    ] {
        let right = format!(r"\begin{{array}}{{{right}}}\end{{array}}");
        assert_eq!(table(columns, 1), Ok(right), "{columns}");
    }
    for columns in [
        "*{0}{c}",
        "*{51}{c}",
        "*{9999999999}{c}",
        "*{x}{c}",
        "*{}{c}",
        "*{2}c",
        "*{2}",
        "*{2}{x}",
        "*{2}{*{2}{c}}",
    ] {
        assert_eq!(table(columns, 1), Err(NotDrawn::Invalid), "{columns}");
    }
    // They count as if they were written.
    assert!(table("*{50}{|c|}", 66).is_ok());
    assert_eq!(table("*{50}{|c|}", 67), Err(NotDrawn::TooLarge));
    let long = format!("*{{50}}{{{}}}", "c".repeat(1_000));
    assert_eq!(table(&long, 1), Err(NotDrawn::TooLarge));
}

/// As in LaTeX: the row has a depth of its own, and the length below that.
#[test]
fn a_length_after_a_row_is_a_strut_in_it() {
    for (tex, right) in [
        (
            r"a\\[1em]b",
            r"a\mathclose{\rule[-1.36em]{0em}{1.36em}}\\ b",
        ),
        (
            r"a\\*[10pt] b",
            r"a\mathclose{\rule[-1.36em]{0em}{1.36em}}\\ b",
        ),
        (r"a\\[0em]b", r"a\\ b"),
        (r"a\\[-1em]b", r"a\\ b"),
        (
            r"\renewcommand{\arraystretch}{2}a\\[1em]b",
            r"\renewcommand{\arraystretch}{2}a\mathclose{\rule[-1.72em]{0em}{1.72em}}\\ b",
        ),
    ] {
        is_written(tex, right);
    }
    all_are(NotDrawn::TooLarge, &[r"a\\[1000em]b", r"a\\[-1001em]b"]);
}

/// As amsmath has it.
#[test]
fn dots_before_an_operator_or_a_relation_are_in_the_middle() {
    for (tex, right) in [
        (r"a + \dots + b", r"a + \cdots + b"),
        (r"1, \dots, n", r"1, \ldots , n"),
        (r"a \dots", r"a \ldots "),
        (r"a = \dots = b", r"a = \cdots = b"),
        (r"a < \dots < b", r"a \lt \cdots \lt b"),
        (r"a \times \dots \times b", r"a \times \cdots \times b"),
        (r"a \to \dots \to b", r"a \to \cdots \to b"),
        (r"\dots \not= b", r"\cdots \not = b"),
        (r"\def\p{ +}\dots\p b", r"\cdots + b"),
        // One that is left out is not passed over.
        (r"\dots\nobreak + b", r"\ldots + b"),
        (r"{\dots}+b", r"{\ldots }+b"),
        (r"\text{a \dots + b}", r"\text{a \dots{} + b}"),
    ] {
        is_written(tex, right);
    }
}

/// Each row has it anew.
#[test]
fn only_signs_and_spaces_are_between_columns() {
    let table = |between: &str, rows: &str| {
        written(&format!(
            r"\begin{{array}}{{c@{{{between}}}c}}{rows}\end{{array}}"
        ))
    };
    for between in ["", r"\,", r"\;=\;", r"\hspace{1em}", r"\quad :"] {
        assert!(table(between, "a").is_ok(), "{between}");
    }
    for between in [
        r"\begin{array}{c}x\end{array}",
        r"\left(x\right)",
        r"\frac12",
        r"\text{x}",
        "{x}",
        "x^2",
        "x'",
        "&",
        r"\\",
    ] {
        assert_eq!(table(between, "a"), Err(NotDrawn::Invalid), "{between}");
    }
    let long = table(&"x".repeat(1_000), &r"a\\".repeat(20));
    assert_eq!(long, Err(NotDrawn::TooLarge));
}

#[test]
fn many_empty_cells_are_too_large() {
    let table = |across: usize, down: usize| {
        let (across, down) = ("&".repeat(across), r"\\".repeat(down));
        written(&format!(r"\begin{{matrix}}{across}{down}\end{{matrix}}"))
    };
    assert!(table(50, 50).is_ok());
    assert_eq!(table(1_000, 1_000), Err(NotDrawn::TooLarge));
}

/// The lines between columns count too: each is drawn anew for each row.
#[test]
fn the_cells_of_all_tables_are_counted_together() {
    let table = |lines: usize, rows: usize| {
        let (lines, rows) = ("|".repeat(lines), r"\\".repeat(rows));
        format!(r"\begin{{array}}{{{lines}c}}{rows}\end{{array}}")
    };
    let small = table(49, 19);
    assert!(written(&small.repeat(10)).is_ok());
    assert_eq!(written(&small.repeat(11)), Err(NotDrawn::TooLarge));
    let nested = format!(r"\begin{{matrix}}{}\end{{matrix}}", small.repeat(10));
    assert_eq!(written(&nested), Err(NotDrawn::TooLarge));
    assert_eq!(written(&table(10_000, 0)), Err(NotDrawn::TooLarge));
}

#[test]
fn chemistry_has_a_small_alphabet() {
    for tex in [
        r"\ce{2H2 + O2 -> 2H2O}",
        r"\ce{SO4^2- + ^{227}_{90}Th+}",
        r"\ce{A <=>[{heat}][x] B(aq) v}",
        r"\ce{A\bond{#}B}",
        r"\ce{\frac{1}{2}O2 ->[\Delta{}] CuSO4.5H2O}",
        r"\ce{A ->[\text{at 20}] B}",
    ] {
        is_written(tex, tex);
    }
    is_written(r"\ce{\Delta H}", r"\ce{\Delta{}H}");
    is_written(r"\def\a#1{\ce{#1}}\a{H2O}", r"\ce{H2O}");
    all_are(
        NotDrawn::Invalid,
        &[
            r"\ce{\ce{H2O}}",
            r"\ce{$x$}",
            r"\ce{\text{$x$}}",
            r"\ce{\text{\ce{x}}}",
            r"\ce{\sqrt{x}}",
            r"\ce{\bond{x}}",
            r"\ce{A & B}",
            r"\ce{\frac12}",
            r"\ce{{{{{{x}}}}}}",
            r"\def\a{H2O}\ce{\a}",
            r"\ce{å}",
            r"\ce{x",
            r"\ce x",
        ],
    );
}

#[test]
fn what_is_not_on_the_list_is_invalid() {
    all_are(
        NotDrawn::Invalid,
        &[
            r"\nosuch",
            r"\xm",
            r"\qty{1}{m}",
            r"\SI{1}{\metre}",
            r"\ketbra{a}{b}",
            r"\sine",
            r"\chemfig{A-B}",
            r"\pu{1 m}",
            r"\adjustlimits a_b c_d",
            r"\Aboxed{a}",
            r"\vdotswithin{=}",
            r"\mathchoice{a}{b}{c}{d}",
            r"\verb|x|",
            r"\csname frac\endcsname",
            r"\char`x",
            "\\\u{e000}",
            "x\u{e000}",
            "x\0",
            "\\",
            "x$y",
            "x#",
        ],
    );
}

#[test]
fn what_a_command_lacks_is_invalid() {
    all_are(
        NotDrawn::Invalid,
        &[
            r"\frac{a}",
            r"{\frac{a}}",
            "x^",
            "x^^a",
            r"\frac&b",
            r"\sqrt[3{x}",
            r"\left x\right)",
            r"\left(x",
            r"\right)",
            r"\middle|",
            r"\not",
            r"\not\frac12",
            r"\genfrac(){x}{}{a}{b}",
            r"\smash[x]{y}",
            r"\rule{1em}",
            r"\hspace",
            "{x",
            "x}",
        ],
    );
}

/// The ways round a scan of the author's text that a review found.
mod ways_round {
    use super::*;

    #[test]
    fn a_comment_does_not_join_the_halves_of_a_command() {
        let matrix = |leaf: &str| format!("\\substack{{\\xm%\nat{{{leaf}}}{{64}}{{64}}}}");
        all_are(
            NotDrawn::Invalid,
            &[
                &matrix(&matrix("xxxxxxxx")),
                "\\de%\nf\\a{\\a\\a}\\a",
                "\\le%\nt\\a\\b\\a",
                "\\chem%\nfig{A-B}",
            ],
        );
        // One that is a command without its other half.
        is_written("\\le%\nt", r"\le t");
    }

    #[test]
    fn columns_are_not_repeated() {
        let columns = format!("{}|{}", "*{9999999999}{".repeat(5), "}".repeat(5));
        let table = format!(r"\begin{{array}}{{{columns}c}}x\end{{array}}");
        assert_eq!(written(&table), Err(NotDrawn::Invalid));
    }

    #[test]
    fn a_macro_as_an_argument_brings_no_chemistry_into_chemistry() {
        let macros = r"\def\w#1#2{#1{\frac{\frac{#2}{}}{}}}\def\a#1{\ce{#1}}";
        all_are(
            NotDrawn::Invalid,
            &[
                &format!(r"{macros}\w{{\a}}{{\w{{\a}}{{x}}}}"),
                &format!("{}x{}", r"\ce{\frac{".repeat(280), "}{}}".repeat(280)),
                &format!(r"\pu{{{}}}", "/".repeat(4000)),
            ],
        );
    }

    #[test]
    fn what_writes_its_argument_twice_is_not_on_the_list() {
        let nested = |open: &str, close: &str| {
            assert_eq!(
                written(&format!("{}x{}", open.repeat(20), close.repeat(20))),
                Err(NotDrawn::Invalid)
            );
        };
        nested(r"\adjustlimits a_{", "}b_c");
        nested(r"\Aboxed{", "}");
    }

    /// The library writes `\sin` for `\sine`: no definition gets to it.
    #[test]
    fn a_command_defined_anew_is_put_in_here() {
        is_written(r"\def\sin{\alpha}\sin", r"\alpha ");
        is_written(r"\renewcommand{\mathbb}[1]{\mathbf{#1}}\R", r"\mathbf{R}");
        all_are(
            NotDrawn::Invalid,
            &[
                r"\def\sin{\substack{xxx\sine\sine}}\sine",
                r"\renewcommand{\mathbb}[1]{\R\R}\R",
            ],
        );
    }

    #[test]
    fn no_arrow_is_cut_out_of_a_diagram() {
        all_are(
            NotDrawn::Invalid,
            &[r"\begin{tikzcd}\xm\arrow[r]at{x}{64}{64}&b\end{tikzcd}"],
        );
    }

    #[test]
    fn a_style_is_written_once_however_often_it_is_asked_for() {
        let colours = r"\textcolor{red}{x}".repeat(150);
        let text = written(&format!(r"\text{{{}{colours}}}", r"\bf".repeat(300))).unwrap();
        let once = r"\ensuremath{\textcolor{red}{\text{\textbf{x}}}}";
        assert_eq!(text.len(), r"\text{}".len() + 150 * once.len());
    }
}

#[test]
fn macros_as_people_write_them_are_put_in() {
    for (tex, right) in [
        (
            r"\newcommand{\half}{\frac{1}{2}}\half + \half",
            r"\frac{1}{2}+ \frac{1}{2}",
        ),
        (
            r"\newcommand\v[1]{\mathbf{#1}}\v x \v{y}",
            r"\mathbf{x} \mathbf{y}",
        ),
        (
            r"\newcommand*\p[2][x]{(#1, #2)} \p{a} + \p[y]{b}",
            "(x, a) + (y, b)",
        ),
        (
            r"\DeclareMathOperator*{\Max}{arg\,max} \Max_x",
            r"\operatorname*{arg\,max}_{x}",
        ),
        (
            r"\DeclareMathOperator \sgn {sgn}\sgn x",
            r"\operatorname{sgn}x",
        ),
        (r"\providecommand{\d}{\mathrm{d}} \d x", r"\mathrm{d}x"),
        (r"\providecommand{\sin}{x}\sin", r"\sin "),
        (r"\def\f #1#2{#2 #1}\f{a}{b}", "b a"),
        (r"\def\a{\b}\def\b{x}\a", "x"),
        (r"\newcommand{\sq}[1]{#1 #1}\sq{\sq{x}}", "x x x x"),
        (r"\def\m{{\color{#123456}x}}\m", r"{\color{#123456}x}"),
        (r"\def\a{}x\a\a", "x"),
        (r"\gdef\a{x}\global\def\b#1{#1y}\a\b\a", "xxy"),
        (r"\let\eps\varepsilon \eps > 0", r"\varepsilon \gt 0"),
        (r"\let\phi=\varphi\phi", r"\varphi "),
        // It takes what the command takes.
        (r"\let \f = \frac x^\f12", r"x^{\frac{1}{2}}"),
        (r"\let\h\ce\h{H2O}", r"\ce{H2O}"),
        (r"\let\t\text\t{a $x$}", r"\text{a \ensuremath{x}}"),
        (r"\let\l\left\l(x\right)", r"\left(x\right)"),
        (r"\let\o\{\o x", r"\lbrace x"),
        (r"\newcommand{\p}[2][x]{(#1,#2)}\let\q\p\q[y]{z}", "(y,z)"),
        (
            r"\require{mhchem} \require{cancel}\cancel{x}",
            r"\cancel{x}",
        ),
    ] {
        is_written(tex, right);
    }
}

#[test]
fn a_definition_that_is_more_than_an_abbreviation_is_invalid() {
    all_are(
        NotDrawn::Invalid,
        &[
            // Twice, after its use, or within something.
            r"\def\a{x}\def\a{y}\a",
            r"\vec{a}\renewcommand{\vec}[1]{#1}",
            r"\def\a{\def\b{x}}\a\b",
            r"{\def\a{x}\a}",
            r"\text{\def\a{x}}",
            // Not in order, more than nine, or with something between them.
            r"\def\a#2{x}\a{x}",
            r"\newcommand{\a}[10]{x}",
            r"\newcommand{\a}[x]{x}",
            r"\def\a#1.{x}\a b.",
            // No name.
            r"\def\\{x}",
            r"\newcommand{a}{x}",
            r"\newcommand{\a\b}{x}",
            r"\def",
            r"\def\a",
            r"\def\a#",
            // The other definitions.
            r"\edef\a{x}\a",
            // Of no command, or without end.
            r"\let\a x",
            r"\let\a==",
            r"\let\a{\b}",
            r"\let{\a}\alpha",
            r"\let\a",
            r"\let\a\def",
            r"\let\a\nosuch \a",
            r"\let\a\a x",
            r"\let\a\b\let\b\a x",
            r"\let\old\vec\renewcommand{\vec}[1]{\old{#1}}\vec{x}",
            r"\let\a\beta\let\a\gamma \a",
            r"{\let\a\beta}",
            r"\global x",
            r"\global\newcommand{\a}{x}",
            r"\newenvironment{e}{x}{y}\begin{e}\end{e}",
            r"\DeclarePairedDelimiter{\abs}{|}{|}\abs{x}",
            r"\renewcommand{\arraystretch}{x}",
            // Without end.
            r"\def\a{\a}\a",
            r"\def\a{x\b}\def\b{\a}\a",
            r"\newcommand{\a}[1]{\a{#1#1}}\a{x}",
            r"\newcommand{\a}[1][\a]{x}\a",
            // Without what it is given.
            r"\def\a#1{x}\a",
        ],
    );
}

#[test]
fn macros_that_grow_too_much_are_too_large() {
    for tex in [
        r"\newcommand{\a}[1]{\frac{#1}{#1}}".to_owned()
            + &r"\a{".repeat(40)
            + "x"
            + &"}".repeat(40),
        // Written, it would be nothing: the steps count too.
        r"\def\a#1{#1{#1}}\a\a".to_owned(),
        format!(
            r"\def\a{{}}\def\b{{{}}}\def\c{{{}}}{}",
            r"\a".repeat(500),
            r"\b".repeat(500),
            r"\c".repeat(500)
        ),
        format!(r"\def\a{{{}}}{}", "x".repeat(2000), r"\a".repeat(20)),
    ] {
        assert_eq!(written(&tex), Err(NotDrawn::TooLarge), "{tex}");
    }
}

/// One that is as long as a formula may be is written, with ordinary macros.
#[test]
fn an_ordinary_formula_of_four_kilobytes_is_not_too_large() {
    let macros = r"\newcommand{\norm}[1]{\left\lVert #1 \right\rVert}\newcommand{\R}{\mathbb{R}}";
    let row = r"\norm{x_i - y_i}^2 &\le \frac{1}{2}\alpha_i + \sum_{j \in \R} w_{ij} \\ ";
    let rows = row.repeat((3_900 - macros.len()) / row.len());
    let tex = format!(r"{macros}\begin{{aligned}}{rows}\end{{aligned}}");
    assert!(tex.len() > 3_800);
    assert!(written(&tex).is_ok());
}

#[test]
fn what_is_in_each_other_has_a_depth() {
    for (open, close) in [
        ("{", "}"),
        (r"\hat ", ""),
        (r"\hat{", "}"),
        ("x^{", "}"),
        (r"\left(", r"\right)"),
        (r"\begin{matrix}", r"\end{matrix}"),
        (r"\text{$", "$}"),
        (r"\text{{", "}}"),
        (r"\text\textbf ", ""),
        (r"\substack{", "}"),
        (r"\text{\fbox{$", "$}}"),
        (r"\text{\textcolor{red}{", "}}"),
    ] {
        let nested =
            |levels: usize| written(&format!("{}x{}", open.repeat(levels), close.repeat(levels)));
        assert!(nested(15).is_ok(), "{open}");
        assert_eq!(nested(70), Err(NotDrawn::Invalid), "{open}");
    }
}

/// Every name that the list has, in a text that may be right.
fn words() -> impl Strategy<Value = String> {
    let commands: Vec<String> = list::commands()
        .map(|(name, _)| format!(r"\{name}"))
        .chain(list::MACROS.iter().map(|(name, ..)| format!(r"\{name}")))
        .chain(
            list::environments()
                .flat_map(|(name, _)| [format!(r"\begin{{{name}}}"), format!(r"\end{{{name}}}")]),
        )
        .collect();
    let texts = [list::TEXT_SIGNS, list::TEXT_ACCENTS, list::CHEMISTRY];
    let within: Vec<String> = texts
        .iter()
        .flat_map(|names| names.split_whitespace())
        .map(|name| format!(r"\{name}"))
        .collect();
    let plain = [
        "x",
        "12",
        ",",
        " ",
        "\n",
        "%\n",
        "[",
        "]",
        "[t]",
        "{",
        "}",
        "{x}",
        "{x}{y}",
        "{1em}",
        "{red}",
        "{l|c}",
        "{2}",
        "^",
        "_",
        "&",
        r"\\",
        r"\\[1em]",
        "$",
        "$x$",
        "'",
        "*",
        "<",
        "~",
        r"\{",
        r"\}",
        r"\&",
        r"\$",
        r"\|",
        r"\(",
        r"\)",
        r"\ ",
        r"\right)",
        r"\middle|",
        r"\hline",
        r"\cline{1-2}",
        r"\text{",
        r"\ce{",
        r"\ce{H2O}",
        r"\left(",
        r"\a",
        r"\def\a{x}",
        r"\newcommand{\b}[1]{#1+#1}",
        r"\b",
        r"\let\e\frac",
        r"\let\e=\b",
        r"\e",
        r"\gdef\g#1{#1}",
        r"\g",
        "{c*{3}{c|}}",
        r"\dots",
        "+",
        "é",
    ];
    let word = prop_oneof![
        3 => prop::sample::select(commands),
        1 => prop::sample::select(within),
        5 => prop::sample::select(plain.to_vec()).prop_map(str::to_owned),
    ];
    prop::collection::vec(word, 0..12).prop_map(|words| words.concat())
}

/// Pieces that are right by themselves, in each other and beside each other.
fn right() -> impl Strategy<Value = String> {
    let leaf = prop::sample::select(vec![
        "x",
        "12",
        "[y]",
        "a_1^2",
        r"\alpha",
        r"\,",
        r"\{",
        r"\&",
        r"\R",
        r"\ce{H2O}",
        "'",
        r"\hspace{1em}",
        r"\text{ a \& \textbf{b} $c$}",
        r"\color{red}",
        r"\big[",
        "<",
        "*",
        "%\n",
        r"\url{a_b}",
        r"\relax",
        r"\not=",
        r"\dots",
        "+",
        r"\require{x}",
    ]);
    leaf.prop_map(str::to_owned)
        .prop_recursive(4, 24, 3, |inner| {
            let around = prop::sample::select(vec![
                ("{", "}"),
                ("x^", ""),
                (r"\frac{", "}2"),
                (r"\sqrt[{", "}]{x}"),
                (r"\sqrt[", "]{x}"),
                (r"\left[", r"\right."),
                (r"\text{\it a$", "$ b}"),
                (r"\begin{aligned}", r"\\[1em]\end{aligned}"),
                (r"\begin{matrix}a&", r"\\\end{matrix}"),
                (r"\begin{array}{c}\hdashline", r"\end{array}"),
                (r"\begin{array}{|*{2}{c|}}a&", r"\\[2pt]&b\end{array}"),
                (r"\begin{eqnarray}a&", r"&b\\[1em]&\end{eqnarray}"),
                (r"\textcolor{blue}{", "}"),
                (r"\operatorname{", "}"),
                (r"\fbox{a$", "$}"),
            ]);
            prop_oneof![
                (around, inner.clone()).prop_map(|((open, close), x)| format!("{open}{x}{close}")),
                prop::collection::vec(inner, 2..4).prop_map(|all| all.concat()),
            ]
        })
}

/// The commands that are written and not on the list.
const WRITTEN: [&str; 9] = [
    "\\",
    "hline",
    "hdashline",
    "cline",
    "end",
    "middle",
    "right",
    " ",
    "bond",
];

/// What holds of all that is written.
fn holds(tex: &str) -> Result<(), TestCaseError> {
    let Ok(once) = written(tex) else {
        return Ok(());
    };
    prop_assert!(once.len() <= MAX_WRITTEN);
    prop_assert_eq!(written(&once), Ok(once.clone()), "{:?}", tex);
    prop_assert!(!once.contains('$'), "{:?}", once);
    let mut depth = 0_i32;
    for token in tokens::tokens(&once).unwrap() {
        match token {
            Token::Open => depth += 1,
            Token::Close => depth -= 1,
            Token::Command(name) => {
                let texts = [list::TEXT_SIGNS, list::TEXT_ACCENTS, list::CHEMISTRY];
                let mut texts = texts.iter().flat_map(|names| names.split_whitespace());
                let known = list::command(name).is_some()
                    || WRITTEN.contains(&name)
                    || texts.any(|known| known == name)
                    || "&;:!".contains(name);
                prop_assert!(known, "{} in {:?}", name, once);
            }
            _ => {}
        }
        prop_assert!(depth >= 0, "{:?}", once);
    }
    prop_assert_eq!(depth, 0, "{:?}", once);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn what_is_written_reads_back_as_the_same_pieces(tex in words()) {
        holds(&tex)?;
    }

    #[test]
    fn a_right_formula_is_written_and_reads_back_as_the_same_pieces(tex in right()) {
        holds(&tex)?;
    }

    #[test]
    fn any_text_gives_an_answer(tex in any::<String>()) {
        holds(&tex)?;
    }

    /// A letter never becomes a part of the command before it.
    #[test]
    fn no_letter_joins_a_command(
        name in prop::sample::select(list::commands().map(|(name, _)| name).collect::<Vec<_>>()),
        parted in prop::sample::select(vec![" ", "%\n", "{}", "\n"]),
        letters in "[a-z]{1,4}",
    ) {
        if let Ok(once) = written(&format!(r"\{name}{parted}{letters}{{x}}{{y}}{{z}}")) {
            let all = tokens::tokens(&once).unwrap();
            let joined = |token: &Token| matches!(token, Token::Command(found)
                if found.starts_with(name) && found.ends_with(&letters) && *found != name);
            prop_assert!(!all.iter().any(joined), "{:?}", once);
        }
    }
}
