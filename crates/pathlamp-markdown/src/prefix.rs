//! What the blocks around a paragraph take off the start of its lines:
//! the markers of quotes and the indents of list items and footnotes.
//!
//! comrak joins what is left of the lines and parses that, so a line of its
//! text starts after the prefix of the line in the source.

use pathlamp_text::byte_order_mark_len;

/// The columns a tab leads to are multiples of this.
const TAB_STOP: usize = 4;

/// Text this many columns into a block starts no other block in it.
const CODE_INDENT: usize = 4;

/// The columns of indent that lead into a footnote definition.
const FOOTNOTE_INDENT: usize = 4;

/// A block around a paragraph.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Container {
    pub(crate) kind: ContainerKind,
    /// The line the block starts on.
    pub(crate) line: usize,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ContainerKind {
    /// A quote or an alert.
    Quote,
    /// A list item whose content is this many columns into its parent's.
    Item(usize),
    Footnote,
}

/// What comrak takes off the start of a line of a paragraph.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Prefix {
    /// The bytes taken off.
    pub(crate) len: usize,
    /// The spaces comrak puts before the rest, for the part that is left of
    /// a tab that a block splits.
    pub(crate) spaces: usize,
    /// The bytes of indent left in the rest: a lazy continuation line keeps
    /// it.
    pub(crate) indent: usize,
}

/// The prefix of line number `number`, `line`, in a paragraph in `around`,
/// the blocks around it from the outermost in.
pub(crate) fn prefix(line: &str, number: usize, around: &[Container]) -> Prefix {
    let mut walk = Walk::new(line, number);
    let lazy = !around.iter().all(|block| walk.enter(block, number));
    let indent = walk.blanks();
    if !lazy {
        return Prefix {
            len: walk.at + indent,
            spaces: 0,
            indent: 0,
        };
    }
    // The tab that is split is taken off as a whole.
    let split = usize::from(walk.left > 0);
    Prefix {
        len: walk.at + split,
        spaces: walk.left,
        indent: indent - split,
    }
}

/// How many columns the content of the task item in `around` whose marker
/// is on `line`, number `number`, is into its parent's. comrak does not say
/// it, as it does for other items.
pub(crate) fn task_indent(line: &str, number: usize, around: &[Container]) -> usize {
    let mut walk = Walk::new(line, number);
    for block in around {
        walk.enter(block, number);
    }
    let offset = walk.indent();
    walk.advance(offset);
    // A bullet, or digits and a delimiter.
    let digits = walk.rest().iter().take_while(|b| b.is_ascii_digit());
    let marker = digits.count() + 1;
    walk.advance(marker);
    let space = walk.indent();
    // More than four columns, or a blank rest of the line: one is the
    // marker's.
    let space = if walk.blanks() == walk.rest().len() || space > 4 {
        1
    } else {
        space
    };
    offset + marker + space
}

/// A walk over the start of a line, as comrak goes over it.
pub(crate) struct Walk<'a> {
    line: &'a [u8],
    /// The byte the walk is at.
    pub(crate) at: usize,
    column: usize,
    /// The columns left of the tab at `at`, when a part of it is taken.
    left: usize,
}

impl<'a> Walk<'a> {
    /// At the start of `line`, number `number`: after a byte order mark,
    /// which comrak passes over on the first line only.
    pub(crate) fn new(line: &'a str, number: usize) -> Self {
        let mark = if number == 1 {
            byte_order_mark_len(line)
        } else {
            0
        };
        Walk {
            line: line.as_bytes(),
            at: mark,
            column: 0,
            left: 0,
        }
    }

    pub(crate) fn rest(&self) -> &'a [u8] {
        &self.line[self.at..]
    }

    /// How many bytes ahead are spaces and tabs.
    pub(crate) fn blanks(&self) -> usize {
        let blank = |b: &&u8| matches!(b, b' ' | b'\t');
        self.rest().iter().take_while(blank).count()
    }

    /// How many columns those are.
    pub(crate) fn indent(&self) -> usize {
        let blanks = &self.rest()[..self.blanks()];
        blanks.iter().fold(self.column, column_after) - self.column
    }

    /// Take what leads into `block` on line `number`; `false` when the line
    /// does not lead into it.
    fn enter(&mut self, block: &Container, number: usize) -> bool {
        let opens = block.line == number;
        match block.kind {
            ContainerKind::Quote => {
                let indent = self.indent();
                if indent >= CODE_INDENT || self.rest().get(self.blanks()) != Some(&b'>') {
                    return false;
                }
                self.advance(indent + 1);
                if self.blanks() > 0 {
                    self.advance(1);
                }
            }
            ContainerKind::Footnote if opens => {
                let label = self.rest().windows(2).position(|pair| pair == b"]:");
                let end = self.at + label.map_or(0, |i| i + 2);
                while self.at < end {
                    self.advance(1);
                }
                self.advance(self.indent());
            }
            ContainerKind::Footnote => return self.take_indent(FOOTNOTE_INDENT),
            // The marker is where the other lines have the indent.
            ContainerKind::Item(width) if opens => self.advance(width),
            ContainerKind::Item(width) => return self.take_indent(width),
        }
        true
    }

    fn take_indent(&mut self, width: usize) -> bool {
        let deep = self.indent() >= width;
        if deep {
            self.advance(width);
        }
        deep
    }

    pub(crate) fn advance(&mut self, columns: usize) {
        let to = self.column + columns;
        while self.column < to
            && let Some(byte) = self.line.get(self.at)
        {
            let after = column_after(self.column, byte);
            self.column = after.min(to);
            self.left = after - self.column;
            self.at += usize::from(self.left == 0);
        }
    }
}

/// The column after `byte` at `column`: a tab leads to the next tab stop.
fn column_after(column: usize, byte: &u8) -> usize {
    match byte {
        b'\t' => (column / TAB_STOP + 1) * TAB_STOP,
        _ => column + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ContainerKind::{Footnote, Item, Quote};

    /// The prefix of `line` in blocks that all start on the line before it.
    fn later(line: &str, around: &[ContainerKind]) -> (usize, usize, usize) {
        let around: Vec<_> = around
            .iter()
            .map(|&kind| Container { kind, line: 1 })
            .collect();
        let Prefix {
            len,
            spaces,
            indent,
        } = prefix(line, 2, &around);
        (len, spaces, indent)
    }

    #[test]
    fn a_line_in_all_blocks_loses_its_whole_indent() {
        assert_eq!(later("  a", &[]), (2, 0, 0));
        assert_eq!(later(" >  a", &[Quote]), (4, 0, 0));
        assert_eq!(later("\t a", &[Item(2)]), (2, 0, 0));
        assert_eq!(later(">\t  a", &[Quote, Item(2)]), (4, 0, 0));
        assert_eq!(later("    a", &[Footnote]), (4, 0, 0));
    }

    #[test]
    fn a_lazy_line_keeps_the_indent_past_the_blocks_it_is_in() {
        assert_eq!(later(" a", &[Item(2)]), (0, 0, 1));
        assert_eq!(later("  a", &[Quote]), (0, 0, 2));
        assert_eq!(later(">  a", &[Quote, Item(2)]), (2, 0, 1));
        assert_eq!(later("    > a", &[Quote]), (0, 0, 4));
        assert_eq!(later("\ta", &[Item(3), Item(2)]), (1, 1, 0));
        assert_eq!(
            later("> \t\ta", &[Quote, Item(3), Item(2), Item(2)]),
            (4, 1, 0)
        );
    }

    #[test]
    fn a_byte_order_mark_is_passed_over_on_the_first_line() {
        let quote = [Container {
            kind: Quote,
            line: 1,
        }];
        assert_eq!(prefix("\u{feff}> a", 1, &quote).len, 5);
        assert_eq!(prefix("\u{feff}a", 1, &[]).len, 3);
        assert_eq!(prefix("\u{feff}a", 2, &[]).len, 0);
        // It has no width.
        assert_eq!(task_indent("\u{feff}- [ ] a", 1, &[]), 2);
    }

    #[test]
    fn the_line_a_block_starts_on_has_its_marker() {
        let on = |kind| Container { kind, line: 1 };
        assert_eq!(prefix("> - a", 1, &[on(Quote), on(Item(2))]).len, 4);
        assert_eq!(
            prefix("[^\u{e9}]:\t- a", 1, &[on(Footnote), on(Item(2))]).len,
            9
        );
        assert_eq!(task_indent(">   1.  [ ] a", 1, &[on(Quote)]), 6);
        assert_eq!(task_indent("-      [ ]", 1, &[]), 2);
        assert_eq!(task_indent("- a", 1, &[]), 2);
    }
}
