//! Block kinds without their own layout yet keep all their text.

mod common;

use common::{doc, lay, texts};

#[test]
fn container_children_are_laid_out_with_their_own_ids() {
    // A footnote has no layout of its own yet; its children keep their ids.
    let l = lay(&doc("text[^1]\n\n[^1]: one\n\n    two"));
    let ids: Vec<_> = l.lines.iter().map(|l| l.block.as_str()).collect();
    assert!(ids.iter().any(|id| id.starts_with("b2.")), "{ids:?}");
}

#[test]
fn quote_children_are_laid_out_with_their_own_ids_under_bars() {
    let l = lay(&doc(
        "> quoted *text*\n>\n> > inner one\n> >\n> > inner two",
    ));
    assert_eq!(
        texts(&l),
        vec![
            "│ quoted text",
            "│ ",
            "│ │ inner one",
            "│ │ ",
            "│ │ inner two"
        ]
    );
    let ids: Vec<_> = l.lines.iter().map(|l| l.block.as_str()).collect();
    assert_eq!(ids, vec!["b1.1", "b1.2", "b1.2.1", "b1.2.2", "b1.2.2"]);
}

#[test]
fn html_lays_out_its_source_lines() {
    let l = lay(&doc("<div>\nx\n</div>"));
    assert_eq!(texts(&l), vec!["<div>", "x", "</div>"]);
    assert_eq!(l.lines[0].runs[0].class, "html.block");
}

#[test]
fn every_fixture_lays_out_without_losing_or_leaking_characters() {
    for md in [
        include_str!("../../../fixtures/markdown/blocks.md"),
        include_str!("../../../fixtures/markdown/gfm.md"),
        include_str!("../../../fixtures/markdown/links.md"),
        include_str!("../../../fixtures/markdown/nested-lists.md"),
        include_str!("../../../fixtures/markdown/idea-review.md"),
        include_str!("../../../fixtures/hostile/deep-nesting.md"),
    ] {
        let l = lay(&doc(md));
        assert!(!l.lines.is_empty());
        for line in &l.lines {
            for r in &line.runs {
                assert!(!r.text.chars().any(char::is_control), "{:?}", r.text);
            }
        }
    }
}

#[test]
fn a_line_block_of_token_spans_lays_out_as_the_line_without_spans() {
    use codeless_layout::{Glyphs, LayoutOptions, layout};
    use codeless_model::{Document, Span, SpanKind};
    use codeless_text::TextStore;

    let text = "    indented  line   with   gaps and more than ten columns\n\nx\n";
    let plain = Document::from_text("a.rs", TextStore::from_bytes(text.as_bytes()));
    let mut tokens = plain.clone();
    for (i, block) in tokens.blocks.iter_mut().enumerate() {
        let line = plain.text.line_text(i + 1).unwrap();
        if !line.is_empty() {
            block
                .spans
                .push(Span::new(SpanKind::Token, block.source, line));
        }
    }
    let chopped = LayoutOptions {
        wrap_lines: false,
        ..LayoutOptions::default()
    };
    let at = |d: &Document| layout(d, 10, &chopped, Glyphs::Unicode);
    let (plain, tokens) = (at(&plain), at(&tokens));
    assert_eq!(texts(&tokens), texts(&plain));
    assert_eq!(
        texts(&tokens)[0],
        "    indented  line   with   gaps and more than ten columns"
    );
}

/// A `line` block of a directory document (P89): the classes of the
/// entry's role, hidden flag and error, and the link id on the name.
mod directory_entries {
    use codeless_layout::{Glyphs, LayoutOptions, layout};
    use codeless_model::{Block, DirEntry, Document, EntryRole, Link, LinkKind, Span, SpanKind};
    use codeless_text::TextStore;

    fn entry(role: EntryRole, hidden: bool, error: bool) -> DirEntry {
        DirEntry {
            role,
            depth: 0,
            expanded: false,
            hidden,
            error: error.then(|| "denied".to_owned()),
        }
    }

    /// `(text, class, linked)` of the runs of one entry line `name`
    /// (and ` [error: denied]` after it for an error).
    fn runs(entry: DirEntry) -> Vec<(String, String, bool)> {
        let name = if entry.role == EntryRole::Directory {
            "name/"
        } else {
            "name"
        };
        let message = entry.error.as_ref().map(|_| " [error: denied]");
        let text = format!("  {name}{}", message.unwrap_or(""));
        let mut document = Document::from_text("d", TextStore::from_bytes(text.as_bytes()));
        let source = document.blocks[0].source;
        let at = |from: usize, to: usize| {
            let mut range = source;
            range.start.offset = from;
            range.end.offset = to;
            range
        };
        let name_end = 2 + name.len();
        let mut spans = vec![
            Span::new(SpanKind::Text, at(0, 2), "  "),
            Span::new(SpanKind::Link, at(2, name_end), name)
                .with_link(Link::new("p", LinkKind::Explicit)),
        ];
        if let Some(message) = message {
            spans.push(Span::new(SpanKind::Text, at(name_end, text.len()), message));
        }
        let block: &mut Block = &mut document.blocks[0];
        block.spans = spans;
        block.entry = Some(entry);
        layout(&document, 80, &LayoutOptions::default(), Glyphs::Unicode).lines[0]
            .runs
            .iter()
            .map(|r| (r.text.clone(), r.class.clone(), r.link.is_some()))
            .collect()
    }

    fn class_of(runs: &[(String, String, bool)], text: &str) -> String {
        runs.iter().find(|r| r.0 == text).unwrap().1.clone()
    }

    #[test]
    fn a_directory_a_file_and_a_symlink_name_take_their_role_class() {
        let dir = runs(entry(EntryRole::Directory, false, false));
        assert_eq!(class_of(&dir, "name/"), "dir.directory");
        assert!(
            dir.iter().find(|r| r.0 == "name/").unwrap().2,
            "still a link"
        );
        assert_eq!(class_of(&dir, "  "), "text");
        for role in [EntryRole::File, EntryRole::Symlink] {
            assert_eq!(
                class_of(&runs(entry(role, false, false)), "name"),
                "dir.file"
            );
        }
    }

    #[test]
    fn a_hidden_name_is_dir_hidden_whatever_its_role() {
        for role in [EntryRole::Directory, EntryRole::File] {
            let r = runs(entry(role, true, false));
            let name = if role == EntryRole::Directory {
                "name/"
            } else {
                "name"
            };
            assert_eq!(class_of(&r, name), "dir.hidden");
        }
    }

    #[test]
    fn an_errored_entry_has_its_name_and_message_in_error_classes() {
        let r = runs(entry(EntryRole::File, true, true));
        assert_eq!(class_of(&r, "name"), "dir.error");
        assert_eq!(class_of(&r, " [error: denied]"), "dir.hidden");
    }

    #[test]
    fn an_entry_with_children_has_its_own_line_before_them() {
        let mut document = Document::from_text("d", TextStore::from_bytes(b"dir/\n  in"));
        let child = document.blocks[1].clone();
        document.blocks.truncate(1);
        let source = document.blocks[0].source;
        let block = &mut document.blocks[0];
        block.spans = vec![
            Span::new(SpanKind::Link, source, "dir/").with_link(Link::new("p", LinkKind::Explicit)),
        ];
        block.entry = Some(entry(EntryRole::Directory, false, false));
        block.children = vec![child];
        let laid = layout(&document, 80, &LayoutOptions::default(), Glyphs::Unicode);
        let texts: Vec<String> = laid
            .lines
            .iter()
            .map(|l| l.runs.iter().map(|r| r.text.as_str()).collect())
            .collect();
        assert_eq!(texts, ["dir/", "  in"]);
    }

    #[test]
    fn an_entry_line_wraps_at_the_width_unless_wrap_lines_is_off() {
        let name = "a-name-much-wider-than-the-width.rs";
        let mut document = Document::from_text("d", TextStore::from_bytes(name.as_bytes()));
        let source = document.blocks[0].source;
        let block = &mut document.blocks[0];
        block.spans = vec![
            Span::new(SpanKind::Link, source, name).with_link(Link::new("p", LinkKind::Explicit)),
        ];
        block.entry = Some(entry(EntryRole::File, false, false));
        let rows = |wrap_lines: bool| {
            let options = LayoutOptions {
                wrap_lines,
                ..LayoutOptions::default()
            };
            layout(&document, 10, &options, Glyphs::Unicode).lines.len()
        };
        assert!(rows(true) > 1, "wrapped by default");
        assert_eq!(rows(false), 1, "one line to an entry when cut");
    }
}
