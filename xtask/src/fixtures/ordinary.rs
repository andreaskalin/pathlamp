//! Files of an ordinary kind, generated: a markdown document and a Rust
//! source file of an exact size, deterministic, about 51 bytes a line
//! (100 KiB is 2 000 lines). `cargo xtask gen-large --kind` writes them;
//! the start-up budget test (`crates/pathlamp/tests/startup_budget.rs`)
//! includes this file and makes the same ones at run time. It uses
//! nothing beyond `std`, so that it compiles in both.
//!
//! Each file is a structure of lines, some fixed and some flexible; the
//! flexible ones are filled with words to share out the bytes the fixed
//! ones leave, so that the size is exact and no line is long.

/// The fewest bytes a generated file can have.
pub const MIN_BYTES: usize = 1024;

/// The words flexible lines are made of, in turn.
const WORDS: [&str; 24] = [
    "reader", "pager", "window", "column", "markdown", "source", "token", "line", "budget",
    "frame", "terminal", "outline", "search", "match", "anchor", "scroll", "status", "layout",
    "theme", "glyph", "cursor", "buffer", "index", "render",
];

/// One line of a generated file.
enum Line {
    /// Exactly this text.
    Fixed(String),
    /// Words between a prefix and a suffix.
    Flexible {
        prefix: String,
        suffix: &'static str,
    },
}

fn fixed(text: impl Into<String>) -> Line {
    Line::Fixed(text.into())
}

fn flexible(prefix: impl Into<String>, suffix: &'static str) -> Line {
    Line::Flexible {
        prefix: prefix.into(),
        suffix,
    }
}

/// How many lines a file of `bytes` bytes has: about 51 bytes each.
fn lines_for(bytes: usize) -> usize {
    bytes * 2000 / 102_400
}

/// A markdown document of exactly `bytes` bytes, at least 1 KiB:
/// sections with headings of three depths, a paragraph, a list and a
/// fenced Rust block each, and a closing paragraph.
pub fn markdown(bytes: usize) -> String {
    let lines = lines_for(bytes);
    let mut structure = Vec::with_capacity(lines);
    let section = 19;
    for n in 0..lines / section {
        let depth = "#".repeat(1 + n % 3);
        structure.push(fixed(format!("{depth} Part {}", n + 1)));
        structure.push(fixed(""));
        structure.extend((0..5).map(|_| flexible("", "")));
        structure.push(fixed(""));
        structure.extend((0..4).map(|_| flexible("- ", "")));
        structure.push(fixed(""));
        structure.push(fixed("```rust"));
        structure.extend((0..3).map(|m| flexible(format!("let value_{m} = \""), "\";")));
        structure.push(fixed("```"));
        structure.push(fixed(""));
    }
    while structure.len() < lines {
        structure.push(flexible("", ""));
    }
    fill(&structure, bytes)
}

/// A Rust source file of exactly `bytes` bytes, at least 1 KiB: a
/// module comment, then functions with doc comments, comments and
/// strings, and closing comments.
pub fn rust(bytes: usize) -> String {
    let lines = lines_for(bytes);
    let mut structure = Vec::with_capacity(lines);
    structure.push(fixed(
        "//! Generated Rust source of an ordinary size, for timing.",
    ));
    structure.push(fixed(""));
    let function = 10;
    for n in 0..lines.saturating_sub(2) / function {
        structure.push(flexible("/// ", ""));
        structure.push(flexible("/// ", ""));
        structure.push(fixed(format!("pub fn item_{n}(count: usize) -> String {{")));
        structure.push(flexible("    // ", ""));
        structure.push(flexible("    let text = \"", "\";"));
        structure.push(flexible("    let more = \"", "\";"));
        structure.push(flexible("    // ", ""));
        structure.push(fixed("    format!(\"{text}{more}{count}\")"));
        structure.push(fixed("}"));
        structure.push(fixed(""));
    }
    while structure.len() < lines {
        structure.push(flexible("// ", ""));
    }
    fill(&structure, bytes)
}

/// The lines of `structure`, each ended by a newline, with the bytes
/// left by the fixed parts shared out among the flexible lines.
fn fill(structure: &[Line], bytes: usize) -> String {
    assert!(
        bytes >= MIN_BYTES,
        "a generated file has at least {MIN_BYTES} bytes"
    );
    let set: usize = structure
        .iter()
        .map(|line| match line {
            Line::Fixed(text) => text.len() + 1,
            Line::Flexible { prefix, suffix } => prefix.len() + suffix.len() + 1,
        })
        .sum();
    let count = structure
        .iter()
        .filter(|line| matches!(line, Line::Flexible { .. }))
        .count();
    let room = bytes - set;
    let (width, wider) = (room / count, room % count);
    assert!(width > 0, "{bytes} bytes leave no room for words");
    let mut text = String::with_capacity(bytes);
    let mut next_word = 0;
    let mut flexible = 0;
    for line in structure {
        match line {
            Line::Fixed(fixed) => text.push_str(fixed),
            Line::Flexible { prefix, suffix } => {
                text.push_str(prefix);
                let width = width + usize::from(flexible < wider);
                text.push_str(&words(width, &mut next_word));
                text.push_str(suffix);
                flexible += 1;
            }
        }
        text.push('\n');
    }
    text
}

/// Words from [`WORDS`], from `next` on, cut to exactly `width` bytes
/// and never ending in a space.
fn words(width: usize, next: &mut usize) -> String {
    let mut text = String::with_capacity(width + 12);
    while text.len() < width {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(WORDS[*next % WORDS.len()]);
        *next += 1;
    }
    text.truncate(width);
    if text.ends_with(' ') {
        text.pop();
        text.push('s');
    }
    text
}
