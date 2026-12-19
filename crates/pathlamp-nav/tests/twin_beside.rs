//! Re-anchoring beside a twin (release 2, reanchor-twin-below): a block
//! that ends with the same lines as the one the reader is at the end of
//! is added directly below it, or directly above it. Nothing above the
//! reader's line changed in the first case, and nothing below it in the
//! second, so the line keeps its place, or moves by exactly the lines
//! added.

use pathlamp_nav::{Stage, re_anchor};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// The 1-based line of `offset` in `text`.
fn line_at(text: &str, offset: usize) -> usize {
    text[..offset].matches('\n').count() + 1
}

/// Where line `line` (1-based) of `old` is in `new`: its line there.
fn moved_line(old: &str, new: &str, line: usize) -> (usize, Stage) {
    let offset: usize = old.split_inclusive('\n').take(line - 1).map(str::len).sum();
    let store = |text: &str| TextStore::from_bytes(text.as_bytes());
    let (found, stage) = re_anchor(&store(old), &store(new), &[], &[], offset);
    (line_at(new, found), stage)
}

fn text_of(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

fn line_text(text: &str, line: usize) -> &str {
    text.lines().nth(line - 1).unwrap()
}

/// How a body line is made from a name and a number.
type BodyLine = fn(&str, usize) -> String;

/// The kinds of block, each with an own head and body per name, and a
/// common end of 12 lines of which the last `k` are taken.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Rust,
    Python,
    Yaml,
}

const RUST_END: [&str; 12] = [
    "    let cfg = load(file)?;",
    "    validate(&cfg)?;",
    "    file.flush()?;",
    "    log(\"stored\");",
    "    cleanup(&cfg);",
    "    audit(&cfg);",
    "    file.seek(0)?;",
    "    file.sync()?;",
    "    report(&cfg);",
    "    release(file);",
    "    Ok(())",
    "}",
];
const PYTHON_END: [&str; 12] = [
    "        cfg = self.load()",
    "        self.validate(cfg)",
    "        self.flush()",
    "        self.log('stored')",
    "        self.cleanup(cfg)",
    "        self.audit(cfg)",
    "        self.seek(0)",
    "        self.sync()",
    "        self.report(cfg)",
    "        self.release()",
    "        self.save()",
    "        return True",
];
const YAML_END: [&str; 12] = [
    "  image: registry/base",
    "  env: prod",
    "  ports: [80, 443]",
    "  volumes: [data]",
    "  user: service",
    "  workdir: /srv",
    "  healthcheck: ok",
    "  logging: json",
    "  memory: 512m",
    "  cpus: 2",
    "  network: backend",
    "  restart: always",
];

impl Kind {
    /// A block named `name` ending with its last `k` common lines.
    fn block(self, name: &str, k: usize) -> Vec<String> {
        let (head, body, end): (String, BodyLine, &[&str; 12]) = match self {
            Kind::Rust => (
                format!("fn {name}(file: &File) -> Result<(), Error> {{"),
                |n, i| format!("    let {n}{i} = read(file, {i})?;"),
                &RUST_END,
            ),
            Kind::Python => (
                format!("    def {name}(self):"),
                |n, i| format!("        x{i} = {n}.part({i})"),
                &PYTHON_END,
            ),
            Kind::Yaml => (
                format!("- name: {name}"),
                |n, i| format!("  label{i}: {n}-{i}"),
                &YAML_END,
            ),
        };
        let mut lines = vec![head];
        lines.extend((0..6).map(|i| body(name, i)));
        lines.extend(end[12 - k..].iter().map(|l| (*l).to_owned()));
        lines
    }

    /// The separator between blocks.
    fn gap(self) -> Option<String> {
        match self {
            Kind::Yaml => None,
            _ => Some(String::new()),
        }
    }

    fn head(self) -> Vec<String> {
        match self {
            Kind::Rust => vec!["use a;".into(), "use b;".into(), String::new()],
            Kind::Python => vec!["class A:".into()],
            Kind::Yaml => vec!["# services".into()],
        }
    }
}

/// The document with the blocks `names` in turn, a head, and a tail.
fn document(kind: Kind, names: &[&str], k: usize) -> String {
    let mut lines = kind.head();
    for name in names {
        lines.extend(kind.block(name, k));
        lines.extend(kind.gap());
    }
    lines.extend((0..20).map(|i| format!("# tail {i}")));
    text_of(&lines)
}

/// The 1-based lines of the end of block `name` in `names`: the last
/// line, the line before it, and the blank line after it (YAML has none:
/// the line after the block is the first line of the next one, which is
/// another line once a block is added there).
fn places(kind: Kind, names: &[&str], k: usize, name: &str) -> Vec<(usize, &'static str)> {
    let mut at = kind.head().len();
    for n in names {
        at += kind.block(n, k).len() + kind.gap().iter().count();
        if *n == name {
            let last = at - kind.gap().iter().count();
            let mut places = vec![
                (last, "the last line"),
                (last - 1, "the line before the last"),
            ];
            if kind.gap().is_some() {
                places.push((last + 1, "the blank line after the block"));
            }
            return places;
        }
    }
    panic!("no block {name}");
}

const KS: [usize; 4] = [2, 3, 8, 12];
const KINDS: [Kind; 3] = [Kind::Rust, Kind::Python, Kind::Yaml];

/// A block `c` is added below block `a`, or above it; the places of `a`
/// keep their line, or move by the lines added.
fn check_all(below: bool) {
    let mut failures = Vec::new();
    for kind in KINDS {
        for k in KS {
            let old = document(kind, &["a", "b"], k);
            let new = if below {
                document(kind, &["a", "c", "b"], k)
            } else {
                document(kind, &["c", "a", "b"], k)
            };
            let added = new.lines().count() - old.lines().count();
            let shift = if below { 0 } else { added };
            assert_eq!(
                added,
                kind.block("c", k).len() + kind.gap().iter().count(),
                "premise: the lines added"
            );
            for (line, what) in places(kind, &["a", "b"], k, "a") {
                let want = line + shift;
                assert_eq!(
                    line_text(&old, line),
                    line_text(&new, want),
                    "premise: the same text at the wanted line ({kind:?}, k={k}, {what})"
                );
                let (got, stage) = moved_line(&old, &new, line);
                if got != want {
                    failures.push(format!(
                        "{kind:?}, ends with {k} equal lines, cursor on {what} (line {line}, \
                         {:?}): landed on line {got} ({stage:?}), wanted {want}",
                        line_text(&old, line)
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn a_block_added_below_with_the_same_end_does_not_take_the_reader() {
    check_all(true);
}

#[test]
fn a_block_added_above_with_the_same_end_moves_the_reader_by_the_lines_added() {
    check_all(false);
}

/// An exact copy of the block added below it: nothing above the reader
/// changed, so the line keeps its number even though the two copies
/// cannot be told apart by their text.
#[test]
fn a_copy_of_the_whole_block_added_below_does_not_take_the_reader() {
    let mut failures = Vec::new();
    for kind in KINDS {
        for k in KS {
            let old = document(kind, &["a", "b"], k);
            let new = document(kind, &["a", "a", "b"], k);
            for (line, what) in places(kind, &["a", "b"], k, "a") {
                let (got, stage) = moved_line(&old, &new, line);
                if got != line {
                    failures.push(format!(
                        "{kind:?}, ends with {k} equal lines, cursor on {what} (line {line}): \
                         landed on line {got} ({stage:?}), wanted {line}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// An exact copy added above: reading the change as an insertion above
/// the reader (the line moves down) or below it (it stays) are equally
/// right, so only demanded: the reader lands in one of the two copies,
/// on a line with the same text, and not on a block of another name.
#[test]
fn a_copy_of_the_whole_block_added_above_leaves_the_reader_in_a_copy() {
    let mut failures = Vec::new();
    for kind in KINDS {
        for k in KS {
            let old = document(kind, &["a", "b"], k);
            let new = document(kind, &["a", "a", "b"], k);
            let added = new.lines().count() - old.lines().count();
            for (line, what) in places(kind, &["a", "b"], k, "a") {
                let (got, stage) = moved_line(&old, &new, line);
                if got != line && got != line + added {
                    failures.push(format!(
                        "{kind:?}, ends with {k} equal lines, cursor on {what} (line {line}): \
                         landed on line {got} ({stage:?}), wanted {line} or {}",
                        line + added
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

// The property.
//
// The text has `n` lines of few kinds. Line `i` is any line with at least
// two lines below it. A block is inserted at `p >= i + 2`, beyond the
// nearest line below: 0 to 3 lines of its own, then a copy of the lines
// `i - before` to `i + end`. Nothing above `p` changed, so line `i` and
// its nearest neighbour are in the lines the texts have in common at the
// top.
//
// That is the only right answer when the block is inserted below the
// line: reading the change as an insertion above the line (possible when
// the block's end repeats the lines before `p`, so that line `i` is in
// the common bottom too) is as short an edit, but it moves a line whose
// whole surroundings above it are untouched, and which the reader sees
// unchanged. The story decides for the top: nothing above the line
// changed, so it keeps its line number. Nothing is assumed or discarded.

fn alphabet() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["", "", "}", "}", "    Ok(())", "x", "y"]).prop_map(str::to_owned)
}

fn common_top(old: &[String], new: &[String]) -> usize {
    old.iter().zip(new).take_while(|(a, b)| a == b).count()
}

proptest! {
    #[test]
    fn a_block_of_the_lines_around_it_added_below_leaves_the_line_where_it_is(
        old in prop::collection::vec(alphabet(), 6..40),
        at in any::<prop::sample::Index>(),
        before in 0usize..=10,
        end in 0usize..=1,
        gap in prop_oneof![3 => Just(0usize), 1 => 1usize..=3],
        own in 0usize..=3,
    ) {
        // 0-based `i`, with two lines below it.
        let i = at.index(old.len() - 2);
        let first = i.saturating_sub(before);
        let mut block: Vec<String> = (0..own).map(|n| format!("own {n}")).collect();
        block.extend_from_slice(&old[first..=(i + end)]);
        let p = (i + 2 + gap).min(old.len());
        let mut new = old.clone();
        new.splice(p..p, block.clone());
        // The premises.
        prop_assert!(p >= i + 2 && p <= old.len());
        prop_assert_eq!(new.len(), old.len() + block.len());
        prop_assert!(i + 1 < common_top(&old, &new), "nothing above {} changed", p);
        let (got, stage) = moved_line(&text_of(&old), &text_of(&new), i + 1);
        prop_assert_eq!(
            got, i + 1,
            "line {} of {:?} with {:?} inserted before line {} ({:?})",
            i + 1, old, block, p + 1, stage
        );
    }
}
