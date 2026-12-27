//! What is no formula is what it was before there were any (markdown 6,
//! formulas-in-the-model): prices, shell variables, and dollar signs in code,
//! in HTML and in addresses.
//!
//! What a document was before is what it is with a `%` for each dollar sign:
//! as much punctuation, of the same length, that means nothing in markdown.

#[path = "common/formulas.rs"]
mod formulas;

use formulas::{change_texts, doc, found};
use pathlamp_model::Block;
use proptest::prelude::*;

/// The blocks of `md`, which has no `%`, as they are without formulas.
fn before(md: &str) -> Vec<Block> {
    let mut blocks = doc(&md.replace('$', "%")).blocks;
    change_texts(&mut blocks, &|text| text.replace('%', "$"));
    blocks
}

#[test]
fn prices_and_variables_hold_no_formula() {
    for md in [
        "$5 and $10",
        "$1,000",
        "it costs $1,000 or $2,000.",
        "$HOME/bin:$PATH",
        "$FOO and $BAR",
        "echo $A$B",
        "${HOME}/bin:${PATH}",
        "$(id)-$(date)",
        "cp $SRC ${DST}",
        "echo \"$(ls $DIR)\"",
        // Each dollar sign follows a digit: none of them opens.
        "5$ to 6$",
        "5$, 6$ or 7$",
        "$A$B$C$D",
        "\\$x\\$",
        "\\$x$",
        "$x\\$",
        "&#36;x&#36;",
        // A sign in quotes or brackets is meant as a sign.
        "\"$@\" or \"$*\"",
        "pay $5 or \"$\"",
        "\"$\", \"$$\" and \"$$$\"",
        "cost ($) and revenue ($)",
        "Price ($/kg) or ($/lb)",
        "'$' and '$'",
        "'$' or '$'",
        "pay $5 or '$'",
        "$x '$",
        "$`x '`$",
        "$x\\\\{$",
        "$x\\\\\"$",
        "{$} or {$}",
        "(`$`) `$` ($)",
        "$)x$",
        "$}x$",
        "$\"x$",
        "$'x$",
        "$x($",
        "$x{$",
        "$x\"$",
        "a $$)x$$",
        "a $$'x$$",
        "a $$x\"$$",
        "a $$x{$$",
        "$$}x$$",
        "$`\"x`$",
        "$`)x`$",
        "$`x(`$",
        "$`x\"`$",
        // Letters and digits right before and right after, and what a shell
        // has after a dollar sign.
        "a$x$",
        "1$x$",
        "é$x$",
        "$x$a",
        "$x$1",
        "$x$é",
        "a$$x$$",
        "$$x$$a",
        "$$x$$1",
        "a$`x`$",
        "$`x`$a",
        "$x${y}",
        "$x$(y)",
        "$$x$${y}",
        "$$x$$(y)",
        "$`x`${y}",
        "$`x`$(y)",
        // A letter with its mark, and a narrow one of a wide script.
        "e\u{301}$x$",
        "$x$e\u{301}",
        "$$x$$e\u{301}",
        "ｱ$x$",
        "$x$ｱ",
        // Blanks within.
        "$ x$",
        "$x $",
        "$x\n$",
        "a $$ x $$ b",
        "a $$ x$$",
        "$$x $$ b",
        "$$ x $$.",
        "kill $$ and $$",
        "$$ x $$ and more",
        "a\n$$ x $$ and\nmore",
        "a\nb $$ x $$\nmore",
        "a\n$$\nx\n$$ and more",
        "a $$\nx\n$$\nmore",
        "# $$ x $$ b",
        "| a $$ x $$ |\n|---|\n| $$ x $$ b |\n",
        "kill $$ $HOME $$",
        "echo $$ >a.$$ ; rm a.$$",
        // One dollar sign, and none that is closed.
        "a $ b",
        "$$x$",
        "$",
        "$$",
        // Markdown in and round them.
        "$HOME is *here* and [there](u): $PATH",
        "*a $5 b* **$6** ~~$7~~ [$8](u) ![$9](v)",
        "$FOO *a `b` c* <b>d</b> www.x.com \\* &amp; $BAR",
        "# $FOO and $BAR",
        "| $5 *a* | $10 |\n|---|---|\n| $A$B | \\$x\\$ |\n",
        "- $5\n- $10 and\n  $20\n\n> $A\n> $B\n",
    ] {
        let blocks = doc(md).blocks;
        assert_eq!(found(&blocks), [], "{md:?}");
        assert_eq!(blocks, before(md), "{md:?}");
    }
}

#[test]
fn dollar_signs_in_code_html_and_addresses_are_not_ours() {
    for md in [
        "a `$x$` b",
        "``$x$ ` $y$``",
        "    $x$\n",
        "```\n$x$\n$$y$$\n```\n",
        "```tex\nx\n```\n",
        "```mathematica\nx\n```\n",
        "[a](u$x$)",
        "[a](<u $x$>)",
        "[a](u \"$x$\")",
        "![a](u/$x$/i.png)",
        "[a]\n\n[a]: /$x$ \"$y$\"\n",
        "<http://a.b/$x$>",
        "http://a.b/$x$ c",
        "a <b title=\"$x$\">c</b>",
        "a <!-- $x$ --> b",
        "<div>\n$x$\n</div>\n",
        "---\na: $x$\n---\n",
    ] {
        let blocks = doc(md).blocks;
        assert_eq!(found(&blocks), [], "{md:?}");
        assert_eq!(blocks, before(md), "{md:?}");
    }
}

#[test]
fn the_other_marks_of_latex_are_not_read() {
    for md in ["\\(x\\)", "\\[x\\]", "a \\\\(x\\\\) b"] {
        assert_eq!(found(&doc(md).blocks), [], "{md:?}");
    }
}

/// A dollar sign that a narrow letter, a digit, a brace or a parenthesis
/// follows: whatever is around it, it closes no formula, so there is none. Or
/// two with blanks round them, which are no marks within a line; or one behind
/// a quote or an open bracket, where none ends, and with what none begins with
/// after it.
fn money() -> impl Strategy<Value = String> {
    prop_oneof![
        "\\$[0-9]{1,3}(,000|\\.50)?",
        "\\$[A-Z]{1,4}",
        "\\$[A-Z]\\$[A-Z]",
        "[a-z]\\$[a-z0-9]",
        Just("$HOME/bin:$PATH".to_string()),
        Just("\\$5".to_string()),
        Just("$é".to_string()),
        "\\$\\{[A-Z]{1,4}\\}",
        "\\$\\([a-z]{1,2}\\)",
        Just("${HOME}/bin:${PATH}".to_string()),
        Just("$(id)-$(date)".to_string()),
        Just("\"$(ls $DIR)\"".to_string()),
        // A sign in quotes or brackets, alone or with a unit. After a backslash
        // the quote or the bracket could end a formula, so there is a blank.
        Just(" \"$\"".to_string()),
        Just(" \"$@\"".to_string()),
        Just(" \"$$\"".to_string()),
        Just(" ($)".to_string()),
        Just(" {$}".to_string()),
        " \\(\\$/[a-z]{1,2}\\)",
        // The process number, with a blank on each side and a word before it.
        Just("kill $$ ".to_string()),
    ]
}

/// A dollar sign that follows a digit: it opens no formula, so there is none
/// unless another one opens it.
fn money_after() -> impl Strategy<Value = String> {
    "[0-9]{1,3}\\$"
}

/// Ordinary markdown with one of the two in it.
fn pieces() -> impl Strategy<Value = Vec<String>> {
    prop_oneof![
        2 => prop::collection::vec(prop_oneof![1 => money(), 2 => markdown()], 0..30),
        1 => prop::collection::vec(prop_oneof![1 => money_after(), 2 => markdown()], 0..30),
    ]
}

/// Pieces of markdown in any order, whole and broken.
fn markdown() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(
        &[
            "a",
            "b c",
            " ",
            " ",
            " ",
            "*",
            "_",
            "**",
            "~~",
            "`",
            "``",
            "\\",
            "&amp;",
            "&copy;",
            "<b>",
            "<b a=\"",
            "\">",
            "<!-- ",
            " -->",
            "<div>",
            "\n",
            "\n",
            "\n\n",
            "  \n",
            "\\\n",
            "# ",
            "- ",
            "1. ",
            "> ",
            "  ",
            "    ",
            "\t",
            "|",
            "\n| a | b |\n|---|---|\n| ",
            " | ",
            "\\|",
            "[",
            "](u)",
            "](u",
            ")",
            "![",
            "][r]",
            "\n\n[r]: /r\n\n",
            "[^n]",
            "\n\n[^n]: n\n\n",
            "<http://a.b/",
            ">",
            "http://a.b/",
            "www.x.com/",
            "a@b.co",
            "```\n",
            "\n```",
            "- [x] ",
            "> [!NOTE]\n> ",
            "\n---\n",
            "é",
            "e\u{301}",
            "日本",
            "😀",
            ",",
            "(",
            ":",
            "-",
        ][..],
    );
    piece.prop_map(str::to_string)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    #[test]
    fn prices_in_any_markdown_leave_the_document_as_it_was(
        pieces in pieces(),
        crlf in any::<bool>(),
    ) {
        let mut md = pieces.concat();
        if crlf {
            md = md.replace('\n', "\r\n");
        }
        let blocks = doc(&md).blocks;
        prop_assert_eq!(found(&blocks), []);
        prop_assert_eq!(blocks, before(&md));
    }
}
