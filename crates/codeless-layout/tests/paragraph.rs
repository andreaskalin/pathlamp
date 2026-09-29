//! Paragraph layout: runs, classes, links and lines.

mod common;

use codeless_layout::{Glyphs, LayoutOptions, Run, layout};
use common::{doc, lay, plain_text, texts};

fn run(text: &str, class: &str) -> Run {
    Run {
        text: text.to_string(),
        class: class.to_string(),
        link: None,
    }
}

#[test]
fn single_paragraph_runs_concatenate_to_plain_text() {
    let d = doc("Plain words with no markup at all.\n");
    let l = lay(&d);
    assert_eq!(texts(&l), vec!["Plain words with no markup at all."]);
    assert_eq!(l.lines[0].block, "b1");
    assert_eq!(
        l.lines[0].runs,
        vec![run("Plain words with no markup at all.", "text")]
    );
    assert_eq!(texts(&l).concat(), plain_text(&d.blocks[0].spans));
}

#[test]
fn nested_inline_spans_split_runs_with_the_innermost_class() {
    let l = lay(&doc("a **b *c* d** e ~~f~~ `g`"));
    assert_eq!(
        l.lines[0].runs,
        vec![
            run("a ", "text"),
            run("b ", "strong"),
            run("c", "emphasis"),
            run(" d", "strong"),
            run(" e ", "text"),
            run("f", "strike"),
            run(" ", "text"),
            run("g", "code.inline"),
        ]
    );
}

#[test]
fn link_text_carries_the_link_id_and_class() {
    let l = lay(&doc("see [the **docs**](x) now"));
    let runs = &l.lines[0].runs;
    assert_eq!(runs[0], run("see ", "text"));
    assert_eq!(
        runs[1],
        Run {
            text: "the ".into(),
            class: "link".into(),
            link: Some("l1".into())
        }
    );
    assert_eq!(runs[2].class, "strong");
    assert_eq!(runs[2].link.as_deref(), Some("l1"));
    assert_eq!(runs[3], run(" now", "text"));
}

#[test]
fn span_classes_pass_through_unchanged() {
    let l = lay(&doc("a <b>x</b>"));
    let classes: Vec<_> = l.lines[0].runs.iter().map(|r| r.class.as_str()).collect();
    assert_eq!(classes, vec!["text", "html.inline", "text", "html.inline"]);
}

#[test]
fn soft_and_hard_breaks_start_new_lines_with_their_source() {
    let md = "A soft\nbreak and a hard  \nbreak\\\nend.";
    let d = doc(md);
    let l = lay(&d);
    assert_eq!(
        texts(&l),
        vec!["A soft", "break and a hard", "break", "end."]
    );
    let src: Vec<&str> = l
        .lines
        .iter()
        .map(|line| &md[line.source.start.offset..line.source.end.offset])
        .collect();
    assert_eq!(src, vec!["A soft", "break and a hard", "break", "end."]);
    assert_eq!(l.lines[1].source.start.line, 2);
}

#[test]
fn width_does_not_wrap_yet() {
    let d = doc("a long line of words that is wider than ten columns");
    let l = layout(&d, 10, &LayoutOptions::default(), Glyphs::Ascii);
    assert_eq!(l.lines.len(), 1);
}

#[test]
fn control_characters_are_sanitised_in_runs() {
    let l = lay(&doc("a\x1b[31mb \u{202e}x\x7f"));
    assert_eq!(texts(&l), vec!["a^[[31mb \u{fffd}x^?"]);
}

#[test]
fn inline_html_across_lines_never_puts_a_newline_in_a_run() {
    let l = lay(&doc("a <span\nclass=\"x\"> b"));
    assert_eq!(texts(&l), vec!["a <span", "class=\"x\"> b"]);
}

#[test]
fn tabs_expand_to_the_next_tab_stop() {
    let d = doc("a\tb");
    let options = LayoutOptions {
        tab_width: 4,
        ..LayoutOptions::default()
    };
    let l = layout(&d, 80, &options, Glyphs::Unicode);
    assert_eq!(texts(&l), vec!["a   b"]);
}

#[test]
fn empty_document_gives_an_empty_layout() {
    let l = lay(&doc(""));
    assert!(l.lines.is_empty());
    assert_eq!(l.map.to_cell(0), None);
}

#[test]
fn layout_is_deterministic() {
    let md = include_str!("../../../fixtures/markdown/inlines.md");
    let d = doc(md);
    assert_eq!(lay(&d), lay(&d));
}
