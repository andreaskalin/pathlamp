//! For any markdown text, a character that both views of it draw looks the
//! same in both (markdown 6, markdown-source-colours): the same foreground
//! and the same modifiers.
//!
//! A character of the rendered view is found in the text as it is written by
//! its place in the file, which the view tells of a cell as it does for a
//! mouse click; what counts as drawn by both, and what is left out, is said
//! at [`differences`].

mod source_colours_common;

use pathlamp_tui::Size;
use proptest::prelude::*;
use serde_json::json;
use source_colours_common::*;

/// Words, with what stands in them.
fn inline() -> impl Strategy<Value = String> {
    let leaf = prop::sample::select(vec![
        "one",
        "two words",
        " ",
        "`co de`",
        "``a`b``",
        "<i>",
        "</i>",
        "[^n]",
        "&amp;",
        "&copy;",
        "\\*",
        "\u{6f22}\u{5b57}",
        "e\u{301}",
        "\u{1f600}",
        "https://e.org/x",
        "<https://e.org>",
        "\n",
        "  \n",
        "\t",
        "[ref]",
        "[text][ref]",
        "*",
        "_",
        "snake_case",
        "$x_1 *y*$",
        " $a\nb$ ",
        " $`c_1`$ ",
        " $$d$$ ",
        "$5",
        " $HOME:$PATH ",
    ])
    .prop_map(str::to_owned);
    leaf.prop_recursive(4, 24, 5, |inner| {
        let inner = prop::collection::vec(inner, 1..5).prop_map(|parts| parts.concat());
        (0usize..8, inner).prop_map(|(kind, text)| match kind {
            0 => format!("*{text}*"),
            1 => format!("**{text}**"),
            2 => format!("~~{text}~~"),
            3 => format!("[{text}](a.md \"t\")"),
            4 => format!("![{text}](p.png)"),
            5 => format!("***{text}***"),
            6 => format!("_{text}_"),
            _ => text,
        })
    })
}

/// `text` with `first` before its first line and `next` before the others.
fn under(text: &str, first: &str, next: &str) -> String {
    let lines = text.trim_end_matches('\n').lines().enumerate();
    let prefixed = lines.map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { next }));
    prefixed.collect::<String>() + "\n"
}

fn block() -> impl Strategy<Value = String> {
    let words = || prop::collection::vec(inline(), 1..5).prop_map(|parts| parts.concat());
    let leaf = prop_oneof![
        4 => words().prop_map(|text| format!("{text}\n\n")),
        2 => (1usize..7, words())
            .prop_map(|(level, text)| format!("{} {text} ##\n", "#".repeat(level))),
        1 => (words(), any::<bool>())
            .prop_map(|(text, one)| format!("a{text}\n{}\n\n", if one { "===" } else { "---" })),
        2 => (
            prop::sample::select(vec!["", "rust", "rust more", "nolang", "mermaid", "math", "math more"]),
            prop::sample::select(vec![("```", "```"), ("~~~~", "~~~~~"), ("  ```", " ```"), ("```", "")]),
        )
            .prop_map(|(lang, (open, close))| format!(
                "{open}{lang}\nfn a() {{ \"s\" }}\n\n\t// c \u{6f22}\n  let *x* = 1;\n{close}\n\n"
            )),
        1 => Just("para\n\n    indented *code*\n\n\t  more\n\n".to_owned()),
        1 => Just("***\n\n".to_owned()),
        1 => Just("$$\nx_1 *y*\n\\\\ z\n$$\n\n".to_owned()),
        1 => Just("<div>\n  *raw* <b>\n</div>\n\n".to_owned()),
        1 => words().prop_map(|text| {
            format!("| a | {} |\n|---|:-:|\n| **b** | c |\n\n", text.replace('\n', " "))
        }),
        1 => Just("[ref]: b.md\n[^n]: A *note*.\n\n".to_owned()),
    ];
    leaf.prop_recursive(3, 12, 3, |inner| {
        let inner = prop::collection::vec(inner, 1..3).prop_map(|blocks| blocks.concat());
        (0usize..6, inner).prop_map(|(kind, text)| match kind {
            0 => under(&text, "- ", "  "),
            1 => under(&text, "1. ", "   "),
            2 => under(&text, "- [x] ", "  "),
            3 => under(&text, "> [!NOTE]\n> ", "> "),
            _ => under(&text, "> ", "> "),
        })
    })
}

/// Text that nobody would write: whatever it is, both views are of the same
/// document.
fn soup() -> impl Strategy<Value = String> {
    let atoms = prop::sample::select(vec![
        "*",
        "**",
        "_",
        "__",
        "~~",
        "`",
        "``",
        "```",
        "~~~",
        "[",
        "]",
        "(",
        ")",
        "](u)",
        "![",
        "[^n]",
        "[^n]: ",
        "<",
        ">",
        "<b>",
        "</p>",
        "<!--",
        "-->",
        "&amp;",
        "&lt;",
        "\\",
        "|",
        "|---|---|\n",
        "\n",
        "\n",
        "\n\n",
        "\n\n",
        "\r\n",
        "  \n",
        "> ",
        "- ",
        "+ ",
        "1. ",
        "# ",
        "## ",
        "===\n",
        "---\n",
        "    ",
        "\t",
        " ",
        " ",
        "a",
        "b",
        "word",
        "rust",
        "fn x",
        "\u{6f22}",
        "e\u{301}",
        "\u{200b}",
        "http://e.org",
        "[r]: u\n",
        "[r]",
        "$",
        "$",
        "$$",
        "$`",
        "`$",
        " $x$ ",
        "math",
    ]);
    prop::collection::vec(atoms, 0..60).prop_map(|atoms| atoms.concat())
}

/// The two views of `text`, both at the source line `line`, look alike.
fn alike(
    text: &str,
    size: Size,
    theme: &str,
    line: usize,
    wrap: bool,
) -> Result<(), TestCaseError> {
    let mut source = viewer(text, size);
    let mut rendered = viewer(text, size);
    source.write_out();
    let count = text.lines().count().max(1);
    for v in [&mut source, &mut rendered] {
        v.settle();
        v.theme(theme);
        v.go_to(line % count + 1);
    }
    source.ok("view.wrap", json!({"enabled": wrap}));
    let (_, different) = differences(&mut rendered, &mut source);
    prop_assert!(
        different.is_empty(),
        "{} differ in {:?}: {:#?}",
        different.len(),
        text,
        &different[..different.len().min(8)]
    );
    Ok(())
}

fn size() -> impl Strategy<Value = Size> {
    (16u16..90, prop_oneof![1 => 8u16..20, 3 => 40u16..90])
        .prop_map(|(width, height)| Size { width, height })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    #[test]
    fn the_two_views_of_a_document_look_alike(
        front in any::<bool>(),
        blocks in prop::collection::vec(block(), 1..6),
        crlf in any::<bool>(),
        size in size(),
        theme in prop::sample::select(THEMES.to_vec()),
        line in 0usize..60,
        wrap in any::<bool>(),
    ) {
        let front = if front { "---\nt: *a*\n---\n" } else { "" };
        let mut text = format!("{front}{}\n[ref]: b.md\n\n[^n]: A note.\n", blocks.concat());
        if crlf {
            text = text.replace('\n', "\r\n");
        }
        alike(&text, size, theme, line, wrap)?;
    }

    #[test]
    fn the_two_views_of_any_text_look_alike(
        text in soup(),
        size in size(),
        theme in prop::sample::select(THEMES.to_vec()),
        line in 0usize..60,
    ) {
        alike(&text, size, theme, line, true)?;
    }
}
