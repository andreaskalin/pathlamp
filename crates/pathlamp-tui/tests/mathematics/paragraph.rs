//! A formula on lines of its own in a paragraph, drawn by the core and shown
//! by the viewer (formula-in-a-paragraph).

use serde_json::json;

use crate::viewer::{SMALL, Setup, TOLD, Viewer, in_line, look, right, whole};

const FRACTION: &str = "\\frac{a}{b}";
const ROOT: &str = "\\sqrt{x}";

/// Two of them in a paragraph and one in a quote, and one within a sentence,
/// which is a part of its line.
#[test]
fn a_formula_in_a_paragraph_has_its_picture_between_the_rows_of_the_text() {
    let text = format!(
        "above\n$${FRACTION}$$\nbetween\n$$\n{ROOT}\n$$\nso $$y$$ is\n\n> said\n> $${ROOT}$$\n"
    );
    let mut viewer = Viewer::drawn(&text, Setup::default());
    let [fraction, root] = [FRACTION, ROOT].map(|tex| right(tex, look(SMALL, TOLD)));
    let between = 2 + u32::from(fraction.rows);
    let below = between + 1 + u32::from(root.rows);
    let within = in_line("y", look(SMALL, TOLD));
    let mut expected = [
        whole(&within, 3, below),
        whole(&fraction, 1, 2),
        whole(&root, 1, between + 1),
        whole(&root, 3, below + 3),
    ];
    expected.sort();
    assert_eq!(viewer.shown(), expected);
    let rows = viewer.rows();
    let sentence = format!("so {} is", " ".repeat(within.cols.into()));
    for (y, text) in [
        (1, "above"),
        (between, "between"),
        (below, sentence.as_str()),
        (below + 2, "│ said"),
    ] {
        assert_eq!(rows[y as usize], text, "{rows:#?}");
    }
    assert_eq!(viewer.reader.terminal.transfers(), 3, "one of each");
}

/// The one that cannot be drawn is a part of the text; a search shows the
/// source of the one it is in.
#[test]
fn beside_one_that_is_wrong_and_one_a_search_has_opened_the_others_stay() {
    let text = format!("a\n$$\\nosuch$$\nb\n$${FRACTION}$$\nc\n$${ROOT}$$\nd\n");
    let mut viewer = Viewer::drawn(&text, Setup::default());
    let [fraction, root] = [FRACTION, ROOT].map(|tex| right(tex, look(SMALL, TOLD)));
    let second = 3 + u32::from(fraction.rows);
    let mut both = [whole(&fraction, 1, 2), whole(&root, 1, second)];
    both.sort();
    assert_eq!(viewer.shown(), both);
    assert_eq!(viewer.body()[0], "a $$\\nosuch$$ b");
    for pattern in ["nosuch", "frac"] {
        let find = json!({"pattern": pattern, "mode": "plain"});
        viewer.run("search.start", find);
        viewer.settle();
        let opened = pattern == "frac";
        assert_eq!(viewer.has_source(FRACTION), opened, "{pattern}");
        assert_eq!(
            viewer.shown().len(),
            if opened { 1 } else { 2 },
            "{pattern}"
        );
        viewer.run("search.clear", json!({}));
        viewer.settle();
        assert_eq!(viewer.shown(), both, "{pattern}");
    }
}
