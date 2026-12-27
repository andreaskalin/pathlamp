//! The TeX of a formula has the token classes of LaTeX, by the document's
//! highlighting job (markdown 6, tex-colours): what the job publishes for a
//! formula of any form in any place is what it publishes for the same TeX
//! between dollar signs in a fence of `latex`, and its marks, and what a
//! container puts before its lines, have none.

#[path = "../../../test-support/tex_classes.rs"]
mod tex_classes;

use std::ops::Range;
use std::sync::mpsc::Receiver;

use pathlamp_command::Event;
use pathlamp_core::Session;
use serde_json::{Value, json};
use tex_classes::{Reader, told};

/// TeX on one line, of all that the highlighter tells apart.
const TEX: [&str; 9] = [
    r"\frac{a}{b} + x_1^2 = 3.5",
    r"\text{if } x_2 > 1",
    r"\begin{matrix} 1 & 2 \\ 3 & 4 \end{matrix}",
    r"\sum_{i=0}^{n} \alpha_i \left( x \right) \mathbb{R} \, \{ \}",
    r"a \$ 5 + 1",
    r"\label{eq:1} \tag{2}",
    "漢字_1 + 😀^2 e\u{301}_3",
    "[1,2]",
    "x",
];

/// TeX on several lines.
const LINES: [&str; 3] = [
    "\\begin{cases}\nx_1 & 1 \\\\\ny & 2 % why 3\n\\end{cases} + 1",
    "a_1 +\nb^2",
    "\\text{if\nso} 1 +\n2",
];

/// The job of `md` gives the classes of each of `formulas`, what is written
/// and its TeX, and no others.
#[track_caller]
fn assert_classes(reader: &mut Reader, md: &str, formulas: &[(&str, &str)]) {
    let expected = reader.formulas(md, formulas);
    let found = reader.tokens(md);
    assert_eq!(told(md, &found), told(md, &expected), "{md}");
}

/// `text` with `first` before its first line and `next` before the others.
fn under(text: &str, first: &str, next: &str) -> String {
    format!("{first}{}", text.replace('\n', &format!("\n{next}")))
}

/// The open question of the story: without its dollar signs TeX would have
/// the classes of text, where a number and an operator are none.
#[test]
fn the_classes_are_those_of_mathematics() {
    let md = "a $\\frac{a}{b} + x_1^2 = 3$ b\n";
    let expected = [
        "3 \"\\\\frac\" token.function",
        "15 \"+\" token.operator",
        "18 \"_\" token.operator",
        "19 \"1\" token.number",
        "20 \"^\" token.operator",
        "21 \"2\" token.number",
        "23 \"=\" token.operator",
        "25 \"3\" token.number",
    ];
    assert_eq!(told(md, &Reader::default().tokens(md)), expected);
}

#[test]
fn each_form_of_a_formula_has_the_classes_of_a_latex_fence() {
    let mut reader = Reader::default();
    for tex in TEX.iter().chain(&LINES) {
        for (open, close) in [("$", "$"), ("$$", "$$"), ("$`", "`$"), ("$``", "``$")] {
            let written = format!("{open}{tex}{close}");
            let md = format!("so {written} is it\n");
            assert_classes(&mut reader, &md, &[(&written, tex)]);
        }
        for (open, close) in [
            ("$$", "$$"),
            ("$$\n", "\n$$"),
            ("```math\n", "\n```"),
            ("~~~~ math more\n", "\n~~~~~"),
        ] {
            let written = format!("{open}{tex}{close}");
            let md = format!("before\n\n{written}\n\nafter\n");
            assert_classes(&mut reader, &md, &[(&written, tex)]);
        }
    }
}

/// A `$` within a `$$…$$` does not end it.
#[test]
fn tex_with_dollar_signs_of_its_own_is_mathematics_to_its_end() {
    let mut reader = Reader::default();
    let tex = "\\text{for $x_1$ or 5} + 2";
    for (open, close) in [("$$", "$$"), ("$$\n", "\n$$"), ("```math\n", "\n```")] {
        let written = format!("{open}{tex}{close}");
        assert_classes(&mut reader, &format!("{written}\n"), &[(&written, tex)]);
    }
    let within = "a $x_1$ b_2";
    let written = format!("$$\n{within}\n$$");
    assert_classes(&mut reader, &format!("{written}\n"), &[(&written, within)]);
}

/// An empty line within it, and one that is only blanks.
#[test]
fn a_fence_with_empty_lines_has_the_classes_on_all_its_lines() {
    let tex = "x_1\n\n\\text{a\n  \n1} + y^2";
    let written = format!("```math\n{tex}\n```");
    let mut reader = Reader::default();
    assert_classes(&mut reader, &format!("{written}\n"), &[(&written, tex)]);
    let open = format!("a\n\n```math\n{tex}\n");
    assert_classes(&mut reader, &open, &[(&open[3..open.len() - 1], tex)]);
}

#[test]
fn a_formula_has_its_classes_wherever_it_is() {
    let mut reader = Reader::default();
    for tex in TEX {
        let f = format!("${tex}$");
        for md in [
            format!("# On {f} now\n"),
            format!("On {f}\n===\n"),
            format!("- one\n  1. {f}\n"),
            format!("- [x] {f} done\n"),
            format!("> > {f}\n"),
            format!("> [!NOTE]\n> {f}\n"),
            format!("a[^n]\n\n[^n]: {f}\n"),
            format!("*so **{f}** is*\n"),
            format!("~~{f}~~\n"),
            format!("[to {f}](u)\n"),
            format!("| {f} | b |\n|---|---|\n| c | d |\n"),
            format!("> | a | b |\n> |---|---|\n> | c | {f} |\n"),
            format!("---\nt: 1\n---\n\n<p>\n\n{f}\n"),
        ] {
            assert_classes(&mut reader, &md, &[(&f, tex)]);
        }
    }
}

/// In a cell a bar is written with a backslash that is not of the TeX.
#[test]
fn an_escaped_bar_in_a_cell_is_a_bar_of_the_tex() {
    let mut reader = Reader::default();
    for (written, tex) in [
        (r"$a\|b_1$", "a|b_1"),
        (r"$P(A\|B) = 0.5\|1$", "P(A|B) = 0.5|1"),
        (r"$\left\|漢_1\right\|^2$", r"\left|漢_1\right|^2"),
        (r"$$x\|y^2$$", "x|y^2"),
    ] {
        let md = format!("| a | b |\n|---|---|\n| {written} | $c_1$ |\n");
        assert_classes(&mut reader, &md, &[(written, tex), ("$c_1$", "c_1")]);
    }
    // Out of a table it is a command.
    let written = r"$\|x\|_1$";
    assert_classes(&mut reader, written, &[(written, r"\|x\|_1")]);
}

/// The TeX goes on, on the next line, as if nothing were between.
#[test]
fn what_is_before_the_lines_of_a_formula_has_no_class() {
    let mut reader = Reader::default();
    for tex in LINES {
        let forms = [
            format!("a ${tex}$ b"),
            format!("$${tex}$$"),
            format!("$$\n{tex}\n$$"),
            format!("```math\n{tex}\n```"),
        ];
        for form in forms {
            for (first, next) in [
                ("> ", "> "),
                ("> ", ">"),
                ("- ", "  "),
                ("> 1. > ", ">    > "),
            ] {
                let formula = form.trim_start_matches("a ").trim_end_matches(" b");
                let written = under(formula, "", next);
                let md = under(&form, first, next) + "\n";
                assert_classes(&mut reader, &md, &[(&written, tex)]);
            }
        }
    }
}

#[test]
fn line_endings_of_two_characters_have_no_class() {
    let mut reader = Reader::default();
    for tex in LINES {
        for form in [
            format!("a ${tex}$ b\n"),
            format!("> $$\n> {}\n> $$\n", tex.replace('\n', "\n> ")),
            format!("```math\n{tex}\n```\n"),
        ] {
            let md = form.replace('\n', "\r\n");
            let trimmed = form.trim_matches(['a', 'b', ' ', '\n', '>']);
            let written = trimmed.replace('\n', "\r\n");
            assert_classes(&mut reader, &md, &[(&written, tex)]);
        }
    }
}

/// TeX that is not finished, by an open brace, a comment or `\verb`, has its
/// own classes, and what comes after it has those it has alone.
#[test]
fn a_formula_that_is_not_finished_changes_nothing_after_it() {
    let mut reader = Reader::default();
    for tex in [
        r"\frac{a_1}{b",
        r"\text{a",
        r"\begin{cases} 1",
        "x_1 % why",
        r"\verb|a",
        r"\left[ 1",
        r"x\\",
    ] {
        let forms = [
            format!("${tex}$ and"),
            format!("$`{tex}`$ and"),
            format!("$${tex}$$\n\n"),
            format!("$$\n{tex}\n$$\n\n"),
            format!("```math\n{tex}\n```\n"),
        ];
        for form in forms {
            let written = form.trim_end_matches(" and").trim_end();
            let md = format!("{form} $b_1 + 2$ 3 = 4 $`c^3`$\n\n5 + 6 $d_7$\n");
            let formulas = [
                (written, tex),
                ("$b_1 + 2$", "b_1 + 2"),
                ("$`c^3`$", "c^3"),
                ("$d_7$", "d_7"),
            ];
            assert_classes(&mut reader, &md, &formulas);
        }
    }
}

/// A document of formulas and code keeps the classes of each: they come from
/// one job, and a formula stands between the lines of no code.
#[test]
fn formulas_and_code_have_their_own_classes_in_one_document() {
    let mut reader = Reader::default();
    let code = "```rust\nfn main() { let s = \"$x_1$\"; }\n```\n";
    let md = format!("a $x_2 + 1$ b\n\n{code}\nc $y^3$\n\n{code}\n$$\nz_4\n$$\n");
    let of_code = reader.tokens(code);
    assert!(!of_code.is_empty(), "the premise");
    let formulas = [
        ("$x_2 + 1$", "x_2 + 1"),
        ("$y^3$", "y^3"),
        ("$$\nz_4\n$$", "z_4"),
    ];
    let mut expected = reader.formulas(&md, &formulas);
    for (start, _) in md.match_indices(code) {
        expected.extend(
            of_code
                .iter()
                .map(|(at, class)| (start + at, class.clone())),
        );
    }
    assert_eq!(told(&md, &reader.tokens(&md)), told(&md, &expected));
}

fn text(of: &str, times: usize) -> String {
    of.repeat(times)
}

#[test]
fn a_formula_of_100_kb_has_its_classes_to_its_end() {
    let line = "x_1 + \\alpha^2 = 3 \\\\\n";
    let tex = text(line, 100_000 / line.len());
    let tex = tex.trim_end();
    for (open, close) in [("$$\n", "\n$$"), ("```math\n", "\n```")] {
        let md = format!("a\n\n{open}{tex}{close}\n\nb $c_1$\n");
        let start = md.find(tex).unwrap();
        let published = published(&md, None);
        let of = |within: Range<usize>| -> Vec<(usize, &str)> {
            let tokens = published.tokens.iter();
            tokens
                .filter(|(range, _)| within.contains(&range.start))
                .map(|(range, class)| (range.start - within.start, class.as_str()))
                .collect()
        };
        let one = [
            (1, "token.operator"),
            (2, "token.number"),
            (4, "token.operator"),
            (6, "token.keyword"),
            (12, "token.operator"),
            (13, "token.number"),
            (15, "token.operator"),
            (17, "token.number"),
            (19, "token.constant"),
        ];
        let lines = tex.len() / line.len();
        for n in [0, 1, lines / 2, lines] {
            let start = start + n * line.len();
            assert_eq!(
                of(start..start + line.len() - 1),
                one,
                "line {n} of {lines}"
            );
        }
        let after = md.find("$c_1$").unwrap();
        let expected = [(2, "token.operator"), (3, "token.number")];
        assert_eq!(of(after..md.len()), expected);
    }
}

/// A line of TeX that is over the bound on long lines is given to no
/// highlighter, as a line of code is not, and the rest is as ever.
#[test]
fn a_line_of_tex_of_100_kb_is_guarded_as_one_of_code_is() {
    let mut reader = Reader::default();
    let long = text("x_1 + ", 100_000 / 6) + "y";
    for form in [
        format!("$${long}$$"),
        format!("$$\n{long}\n$$"),
        format!("```math\n{long}\n```"),
        format!("so ${long}$"),
    ] {
        let md = format!("a $b_1$\n\n{form}\n\nc $d_2$\n");
        assert_classes(&mut reader, &md, &[("$b_1$", "b_1"), ("$d_2$", "d_2")]);
    }
}

/// It is the TeX that may not be long: a paragraph on one long line has
/// colours in its formulas.
#[test]
fn a_formula_in_a_long_line_has_its_classes() {
    let mut reader = Reader::default();
    let words = text("word ", 5_000);
    let md = format!("{words}$a_1$ {words}$b_2$\n");
    assert_classes(&mut reader, &md, &[("$a_1$", "a_1"), ("$b_2$", "b_2")]);
}

/// What the job of a document published.
struct Published {
    tokens: Vec<(Range<usize>, String)>,
    /// The first and the last line of each event, in their order.
    lines: Vec<(usize, usize)>,
    jobs: usize,
}

/// Highlights the file `md` in a new session, nearest the lines `viewport`.
fn published(md: &str, viewport: Option<Range<usize>>) -> Published {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-highlight-formulas-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, md).unwrap();
    let mut session = Session::new();
    let path = path.to_str().unwrap();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let events: Receiver<Event> = session
        .registry()
        .bus()
        .subscribe_in_process("doc.progressed");
    let job = session.highlight(None, viewport).unwrap().job;
    session.wait_job(&job, None).unwrap();
    let number = |value: &Value| usize::try_from(value.as_u64().unwrap()).unwrap();
    let mut tokens = Vec::new();
    let mut lines = Vec::new();
    for event in events.try_iter() {
        assert_eq!(event.data["job"], job.as_str());
        let progress = &event.data["progress"];
        lines.push((
            number(&progress["first_line"]),
            number(&progress["last_line"]),
        ));
        for token in progress["tokens"].as_array().unwrap() {
            let range = number(&token["start"])..number(&token["end"]);
            tokens.push((range, token["class"].as_str().unwrap().to_owned()));
        }
    }
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    let jobs = jobs["jobs"].as_array().unwrap().iter();
    Published {
        tokens,
        lines,
        jobs: jobs.filter(|job| job["command"] == "doc.highlight").count(),
    }
}

/// What is read has its colours first, whatever the forms.
#[test]
fn the_formulas_near_the_viewport_come_first_of_2000() {
    let forms = [
        "so $x_1$ is\n\n",
        "$$\ny_2\n$$\n\n",
        "```math\nz_3\n```\n\n",
    ];
    let md: String = (0..2_000).map(|n| forms[n % 3]).collect();
    let line_of = |at: usize| md[..at].matches('\n').count() + 1;
    let viewport = 5_001..5_041;
    let published = published(&md, Some(viewport.clone()));
    assert_eq!(published.jobs, 1);
    let underscores = published
        .tokens
        .iter()
        .filter(|(range, _)| md[range.clone()] == *"_");
    assert_eq!(underscores.count(), 2_000, "all have their classes");
    let near = |&(first, last): &(usize, usize)| first < viewport.end && viewport.start <= last;
    let after = published.lines.iter().skip_while(|lines| near(lines));
    assert!(near(&published.lines[0]), "{:?}", published.lines[0]);
    assert!(
        after.clone().all(|lines| !near(lines)),
        "lines of the viewport come after others"
    );
    let first = &published.tokens[0].0;
    let line = line_of(first.start);
    // An event may have more than the viewport, but no more than one of code.
    assert!(
        line + 500 > viewport.start && line < viewport.end + 500,
        "{line}"
    );
}
