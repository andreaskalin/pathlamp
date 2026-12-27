//! Markdown shown as it is written has the colours of the rendered view
//! (markdown 6, markdown-source-colours): each thing that is written, with
//! its marks, has its class, in both themes, and what is around it is
//! plain. The texts are whole on the screen, and every cell is looked at.

mod source_colours_common;

use source_colours_common::*;

#[test]
fn a_heading_with_its_marks_is_of_its_level() {
    assert_colours(
        "before\n\n# One\n\n## Two of two ##\n### Three\n#### Four\n##### Five\n\
         ###### Six\n####### seven\n\nend\n",
        &[
            ("# One", "heading.1"),
            ("## Two of two ##", "heading.2"),
            ("### Three", "heading.3"),
            ("#### Four", "heading.4"),
            ("##### Five", "heading.5"),
            ("###### Six", "heading.6"),
            ("####### seven", "plain"),
        ],
    );
}

#[test]
fn a_setext_heading_is_coloured_with_its_underline() {
    assert_colours(
        "One\n=====\n\nTwo of\ntwo lines\n---\n\nend\n",
        &[
            ("One\n=====", "heading.1"),
            ("Two of\ntwo lines\n---", "heading.2"),
        ],
    );
}

#[test]
fn emphasis_strong_strike_and_inline_code_are_coloured_with_their_marks() {
    assert_colours(
        "an *emphasis* or _another_ one, **strong** or __so__ too,\n\
         ~~struck~~ and `code` and ``co`de`` here, 2 * 3 * 4 and snake_case_name\n\nend\n",
        &[
            ("*emphasis*", "emphasis"),
            ("_another_", "emphasis"),
            ("**strong**", "strong"),
            ("__so__", "strong"),
            ("~~struck~~", "strike"),
            ("`code`", "code.inline"),
            ("``co`de``", "code.inline"),
        ],
    );
}

#[test]
fn an_image_and_a_footnotes_reference_are_coloured() {
    assert_colours(
        "an ![image of *it*](pic.png) and a note[^n], but none[^m]\n\n\
         [^n]: The note.\n\nend\n",
        &[
            ("![image of *it*](pic.png)", "image+link"),
            ("[^n],", "footnote.ref+link"),
            (", but", "plain"),
        ],
    );
}

#[test]
fn a_fence_its_language_and_its_code_are_coloured() {
    assert_colours(
        "before\n\n```nolang more words\nsome code\n\n  indented\n```\n\n\
         ~~~\nof tildes\n```\n~~~~\n\nend\n",
        &[
            (
                "```nolang more words\nsome code\n\n  indented\n```\n\n~",
                "code.frame",
            ),
            ("nolang", "code.lang"),
            ("some code\n\n  indented\n", "code.block"),
            ("~~~\nof tildes\n```\n~~~~", "code.frame"),
            ("of tildes\n```", "code.block"),
        ],
    );
}

#[test]
fn a_fence_that_is_not_closed_is_coloured_to_its_end() {
    let text = "end\n\n```nolang\nsome code\nto the end\n";
    let mut v = written(text, TALL);
    v.settle();
    for theme in THEMES {
        v.theme(theme);
        let pieces = [
            ("```", "code.frame"),
            ("nolang", "code.lang"),
            ("some code\nto the end", "code.block"),
        ];
        assert_painted(&mut v, theme, text, &pieces);
    }
}

#[test]
fn an_indented_fence_and_code_by_indentation_are_coloured() {
    assert_colours(
        "before\n\n   ```nolang\n   in the fence\n   ```\n\n    by indentation\n\n      further\n\n\
         text\n\n\tby a tab\n\nend\n",
        &[
            ("```nolang", "code.frame"),
            ("nolang", "code.lang"),
            ("in the fence", "code.block"),
            ("```\n\n", "code.frame"),
            ("by indentation", "code.block"),
            ("further", "code.block"),
            ("by a tab", "code.block"),
        ],
    );
}

#[test]
fn a_rule_is_coloured() {
    assert_colours(
        "before\n\n---\n\n* * *\n\n- item\n\n___\n\nend\n",
        &[("---", "rule"), ("* * *", "rule"), ("___", "rule")],
    );
}

#[test]
fn a_block_of_html_is_coloured() {
    assert_colours(
        "before\n\n<div class=\"a\">\n  *not* read\n</div>\n\n<!-- a\n\ncomment -->\n\nend\n",
        &[
            ("<div class=\"a\">\n  *not* read\n</div>", "html.block"),
            ("<!-- a\n\ncomment -->", "html.block"),
        ],
    );
}

/// The story's table has no row for it, but both views draw a tag, so the
/// two are to look the same.
#[test]
fn a_tag_in_a_paragraph_is_coloured_as_when_rendered() {
    assert_colours(
        "a <b>tag</b> here\n\nend\n",
        &[("<b>", "html.inline"), ("</b>", "html.inline")],
    );
}

#[test]
fn front_matter_is_a_comment() {
    assert_colours(
        "---\ntitle: \"A *b*\"\n---\n\n# Head\n\nend\n",
        &[
            ("---\ntitle: \"A *b*\"\n---", "token.comment"),
            ("# Head", "heading.1"),
        ],
    );
}

/// Their places are not in the document.
#[test]
fn the_marks_of_a_list_a_quote_and_a_table_are_plain() {
    assert_colours(
        "- *one*\n- [x] **two**\n  1. `three`\n\n> *four*\n>\n> > ~~five~~\n\n\
         | *six* | b |\n|-------|:-:|\n| c | **seven** |\n\nend\n",
        &[
            ("*one*", "emphasis"),
            ("**two**", "strong"),
            ("`three`", "code.inline"),
            ("*four*", "emphasis"),
            ("~~five~~", "strike"),
            ("*six*", "emphasis"),
            ("**seven**", "strong"),
        ],
    );
}
