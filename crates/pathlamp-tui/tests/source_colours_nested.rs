//! What stands in something else, in markdown shown as it is written, has
//! the look the rendered view gives it (markdown 6,
//! markdown-source-colours): the inner one's class, all of it that of the
//! heading in a heading, and a link's underline over it in a link.

mod source_colours_common;

use source_colours_common::*;

#[test]
fn emphasis_in_emphasis_is_the_inner_one() {
    assert_colours(
        "*em with **strong** in it* and **strong with *em* in it**,\n\
         ***both*** and ~~struck *em* with `code`~~\n\nend\n",
        &[
            ("*em with **strong** in it*", "emphasis"),
            ("**strong**", "strong"),
            ("**strong with *em* in it**", "strong"),
            ("*em* in", "emphasis"),
            (" in it**", "strong"),
            ("***both***", "emphasis"),
            ("**both**", "strong"),
            ("~~struck *em* with `code`~~", "strike"),
            ("*em* with `", "emphasis"),
            (" with `code`~~", "strike"),
            ("`code`", "code.inline"),
        ],
    );
}

#[test]
fn what_is_in_a_heading_is_of_the_heading() {
    assert_colours(
        "before\n\n## A *b* **c** `d` ~~e~~ <i>\n\n### See [f](a.md) and ![g](b.png)\n\n\
         Setext `h` [i](c.md)\n===\n\nend\n",
        &[
            ("## A *b* **c** `d` ~~e~~ <i>", "heading.2"),
            ("### See [f](a.md) and ![g](b.png)", "heading.3"),
            ("[f](a.md)", "heading.3+link"),
            ("![g](b.png)", "heading.3+link"),
            ("Setext `h` [i](c.md)\n===", "heading.1"),
            ("[i](c.md)", "heading.1+link"),
        ],
    );
}

/// A link's marks look as its text: of the class around it, underlined.
#[test]
fn a_link_in_emphasis_and_emphasis_in_a_link_are_of_both() {
    assert_colours(
        "**see [this](a.md) now** *or [that](b.md)* ~~not [it](c.md)~~\n\n\
         [with **strong** `code` text](d.md)\n\nend\n",
        &[
            ("**see [this](a.md) now**", "strong"),
            ("[this](a.md)", "strong+link"),
            ("*or [that](b.md)*", "emphasis"),
            ("[that](b.md)", "emphasis+link"),
            ("~~not [it](c.md)~~", "strike"),
            ("[it](c.md)", "strike+link"),
            ("[with **strong** `code` text](d.md)", "link+link"),
            ("**strong**", "strong+link"),
            ("`code`", "code.inline+link"),
        ],
    );
}

#[test]
fn an_image_in_a_link_is_an_image_between_the_links_marks() {
    assert_colours(
        "[![alt *text* `x`](pic.png)](a.md)\n\n**[![bold](two.png) y](b.md)**\n\nend\n",
        &[
            ("[![alt *text* `x`](pic.png)](a.md)", "link+link"),
            ("![alt *text* `x`](pic.png)", "image+link"),
            ("**[![bold](two.png) y](b.md)**", "strong"),
            ("[![bold](two.png) y](b.md)", "strong+link"),
            ("![bold](two.png)", "image+link"),
        ],
    );
}

#[test]
fn what_is_in_a_list_a_quote_and_a_note_is_coloured_there() {
    assert_colours(
        "- # Head in an item\n- text with **strong**\n\n  second [par](a.md)\n  \
         - deeper `code`\n\n> ## Head in a quote\n> *em*\n>\n> - ~~item~~\n>\n> ***\n\n\
         a note[^n]\n\n[^n]: The *note* has `code`\n\n    > and __more__\n\nend\n",
        &[
            ("# Head in an item", "heading.1"),
            ("**strong**", "strong"),
            ("[par](a.md)", "link+link"),
            ("deeper `code`\n", "plain"),
            ("`code`\n\n> ##", "code.inline"),
            ("\n\n> ## ", "plain"),
            ("## Head in a quote", "heading.2"),
            ("*em*", "emphasis"),
            ("~~item~~", "strike"),
            ("***", "rule"),
            ("[^n]\n", "footnote.ref+link"),
            ("*note*", "emphasis"),
            ("`code`\n\n    >", "code.inline"),
            ("\n\n    > and ", "plain"),
            ("__more__", "strong"),
        ],
    );
}

/// The prefix of the quote or the item is not of the fence, and neither is
/// the indent.
#[test]
fn a_fence_in_a_quote_or_a_list_is_coloured_past_its_prefix() {
    assert_colours(
        "> ```nolang\n> quoted\n>\n> > code\n> ```\n\n\
         - item\n\n  ~~~other\n  in the item\n  ~~~\n\n>     indented there\n\nend\n",
        &[
            ("```nolang", "code.frame"),
            ("nolang", "code.lang"),
            ("quoted", "code.block"),
            ("> code", "code.block"),
            ("```\n\n", "code.frame"),
            ("~~~other", "code.frame"),
            ("other", "code.lang"),
            ("in the item", "code.block"),
            ("~~~\n\n>", "code.frame"),
            ("\n\n>  ", "plain"),
            ("indented there", "code.block"),
        ],
    );
}

#[test]
fn what_is_in_a_cell_of_a_table_is_coloured() {
    assert_colours(
        "a table:\n\n| **head** | *[x](a.md)* | |\n|---|---|---|\n| `a \\| b` | ~~c~~ | d |\n\
         | | [e](b.md) | ![f](p.png) |\n\nend\n",
        &[
            ("**head**", "strong"),
            ("*[x](a.md)*", "emphasis"),
            ("[x](a.md)", "emphasis+link"),
            ("`a \\| b`", "code.inline"),
            ("~~c~~", "strike"),
            ("[e](b.md)", "link+link"),
            ("![f](p.png)", "image+link"),
        ],
    );
}
