//! Token colours: the code of the document shown, each token in its
//! class's style from the theme.

use std::collections::BTreeMap;
use std::ops::Range;

use codeless_core::Session;
use serde_json::Value;

use crate::style::{cell_style, overlaid};
use crate::view::ViewState;

/// The token spans the client holds.
#[derive(Default)]
pub(crate) struct Tokens {
    /// The documents held, the one shown most recently last.
    held: Vec<Held>,
    /// The token classes seen; a span names its class by its place here.
    classes: Vec<String>,
}

/// One document's spans.
struct Held {
    path: String,
    revision: u64,
    /// The chunks that arrived, by the offset of their first span.
    chunks: BTreeMap<usize, Chunk>,
}

/// The spans of one `doc.progressed`: the 1-based source lines it
/// covers, both included, and its spans in source order.
struct Chunk {
    first: usize,
    last: usize,
    spans: Vec<Span>,
}

struct Span {
    start: usize,
    end: usize,
    /// The class, as its place in [`Tokens::classes`].
    class: usize,
}

/// The document the area shows: what the session calls it, and the
/// 1-based source lines on screen, end excluded.
struct Shown {
    path: String,
    revision: u64,
    lines: Range<usize>,
}

impl Tokens {
    /// Takes one of the session's events: a chunk of a document held at
    /// that revision is kept, any other is dropped.
    pub(crate) fn take(&mut self, _name: &str, _data: &Value) {}

    /// Makes `shown` the document held. Returns whether the job is to
    /// be started.
    fn show(&mut self, _shown: &Shown) -> bool {
        false
    }

    /// Notes that the job was started for `shown`, with its lines as
    /// the viewport.
    fn started(&mut self, _shown: &Shown, _job: String) {}
}

impl Held {
    /// The class of the span `offset` is in, if any.
    fn class_at(&self, _offset: usize) -> Option<usize> {
        None
    }
}

/// The document the area shows and the source lines on screen; `None`
/// without a client, or while the area shows no document of the
/// session's.
fn shown(view: &ViewState) -> Option<Shown> {
    let area = view.area();
    let path = area.path.clone()?;
    let revision = area.revision()?;
    let rows = view.doc_rows().ok()?;
    let lines = area.layout.lines.get(area.top..)?;
    let first = lines.first()?;
    let last = lines.get(rows.saturating_sub(1)).or(lines.last())?;
    Some(Shown {
        path,
        revision,
        lines: first.source.start.line..last.source.end.line + 1,
    })
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (codeless_tui::register)")
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use codeless_layout::Cell;
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;
    use crate::Size;
    use crate::view::{render, text_lines};

    fn document(path: &str, lines: Range<usize>) -> Shown {
        Shown {
            path: path.to_owned(),
            revision: 1,
            lines,
        }
    }

    /// Shows `shown` as [`refresh`] does, the job started when it is
    /// due as `job`; whether it was.
    fn show(tokens: &mut Tokens, shown: &Shown, job: &str) -> bool {
        let start = tokens.show(shown);
        if start {
            tokens.started(shown, job.to_owned());
        }
        start
    }

    fn progressed(
        path: &str,
        revision: u64,
        lines: (usize, usize),
        tokens: &[(usize, usize, &str)],
    ) -> Value {
        let tokens: Vec<Value> = tokens
            .iter()
            .map(|(start, end, class)| json!({"start": start, "end": end, "class": class}))
            .collect();
        json!({"job": "j1", "progress": {
            "path": path, "revision": revision,
            "first_line": lines.0, "last_line": lines.1, "tokens": tokens,
        }})
    }

    /// The class name of the span at `offset` of the document at `path`.
    fn class_of<'a>(tokens: &'a Tokens, path: &str, offset: usize) -> Option<&'a str> {
        let held = tokens.held.iter().find(|held| held.path == path)?;
        Some(tokens.classes[held.class_at(offset)?].as_str())
    }

    #[test]
    fn a_span_colours_its_bytes_and_not_the_one_after() {
        let mut tokens = Tokens::default();
        show(&mut tokens, &document("/a", 1..40), "j1");
        let chunk = [(14, 16, "token.string"), (10, 12, "token.keyword")];
        tokens.take("doc.progressed", &progressed("/a", 1, (1, 3), &chunk));
        tokens.take(
            "doc.progressed",
            &progressed("/a", 1, (7, 7), &[(40, 41, "token.keyword")]),
        );
        let classes: Vec<_> = (8..18)
            .map(|offset| class_of(&tokens, "/a", offset))
            .collect();
        let (keyword, string) = (Some("token.keyword"), Some("token.string"));
        assert_eq!(
            classes,
            [
                None, None, keyword, keyword, None, None, string, string, None, None
            ]
        );
        assert_eq!(class_of(&tokens, "/a", 39), None);
        assert_eq!(class_of(&tokens, "/a", 40), keyword);
        assert_eq!(class_of(&tokens, "/a", 41), None);
        assert_eq!(tokens.classes, ["token.string", "token.keyword"]);
    }

    #[test]
    fn a_chunk_is_kept_only_for_a_document_held_at_its_revision() {
        let mut tokens = Tokens::default();
        show(&mut tokens, &document("/a", 1..40), "j1");
        tokens.take(
            "doc.progressed",
            &progressed("/b", 1, (1, 1), &[(0, 9, "token.keyword")]),
        );
        tokens.take(
            "doc.progressed",
            &progressed("/a", 2, (1, 1), &[(0, 9, "token.keyword")]),
        );
        assert_eq!(class_of(&tokens, "/a", 3), None);
        assert_eq!(tokens.held.len(), 1);
        tokens.take(
            "doc.progressed",
            &progressed("/a", 1, (1, 1), &[(0, 9, "token.keyword")]),
        );
        assert_eq!(class_of(&tokens, "/a", 3), Some("token.keyword"));
        let malformed = [
            json!({"progress": {"path": "/a", "revision": 1, "last_line": 1,
                "tokens": [{"start": 20, "end": 29, "class": "token.keyword"}]}}),
            json!({"progress": {"path": "/a", "revision": 1, "first_line": 1,
                "tokens": [{"start": 20, "end": 29, "class": "token.keyword"}]}}),
            json!({"progress": {"path": "/a", "first_line": 1, "last_line": 1,
                "tokens": [{"start": 20, "end": 29, "class": "token.keyword"}]}}),
            json!({"progress": {"path": "/a", "revision": 1, "first_line": 1, "last_line": 1,
                "tokens": [{"start": 20, "class": "token.keyword"}, {"start": 20, "end": 29}]}}),
        ];
        for data in &malformed {
            tokens.take("doc.progressed", data);
            assert_eq!(class_of(&tokens, "/a", 23), None, "{data}");
        }
    }

    #[test]
    fn the_job_is_started_for_a_document_new_to_the_client_or_at_a_new_revision() {
        let mut tokens = Tokens::default();
        assert!(show(&mut tokens, &document("/a", 1..40), "j1"));
        assert!(!show(&mut tokens, &document("/a", 1..40), "j2"), "it runs");
        tokens.take(
            "doc.progressed",
            &progressed("/a", 1, (1, 1), &[(0, 9, "token.keyword")]),
        );
        let revised = Shown {
            revision: 2,
            ..document("/a", 1..40)
        };
        assert!(show(&mut tokens, &revised, "j2"));
        assert_eq!(class_of(&tokens, "/a", 3), None, "the old spans are gone");
        assert_eq!(tokens.held.len(), 1);
    }

    const POOL: [&str; 6] = [
        "fn main() { let s = \"text\"; }",
        "// a comment that is long enough to wrap in a narrow view of the code",
        "    let wide = \"日本語\"; // wide",
        "\tindented(with, a, tab);",
        "x",
        "let y = 1 + 2 * 3; let z = y; let w = z; let v = w; let u = v; let t = u;",
    ];

    const CLASSES: [&str; 4] = [
        "token.keyword",
        "token.string",
        "token.comment",
        "token.none",
    ];

    /// A markdown text of the code blocks `blocks` (lines of `POOL`)
    /// between paragraphs, and the tokens of its code: each word of
    /// each code line a span, classed by `picks` in turn, as
    /// `(line, start, end, class)`.
    fn generated(
        blocks: &[Vec<usize>],
        picks: &[usize],
    ) -> (String, Vec<(usize, usize, usize, &'static str)>) {
        let mut text = String::from("Prose first, with fn and \"text\" in it.\n\n");
        let mut tokens = Vec::new();
        let mut picks = picks.iter().cycle();
        for block in blocks {
            text.push_str("```nolang\n");
            for &line in block {
                let code = POOL[line % POOL.len()];
                let number = text.lines().count() + 1;
                let mut at = 0;
                for word in code.split(' ').filter(|word| !word.is_empty()) {
                    let start = at + code[at..].find(word).expect("the word is in the line");
                    at = start + word.len();
                    let class = CLASSES[picks.next().expect("picks is not empty") % CLASSES.len()];
                    tokens.push((number, text.len() + start, text.len() + at, class));
                }
                text.push_str(code);
                text.push('\n');
            }
            text.push_str("```\n\nProse between, with let in it.\n\n");
        }
        (text, tokens)
    }

    /// A session showing `text` at `width` columns.
    fn viewing(text: &str, width: u16) -> (Session, Size, String) {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-tui-tokens-{}-{}",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        let size = Size { width, height: 60 };
        view_of(&mut session).attach(size);
        let opened = session
            .dispatch("doc.open", json!({ "path": path.to_str().unwrap() }))
            .unwrap();
        crate::view::follow(&mut session);
        (session, size, opened["path"].as_str().unwrap().to_owned())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        /// Whatever chunks arrive in whatever order, the text drawn is
        /// the text drawn without tokens, a cell that shows a byte of
        /// an arrived token has that token's class's style, and every
        /// other cell is as it was.
        #[test]
        fn chunks_in_any_order_colour_their_tokens_cells_and_change_no_text(
            blocks in prop::collection::vec(prop::collection::vec(0..POOL.len(), 1..6), 1..4),
            picks in prop::collection::vec(0..CLASSES.len(), 1..12),
            sizes in prop::collection::vec(1..4usize, 1..6),
            order in prop::collection::vec(any::<prop::sample::Index>(), 0..12),
            width in prop::sample::select(vec![24u16, 40, 100]),
            cursor in 0..12usize,
        ) {
            let (text, tokens) = generated(&blocks, &picks);
            let (mut session, size, path) = viewing(&text, width);
            let view = view_of(&mut session);
            view.area_mut().cursor = cursor.min(view.area().layout.lines.len() - 1);
            let shown = shown(view).expect("a document is shown");
            prop_assert!(view.tokens.show(&shown));
            let plain = render(view, size);

            // Chunks of consecutive code lines, as many lines as `sizes` say in turn.
            let mut lines: Vec<usize> = tokens.iter().map(|token| token.0).collect();
            lines.dedup();
            let mut chunks: Vec<&[usize]> = Vec::new();
            let mut rest = lines.as_slice();
            for size in sizes.iter().cycle() {
                if rest.is_empty() {
                    break;
                }
                let (chunk, after) = rest.split_at((*size).min(rest.len()));
                chunks.push(chunk);
                rest = after;
            }
            let mut arrived: Vec<(usize, usize, &str)> = Vec::new();
            for index in &order {
                let chunk = chunks[index.index(chunks.len())];
                let spans: Vec<_> = tokens
                    .iter()
                    .filter(|token| chunk.contains(&token.0))
                    .map(|&(_, start, end, class)| (start, end, class))
                    .collect();
                let lines = (chunk[0], chunk[chunk.len() - 1]);
                view.tokens.take("doc.progressed", &progressed(&path, 1, lines, &spans));
                view.tokens.take("doc.progressed", &progressed(&path, 2, (1, 1), &[(0, 30, "token.string")]));
                arrived.extend(spans);

                let drawn = render(view, size);
                prop_assert_eq!(text_lines(&drawn), text_lines(&plain));
                let area = view.area();
                let overlay = view.theme.resolve("cursor.line");
                for y in 1..size.height - 1 {
                    for x in 0..size.width {
                        let cell = Cell { line: area.top + usize::from(y - 1), col: usize::from(x) };
                        let class = area
                            .layout
                            .map
                            .to_source(cell)
                            .and_then(|offset| arrived.iter().find(|span| (span.0..span.1).contains(&offset)))
                            .map(|span| span.2);
                        let Some(class) = class else {
                            prop_assert_eq!(&drawn[(x, y)], &plain[(x, y)], "cell {},{}", x, y);
                            continue;
                        };
                        let mut style = view.theme.resolve(class);
                        if cell.line == area.cursor {
                            style = overlaid(style, &overlay);
                        }
                        let mut expected = plain[(x, y)].clone();
                        expected.fg = cell_style(&style).fg.expect("a cell style has a colour");
                        expected.modifier = cell_style(&style).add_modifier;
                        prop_assert_eq!(&drawn[(x, y)], &expected, "cell {},{} of {}", x, y, class);
                    }
                }
            }
        }
    }
}
