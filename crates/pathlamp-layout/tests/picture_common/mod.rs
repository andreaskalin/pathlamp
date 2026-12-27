//! Shared by the tests of a picture's room (markdown 6, room-for-pictures):
//! formulas alone in their paragraph and in a fence, and the containers one
//! may be in, with what is drawn in front of its rows there.
#![allow(dead_code)]

use pathlamp_layout::{Drawing, PictureSize};
use pathlamp_model::{Block, BlockKind};

/// On one line, on several, and in a fence.
pub const FORMULAS: [&str; 3] = [
    "$$x^2$$\n",
    "$$\nx^2\n= y\n$$\n",
    "```math\nx^2\n= y\n```\n",
];

/// A container of a block.
pub struct Context {
    /// What is above the block.
    pub above: &'static str,
    /// What the block's first line and the others begin with.
    pub written: (&'static str, &'static str),
    /// What the block's first row and the others begin with.
    pub shown: (&'static str, &'static str),
    /// Whether a fence can be there.
    pub fence: bool,
}

const fn context(
    above: &'static str,
    written: (&'static str, &'static str),
    shown: (&'static str, &'static str),
) -> Context {
    Context {
        above,
        written,
        shown,
        fence: true,
    }
}

pub const CONTEXTS: &[Context] = &[
    // The first thing of an item, and later.
    context("", ("- ", "  "), ("• ", "  ")),
    context("- item\n\n", ("  ", "  "), ("  ", "  ")),
    context("- item\n", ("1. ", "   "), ("1. ", "   ")),
    // The box of a task needs text beside it.
    Context {
        fence: false,
        ..context("", ("- [ ] ", "  "), ("• ☐ ", "    "))
    },
    context("", ("> ", "> "), ("│ ", "│ ")),
    context("> said\n>\n", ("> ", "> "), ("│ ", "│ ")),
    context("> [!NOTE]\n", ("> ", "> "), ("│ ", "│ ")),
    // A footnote's blocks have no prefix.
    context("a[^1]\n\n", ("[^1]: ", "    "), ("", "")),
    context("a[^1]\n\n[^1]: note\n\n", ("    ", "    "), ("", "")),
    // A quote in a list, first and later, and a list in a quote.
    context("", ("- > ", "  > "), ("• │ ", "  │ ")),
    context("- item\n\n", ("  > ", "  > "), ("  │ ", "  │ ")),
    context("", ("> - ", ">   "), ("│ • ", "│   ")),
];

/// `formula` in the container `context`; `None` where it cannot be.
pub fn inside(context: &Context, formula: &str) -> Option<String> {
    if formula.starts_with("```") && !context.fence {
        return None;
    }
    let (first, others) = context.written;
    let mut md = context.above.to_owned();
    for (n, line) in formula.lines().enumerate() {
        md.push_str(if n == 0 { first } else { others });
        md.push_str(line);
        md.push('\n');
    }
    Some(md)
}

/// The ids of the formulas that are blocks, at any depth, in order.
pub fn formulas(blocks: &[Block]) -> Vec<String> {
    let own = |block: &Block| matches!(block.kind, BlockKind::Math { .. });
    let of = |block: &Block| {
        let id = own(block).then(|| block.id.clone());
        id.into_iter().chain(formulas(&block.children))
    };
    blocks.iter().flat_map(of).collect()
}

pub fn sized(cols: u16, rows: u16) -> Drawing {
    Drawing::Picture(PictureSize { cols, rows })
}
