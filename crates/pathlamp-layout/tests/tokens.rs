//! Token classes from the highlighter, put on a laid-out code block's
//! runs by source offset.

mod common;

use common::{doc, lay, texts};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, TokenSpan, apply_tokens, layout};
use pathlamp_text::WidthOptions;
use proptest::prelude::*;

fn token(md: &str, text: &str, class: &str) -> TokenSpan {
    let start = md.find(text).unwrap();
    TokenSpan {
        range: start..start + text.len(),
        class: class.to_owned(),
    }
}

/// Every run as `(text, class)`, line by line.
fn runs(layout: &Layout) -> Vec<Vec<(String, String)>> {
    layout
        .lines
        .iter()
        .map(|line| {
            line.runs
                .iter()
                .map(|r| (r.text.clone(), r.class.clone()))
                .collect()
        })
        .collect()
}

fn line_with<'a>(runs: &'a [Vec<(String, String)>], text: &str) -> &'a [(String, String)] {
    runs.iter()
        .find(|line| line.iter().any(|(t, _)| t.contains(text)))
        .unwrap_or_else(|| panic!("no line with {text:?} in {runs:?}"))
}

fn pair(text: &str, class: &str) -> (String, String) {
    (text.to_owned(), class.to_owned())
}

#[test]
fn tokens_split_a_code_line_into_runs_of_their_classes() {
    let md = "```rust\nfn main() {}\n```\n";
    let mut layout = lay(&doc(md));
    let tokens = [
        token(md, "fn", "token.keyword"),
        token(md, "main", "token.function"),
    ];
    apply_tokens(&mut layout, &tokens, WidthOptions::default());
    let all = runs(&layout);
    let line = line_with(&all, "main");
    let keyword = line.iter().position(|r| *r == pair("fn", "token.keyword"));
    let keyword = keyword.unwrap_or_else(|| panic!("{line:?}"));
    assert_eq!(line[keyword + 1], pair(" ", "code.block"), "{line:?}");
    assert_eq!(
        line[keyword + 2],
        pair("main", "token.function"),
        "{line:?}"
    );
    // The rest of the line, with the padding up to the frame.
    let (rest, class) = &line[keyword + 3];
    assert!(
        rest.starts_with("() {}") && class == "code.block",
        "{line:?}"
    );
}

#[test]
fn the_frame_and_the_text_are_unchanged() {
    let md = "Some fn text.\n\n```rust\nfn main() {}\n```\n";
    let plain = lay(&doc(md));
    let mut layout = plain.clone();
    // A span over the whole file: only code is retargeted.
    let tokens = [TokenSpan {
        range: 0..md.len(),
        class: "token.comment".to_owned(),
    }];
    apply_tokens(&mut layout, &tokens, WidthOptions::default());
    assert_eq!(texts(&layout), texts(&plain));
    for (line, before) in layout.lines.iter().zip(&plain.lines) {
        for run in &line.runs {
            let was_code = before.runs.iter().any(|r| r.class == "code.block");
            if run.class == "token.comment" {
                assert!(was_code, "{run:?} in {before:?}");
            }
        }
        if !before.runs.iter().any(|r| r.class == "code.block") {
            assert_eq!(line, before);
        }
    }
    let all = runs(&layout);
    assert!(
        line_with(&all, "main").contains(&pair("fn main() {}", "token.comment")),
        "{all:?}"
    );
}

#[test]
fn tabs_and_wide_characters_keep_tokens_on_their_own_text() {
    let md = "```rust\n\tlet s = \"字\";\n```\n";
    let mut layout = lay(&doc(md));
    let tokens = [
        token(md, "let", "token.keyword"),
        token(md, "\"字\"", "token.string"),
    ];
    apply_tokens(&mut layout, &tokens, WidthOptions::default());
    let all = runs(&layout);
    let line = line_with(&all, "let");
    assert!(line.contains(&pair("let", "token.keyword")), "{line:?}");
    assert!(line.contains(&pair("\"字\"", "token.string")), "{line:?}");
    assert!(
        line.iter()
            .any(|(t, c)| c == "code.block" && t.starts_with(' ')),
        "the tab's spaces stay code: {line:?}"
    );
}

proptest! {
    #[test]
    fn any_tokens_keep_every_line_s_text(
        spans in prop::collection::vec((0usize..60, 0usize..12), 0..8),
    ) {
        let md = "# Title\n\n```rust\nfn f(x: u8) -> u8 {\n\tx + 1 // 字\n}\n```\n\ntext\n";
        let plain = lay(&doc(md));
        let mut layout = plain.clone();
        let tokens: Vec<TokenSpan> = spans
            .into_iter()
            .map(|(start, len)| TokenSpan {
                range: start..(start + len).min(md.len()),
                class: "token.keyword".to_owned(),
            })
            .collect();
        apply_tokens(&mut layout, &tokens, WidthOptions::default());
        prop_assert_eq!(texts(&layout), texts(&plain));
        prop_assert_eq!(&layout.map, &plain.map);
        for line in &layout.lines {
            for run in &line.runs {
                prop_assert!(!run.text.is_empty());
            }
        }
    }
}

#[test]
fn tokens_reach_code_that_has_no_frame() {
    // Narrower than a frame: the code lines are `code.block` runs alone.
    let md = "```rust\nfn x\n```\n";
    let mut layout = layout(&doc(md), 5, &LayoutOptions::default(), Glyphs::Unicode);
    let tokens = [token(md, "fn", "token.keyword")];
    apply_tokens(&mut layout, &tokens, WidthOptions::default());
    let all = runs(&layout);
    let line = line_with(&all, "fn");
    assert_eq!(line[0], pair("fn", "token.keyword"), "{line:?}");
}

/// Guard: what is no formula and no code has no token's class, whatever the
/// tokens are (markdown 6, tex-colours-in-render).
#[test]
fn prices_and_shell_variables_have_no_token_classes() {
    let md = "# Of $5\n\nCosts $5 or $10, $HOME/bin:$PATH and `$x$`, \\$y\\$.\n\n\
              - US$5\n\n| $5 | $HOME |\n|---|---|\n| [a $6](u) | $7 |\n";
    let plain = lay(&doc(md));
    let mut layout = plain.clone();
    let everywhere = [TokenSpan {
        range: 0..md.len(),
        class: "token.number".to_owned(),
    }];
    apply_tokens(&mut layout, &everywhere, WidthOptions::default());
    assert_eq!(layout, plain);
}
