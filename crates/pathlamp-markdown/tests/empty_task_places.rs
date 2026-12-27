//! A task whose marker is alone on its line: the paragraph below it has
//! its own places, also behind link definitions (release 5,
//! empty-task-then-definition).

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Span};
use pathlamp_text::TextStore;

/// The first task item of `blocks`: whether it is checked, and the item.
fn task(blocks: &[Block]) -> Option<(bool, &Block)> {
    blocks.iter().find_map(|block| match block.kind {
        BlockKind::Item {
            task: Some(checked),
        } => Some((checked, block)),
        _ => task(&block.children),
    })
}

/// Whether the first task of `md` is checked, and the spans of its one
/// paragraph: kind, start and end byte, the source and the text.
fn read(md: &str) -> (bool, String) {
    fn walk(md: &str, spans: &[Span], depth: usize, out: &mut String) {
        for s in spans {
            let (a, b) = (s.source.start.offset, s.source.end.offset);
            out.push_str(&format!(
                "{:depth$}{:?} {a}..{b} {:?} {:?}\n",
                "",
                s.kind,
                &md[a..b],
                s.text
            ));
            walk(md, &s.children, depth + 1, out);
        }
    }
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let (checked, item) = task(&doc.blocks).expect("a task");
    let [paragraph] = item.children.as_slice() else {
        panic!("one paragraph in {item:?}");
    };
    assert_eq!(paragraph.kind, BlockKind::Paragraph, "{md:?}");
    let mut out = String::new();
    walk(md, &paragraph.spans, 0, &mut out);
    (checked, out)
}

/// The emphasis `*i*` at `at` and `" w"` right after it, and no more.
fn emphasis_and_w(at: usize) -> String {
    let (i, w) = (at + 1, at + 3);
    format!(
        "Emphasis {at}..{w} \"*i*\" \"\"\n Text {i}..{} \"i\" \"i\"\nText {w}..{} \" w\" \" w\"\n",
        i + 1,
        w + 2
    )
}

fn check(md: &str, checked: bool, at: usize) {
    assert_eq!(read(md), (checked, emphasis_and_w(at)), "{md:?}");
}

#[test]
fn text_after_an_empty_task_and_a_definition() {
    check("- [ ]\n\n  [z]: /z\n *i* w", false, 18);
    check("- [x]\n\n  [z]: /z\n *i* w", true, 18);
    check("- [ ] \n\n  [z]: /z\n *i* w", false, 19);
    check("- [ ]\r\n\r\n  [z]: /z\r\n *i* w", false, 21);
}

#[test]
fn several_definitions_after_an_empty_task() {
    check("- [x]\n\n  [z]: /z\n  [y]: /y\n *i* w", true, 28);
    check("- [ ]\n\n  [z]:\n  /z\n  [y]: /y \"t\"\n *i* w", false, 34);
}

#[test]
fn other_lists_around_an_empty_task_and_a_definition() {
    check("* [ ]\n\n  [z]: /z\n *i* w", false, 18);
    check("1. [ ]\n\n   [z]: /z\n *i* w", false, 20);
    check("- - [ ]\n\n    [z]: /z\n *i* w", false, 22);
    check("- a\n  - [ ]\n\n    [z]: /z\n *i* w", false, 26);
    check("> - [ ]\n>\n>   [z]: /z\n> *i* w", false, 24);
}

#[test]
fn text_after_an_empty_task_and_no_definition() {
    check("- [ ]\n\n  *i* w", false, 9);
    check("- [x]\r\n\r\n  *i* w", true, 11);
}

/// With no blank line the paragraph starts at the end of the marker's
/// line, and what looks like a definition there is text.
#[test]
fn text_right_under_an_empty_task() {
    let plain = "Break 5..6 \"\\n\" \"\\n\"\nEmphasis 8..11 \"*i*\" \"\"\n Text 9..10 \"i\" \"i\"\nText 11..13 \" w\" \" w\"\n";
    assert_eq!(read("- [ ]\n  *i* w"), (false, plain.to_string()));
    let looks = "Break 5..6 \"\\n\" \"\\n\"\nText 8..15 \"[z]: /z\" \"[z]: /z\"\nBreak 15..16 \"\\n\" \"\\n\"\nEmphasis 17..20 \"*i*\" \"\"\n Text 18..19 \"i\" \"i\"\nText 20..22 \" w\" \" w\"\n";
    assert_eq!(read("- [ ]\n  [z]: /z\n *i* w"), (false, looks.to_string()));
}
