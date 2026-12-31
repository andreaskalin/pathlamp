//! Formulas in the document model (markdown 6, formulas-in-the-model): each
//! form has its kind, its TeX and its exact place, wherever it stands, and
//! holds what is written.
//!
//! Blanks and line endings at the ends of a formula's TeX mean nothing in
//! TeX: whether `tex` has them is not said here.

#[path = "common/formulas.rs"]
mod formulas;

use formulas::{Found, doc, found};
use pathlamp_model::{Block, BlockKind, Document, SpanKind};
use pathlamp_text::{WidthOptions, width_of};

/// The only formula of `md`, which must be `source`, the first such text in
/// `md`, and have the TeX `tex`.
fn only(md: &str, source: &str, tex: &str) -> (Document, Found) {
    let doc = doc(md);
    let mut formulas = found(&doc.blocks);
    assert_eq!(formulas.len(), 1, "formulas of {md:?}: {formulas:?}");
    let formula = formulas.remove(0);
    let start = md.find(source).expect("the test's formula");
    let end = start + source.len();
    let at = |offset| doc.text.offset_to_pos(offset).unwrap();
    assert_eq!(formula.source.start, at(start), "{md:?}");
    assert_eq!(formula.source.end, at(end), "{md:?}");
    assert_eq!(formula.tex.trim(), tex, "{md:?}");
    (doc, formula)
}

/// [`only`], a `math` span.
fn span(md: &str, source: &str, tex: &str) -> (Document, Found) {
    let (doc, formula) = only(md, source, tex);
    assert!(!formula.block, "a block: {md:?}");
    (doc, formula)
}

/// [`only`], a `math` block.
fn block(md: &str, source: &str, tex: &str) -> (Document, Found) {
    let (doc, formula) = only(md, source, tex);
    assert!(formula.block, "a span: {md:?}");
    (doc, formula)
}

/// What the leaves of `formula` hold: texts as they are in the file and soft
/// breaks, from the start of the formula to its end, with nothing between
/// two of them but `between`.
fn written(doc: &Document, formula: &Found, between: &str) -> String {
    let text = doc.text.text();
    let mut at = formula.source.start.offset;
    let mut out = String::new();
    for leaf in &formula.leaves {
        let (start, end) = (leaf.source.start.offset, leaf.source.end.offset);
        assert!(leaf.children.is_empty() && leaf.link.is_none(), "{leaf:?}");
        assert!(["", between].contains(&&text[at..start]), "{leaf:?}");
        match leaf.kind {
            SpanKind::Text => assert_eq!(leaf.text, text[start..end]),
            SpanKind::Break => assert!(leaf.is_soft_break(), "{leaf:?}"),
            _ => panic!("no leaf of a formula: {leaf:?}"),
        }
        out.push_str(&leaf.text);
        at = end;
    }
    assert_eq!(at, formula.source.end.offset, "{formula:?}");
    out
}

#[test]
fn one_dollar_sign_on_each_side_is_a_span() {
    span("a $x^2$ b", "$x^2$", "x^2");
    span("$x$", "$x$", "x");
    span("日本 $f(日)$, b", "$f(日)$", "f(日)");
}

#[test]
fn two_dollar_signs_with_something_beside_them_are_a_span() {
    span("a $$x^2$$", "$$x^2$$", "x^2");
    span("$$x^2$$.", "$$x^2$$", "x^2");
}

#[test]
fn dollar_signs_round_backticks_are_a_span() {
    span("a $`x^2`$ b", "$`x^2`$", "x^2");
    span("$`x`$", "$`x`$", "x");
    span("a $``x`y``$ b", "$``x`y``$", "x`y");
}

#[test]
fn a_math_span_has_its_class() {
    for md in ["a $x$ b", "a $$x$$ b", "a $`x`$ b"] {
        let doc = doc(md);
        let math = |span: &&pathlamp_model::Span| span.kind == SpanKind::Math;
        let span = doc.blocks[0].spans.iter().find(math);
        let span = span.unwrap_or_else(|| panic!("no formula in {md:?}"));
        assert_eq!(span.class.as_deref(), Some("math.inline"), "{md:?}");
        assert_eq!(span.text, "", "a container has no text");
    }
}

#[test]
fn two_dollar_signs_alone_in_their_paragraph_are_a_block() {
    let (_, formula) = block("a\n\n$$x^2$$\n\nb\n", "$$x^2$$", "x^2");
    assert_eq!(formula.fence, None);
    block("$$\nx^2\n$$\n", "$$\nx^2\n$$", "x^2");
    let lines = "$$\na = b \\\\\nc\n$$";
    block(lines, lines, "a = b \\\\\nc");
    block("- a\n\n  $$x$$\n", "$$x$$", "x");
    block("- [ ] $$x$$\n", "$$x$$", "x");
    block("> $$x$$\n", "$$x$$", "x");
    block("> [!TIP]\n> $$x$$\n", "$$x$$", "x");
    block("a[^n]\n\n[^n]: $$x$$\n", "$$x$$", "x");
}

#[test]
fn a_math_fence_is_a_block_with_its_fence() {
    let (_, formula) = block("a\n\n```math\nx^2\n```\n\nb", "```math\nx^2\n```", "x^2");
    assert_eq!(formula.fence.as_deref(), Some("```"));
    let (_, formula) = block("~~~~math\nx\ny\n~~~~", "~~~~math\nx\ny\n~~~~", "x\ny");
    assert_eq!(formula.fence.as_deref(), Some("~~~~"));
    block(
        "> ```math\n> x\n> y\n> ```",
        "```math\n> x\n> y\n> ```",
        "x\ny",
    );
    block(
        "- a\n\n  ```math\n  $x$\n  ```\n",
        "```math\n  $x$\n  ```",
        "$x$",
    );
}

#[test]
fn a_formula_is_found_where_text_can_be() {
    for md in [
        "| h |\n|---|\n| a $x$ b |\n",
        "| $x$ | b |\n|---|---|\n| a | b |\n",
        "# a $x$ b\n",
        "a $x$\n===\n",
        "1. a $x$\n",
        "- a\n  - $x$ b\n",
        "- [x] $x$\n",
        "> a\n> > $x$\n",
        "> [!NOTE]\n> a $x$\n",
        "a *b $x$* c\n",
        "a **$x$** c\n",
        "a ~~$x$~~ c\n",
        "a ***$x$*** c\n",
        "a [b $x$](u) c\n",
        "a[^n]\n\n[^n]: $x$ b\n",
        "($x$)\n",
        "a-$x$-b\n",
    ] {
        span(md, "$x$", "x");
    }
}

#[test]
fn a_formula_over_two_lines_has_both() {
    let (doc, formula) = span("a $x +\ny$ b", "$x +\ny$", "x +\ny");
    assert_eq!(written(&doc, &formula, ""), "$x +\ny$");
    let (doc, formula) = span("> a $x +\n> y$ b", "$x +\n> y$", "x +\ny");
    assert_eq!(written(&doc, &formula, "> "), "$x +\ny$");
    let (doc, formula) = span("- a $$x +\n  y$$ b", "$$x +\n  y$$", "x +\ny");
    assert_eq!(written(&doc, &formula, "  "), "$$x +\ny$$");
}

#[test]
fn a_line_ending_of_two_characters_is_one_in_the_tex() {
    let (doc, formula) = span("a\r\n$x +\r\ny$ b\r\n", "$x +\r\ny$", "x +\ny");
    assert_eq!(written(&doc, &formula, ""), "$x +\ny$");
    let lines = "$$\r\nx\r\ny\r\n$$";
    let (doc, formula) = block(&format!("a\r\n\r\n{lines}\r\n"), lines, "x\ny");
    assert_eq!(written(&doc, &formula, ""), "$$\nx\ny\n$$");
    let lines = "```math\r\nx\r\ny\r\n```";
    block(&format!("{lines}\r\n"), lines, "x\ny");
}

#[test]
fn nothing_within_a_formula_is_markdown() {
    for tex in [
        "a_1 + b_1",
        "*x*",
        "a **b** c",
        "[a](b)",
        "a<b>c",
        "x &amp; y",
        "\\alpha \\_ \\\\ \\{ x \\}",
        "x`y",
        "a `b` c",
        "[^n]",
        "~~x~~",
        "a@b.co http://a.b",
    ] {
        for marks in ["$", "$$"] {
            let source = format!("{marks}{tex}{marks}");
            let md = format!("a {source} b\n\n[^n]: n\n");
            let (doc, formula) = span(&md, &source, tex);
            assert_eq!(written(&doc, &formula, ""), source);
            assert_eq!(doc.links().count(), 0, "{md:?}");
        }
        let source = format!("$${tex}$$");
        let (doc, formula) = block(&source, &source, tex);
        assert_eq!(written(&doc, &formula, ""), source);
    }
    let (doc, formula) = span("a $`x_1 *y*`$ b", "$`x_1 *y*`$", "x_1 *y*");
    assert_eq!(written(&doc, &formula, ""), "$`x_1 *y*`$");
}

#[test]
fn a_backslash_at_the_end_of_a_line_is_the_formulas_own() {
    let lines = "$$\nx \\\\\ny\\\nz\n$$";
    let (doc, formula) = block(lines, lines, "x \\\\\ny\\\nz");
    assert_eq!(written(&doc, &formula, ""), lines);
}

#[test]
fn an_escaped_dollar_sign_does_not_end_a_formula() {
    span("a $x = \\$5$ b", "$x = \\$5$", "x = \\$5");
    span("a $$x = \\$$$ b", "$$x = \\$$$", "x = \\$");
    // The first of these is no opening one, and an escaped backslash
    // escapes nothing.
    span("\\$5 and $x$", "$x$", "x");
    span("a \\\\$x$ b", "$x$", "x");
}

#[test]
fn a_display_formula_can_have_dollar_signs_in_it() {
    let source = "$$x \\text{if $y$ or} z$$";
    block(source, source, "x \\text{if $y$ or} z");
}

/// As everywhere in a cell, `\|` is read as `|`, and its place has both.
#[test]
fn a_bar_in_the_formula_of_a_cell_is_escaped() {
    let md = "| h | i |\n|---|---|\n| $a\\|b$ c | $\\|x$ |\n";
    let doc = doc(md);
    let formulas = found(&doc.blocks);
    let of = |f: &Found| {
        let text: String = f.leaves.iter().map(|leaf| leaf.text.as_str()).collect();
        let source = &md[f.source.start.offset..f.source.end.offset];
        (source.to_string(), f.tex.clone(), text)
    };
    let of: Vec<_> = formulas.iter().map(of).collect();
    let expected = |(source, tex, text): (&str, &str, &str)| {
        (source.to_string(), tex.to_string(), text.to_string())
    };
    assert_eq!(
        of,
        [("$a\\|b$", "a|b", "$a|b$"), ("$\\|x$", "|x", "$|x$"),].map(expected)
    );
}

#[test]
fn an_unescaped_bar_ends_the_cell_and_no_formula_goes_over_it() {
    let doc = doc("| h | i |\n|---|---|\n| $a | b$ $x$ |\n");
    let formulas = found(&doc.blocks);
    let tex: Vec<_> = formulas.iter().map(|f| f.tex.as_str()).collect();
    assert_eq!(tex, ["x"]);
}

/// An image has only leaves in it, as the architecture says.
#[test]
fn a_formula_in_an_alt_text_is_its_text() {
    let doc = doc("![a $x_1$ b *c*](i.png) $y$");
    let [image, _, y] = &doc.blocks[0].spans[..] else {
        panic!("{:?}", doc.blocks[0].spans);
    };
    let leaves: String = image.children.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(leaves, "a $x_1$ b c");
    let kind = |span: &pathlamp_model::Span| span.kind == SpanKind::Text;
    assert!(image.children.iter().all(kind), "{:?}", image.children);
    let title = image.link.as_ref().and_then(|link| link.title.as_deref());
    assert_eq!(title, Some("a $x_1$ b c"));
    assert_eq!(y.kind, SpanKind::Math);
}

/// Text nested too deep for the model is kept as one leaf.
#[test]
fn a_formula_nested_too_deep_is_not_lost() {
    // Neither `*` nor `_` alone nests this deep.
    let depth = 2 * pathlamp_markdown::MAX_SPAN_DEPTH;
    let open: String = (0..depth).map(|i| ["*a ", "_b "][i % 2]).collect();
    let close: String = (0..depth).rev().map(|i| [" a*", " b_"][i % 2]).collect();
    let doc = doc(&format!("{open}$x$ c{close} $y$"));
    fn text(spans: &[pathlamp_model::Span], out: &mut String) {
        for span in spans {
            out.push_str(&span.text);
            text(&span.children, out);
        }
    }
    let mut shown = String::new();
    text(&doc.blocks[0].spans, &mut shown);
    assert!(shown.contains("$x$"), "{shown:?}");
    assert_eq!(found(&doc.blocks).last().map(|f| f.tex.as_str()), Some("y"));
}

/// Chinese, Japanese and Korean set no space round a formula. What decides is
/// the width of the letter beside the dollar sign: two cells.
#[test]
fn a_letter_two_cells_wide_can_stand_right_beside_a_formula() {
    for (before, after) in [("变量", "是"), ("変数", "は"), ("값", "는"), ("カ", "ー")] {
        for beside in [before, after] {
            let letter = beside.chars().next().unwrap().to_string();
            assert_eq!(width_of(&letter, WidthOptions::default()), 2);
        }
        for source in ["$x$", "$$x$$", "$`x`$"] {
            span(&format!("{before}{source}{after}"), source, "x");
        }
    }
    span("$x$日", "$x$", "x");
    // No price by the rule: outside the two dollar signs stands nothing.
    span("$日 and 5$", "$日 and 5$", "日 and 5");
}

/// What stands beside a dollar sign is a whole grapheme, a letter with its
/// marks, and a digit counts as a letter does.
#[test]
fn a_wide_letter_in_parts_and_a_wide_digit_can_stand_beside_a_formula() {
    let korean = "\u{1100}\u{1161}\u{11b9}";
    let kana = "か\u{3099}";
    for beside in [korean, kana, "１"] {
        assert_eq!(width_of(beside, WidthOptions::default()), 2);
        for source in ["$x$", "$$x$$", "$`x`$"] {
            span(&format!("a {beside}{source} b"), source, "x");
            span(&format!("a {source}{beside} b"), source, "x");
        }
    }
}

/// Within a line two dollar signs are also a shell's process number.
#[test]
fn a_display_formula_within_a_line_has_no_blanks_at_its_ends() {
    span("a $$x$$ b", "$$x$$", "x");
    span("kill $$ and $$x + y$$", "$$x + y$$", "x + y");
    block("$$ x $$", "$$ x $$", "x");
    block("a\n\n$$ x +\ny $$\n\nb", "$$ x +\ny $$", "x +\ny");
    block("> $$\n> x\n> $$", "$$\n> x\n> $$", "x");
}

/// Quotes and brackets that are the formula's own.
#[test]
fn a_formula_can_end_with_a_prime_and_have_any_bracket_it_closes() {
    for tex in [
        "f'",
        "f''",
        "]0,1[",
        "[0,1)",
        "(a+b)",
        "{x}",
        "\\{x\\}",
        "f(\"a\")",
        "\\text{\"a\"}",
        "<a",
        "\\{",
        "\\alpha \\{",
        "\\\"",
        "x \\(",
    ] {
        for (open, close) in [("$", "$"), ("$$", "$$"), ("$`", "`$")] {
            let source = format!("{open}{tex}{close}");
            span(&format!("a {source} b"), &source, tex);
        }
    }
    // The first two are none, and take nothing with them.
    span("\"$\" and \"$x$\"", "$x$", "x");
    span("cost ($) and ($x$)", "$x$", "x");
}

/// With something beside it in its paragraph it is a span.
#[test]
fn a_display_formula_that_begins_a_line_and_ends_one_can_have_blanks() {
    let lines = "$$\nx^2\n$$";
    let (doc, formula) = span("Thus\n$$\nx^2\n$$\n", lines, "x^2");
    assert_eq!(written(&doc, &formula, ""), lines);
    span("Thus\n$$\nx^2\n$$\nholds.", lines, "x^2");
    span("$$\nx^2\n$$\nholds.", lines, "x^2");
    span("Thus\n$$ x $$\nholds.", "$$ x $$", "x");
    span("Thus\r\n$$\r\nx\r\n$$\r\nholds.", "$$\r\nx\r\n$$", "x");
    // After the prefix of a quote or a list, and before blanks.
    span("> Thus\n> $$\n> x\n> $$\n", "$$\n> x\n> $$", "x");
    span("- Thus\n  $$ x $$  \n  holds.", "$$ x $$", "x");
    span("> - Thus\n>   $$ x $$\n", "$$ x $$", "x");
    // The whole of a heading or a cell.
    span("# $$ x $$\n", "$$ x $$", "x");
    span("| h |\n|---|\n| $$ x $$ |\n", "$$ x $$", "x");
    // Nothing tells this from a formula.
    span("Pids\n$$ and $$\n", "$$ and $$", "and");
}

/// A brace or a parenthesis only keeps the dollar sign before it from closing.
#[test]
fn a_formula_can_start_with_a_brace_or_a_parenthesis() {
    span("a $(a+b)$ b", "$(a+b)$", "(a+b)");
    span("${n \\choose k}$", "${n \\choose k}$", "{n \\choose k}");
    span("a $${n}$$", "$${n}$$", "{n}");
    block("$$(a+b)$$", "$$(a+b)$$", "(a+b)");
    span("$(id)-$(date) or $(a+b)$", "$(a+b)$", "(a+b)");
    span("${HOME}/bin:${PATH} $x$", "$x$", "x");
}

/// What cannot be a formula takes nothing with it: what stands between two
/// dollar signs is read, a formula further on included.
#[test]
fn what_is_no_formula_hides_none() {
    for (md, tex) in [
        ("$A$B and $x$", &["x"][..]),
        ("$5 or $6 or $x$", &["x"]),
        ("$HOME is *here $x$*: $PATH", &["x"]),
        ("$HOME [a $x$](u) `$c$` $PATH $y$", &["x", "y"]),
        ("$HOME/bin:$PATH ($x$)", &["x"]),
        ("a$$x$$ and $y$", &["y"]),
        ("$$x$$b and $$y$$", &["y"]),
        ("a $`x`$b and $`y`$", &["y"]),
        ("`$a` $x$ `b$`", &["x"]),
        ("$x$$y$", &["x", "y"]),
    ] {
        let doc = doc(md);
        let formulas = found(&doc.blocks);
        let found: Vec<_> = formulas.iter().map(|f| f.tex.as_str()).collect();
        assert_eq!(found, tex, "{md:?}");
    }
    let doc = doc("$HOME is *here* and [there](u): $PATH and $x$");
    let kinds: Vec<_> = doc.blocks[0].spans.iter().map(|s| s.kind).collect();
    use SpanKind::{Emphasis, Link, Math, Text};
    assert_eq!(kinds, [Text, Emphasis, Text, Link, Text, Math]);
}

#[test]
fn an_empty_line_ends_a_formula() {
    let doc = doc("$$\na\n\nb\n$$\n\n$x\n\ny$ $z$\n");
    let kinds: Vec<_> = doc.blocks.iter().map(|b: &Block| &b.kind).collect();
    assert_eq!(kinds, vec![&BlockKind::Paragraph; 4]);
    let formulas = found(&doc.blocks);
    let tex: Vec<_> = formulas.iter().map(|f| f.tex.as_str()).collect();
    assert_eq!(tex, ["z"]);
}

/// A NUL is no blank: after the `>` of a quote it is the first of the
/// line's text, so it is in the fence.
#[test]
fn a_nul_after_the_mark_of_a_quote_is_in_the_fence() {
    for (first, others, line) in [
        ("> ", ">", "\0x"),
        ("> > ", ">> ", "\0x"),
        ("> ", "> ", "x\0y"),
        ("> ", "> ", "\0x"),
    ] {
        for end in ["\n", "\r\n"] {
            let start = format!("{first}```math{end}{others}");
            let md = format!("{start}{line}{end}{first}```{end}");
            let formulas = found(&doc(&md).blocks);
            let [formula] = &formulas[..] else {
                panic!("one formula in {md:?}");
            };
            assert_eq!(formula.tex, line, "{md:?}");
            let leaves = formula.leaves.iter();
            let texts = leaves.filter(|leaf| leaf.kind != SpanKind::Break);
            let texts: Vec<_> = texts
                .map(|leaf| (leaf.source.start.offset, leaf.text.as_str()))
                .collect();
            let last = md.len() - end.len() - "```".len();
            let expected = [(first.len(), "```math"), (start.len(), line), (last, "```")];
            assert_eq!(texts, expected, "{md:?}");
        }
    }
}

/// A NUL before the mark of a quote makes a line that is not in the quote.
#[test]
fn a_nul_before_the_marks_of_a_line_ends_the_quote() {
    for (first, others) in [("> ", "\0> "), ("> > ", "\0>\0>\0"), ("- > ", " \0> ")] {
        let start = format!("{first}```math\n");
        let md = format!("{start}{others}x\n");
        let blocks = doc(&md).blocks;
        let ends: Vec<_> = blocks
            .iter()
            .map(|b| (b.source.start.offset, b.source.end.offset))
            .collect();
        // A block starts after the blanks of its line.
        let next = start.len() + others.len() - others.trim_start().len();
        assert_eq!(ends, [(0, start.len() - 1), (next, md.len() - 1)], "{md:?}");
    }
}
