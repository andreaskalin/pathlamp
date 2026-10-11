//! The key sheet in front of the help's reference (`docs/decisions.md`,
//! P43): the bindings in effect in one key context, one row per command
//! string with its first key and its label, grouped; and that as one
//! markdown table of as many pairs of columns as the client asks for.
//!
//! Pure: it takes what `keys.effective`, the label table and
//! `rpc.discover` gave, and does no I/O.

use codeless_text::sanitise;

use super::code;

/// One binding in effect in the context the sheet is for, as
/// `keys.effective` lists it, with what the label table and
/// `rpc.discover` say of its command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    /// The key sequence in canonical notation.
    pub keys: String,
    /// The bound command string.
    pub command: String,
    /// The layer it comes from: `base`, `profile:<name>` or `user`.
    pub origin: String,
    /// The context that holds it: the sheet's, or the one it fell
    /// through to.
    pub context: String,
    /// The label table's entry for the command string, if it has one.
    pub labelled: Option<Labelled>,
    /// The first sentence of the command's description, if
    /// `rpc.discover` knows the command.
    pub summary: Option<String>,
}

/// What the label table says of a command string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labelled {
    pub group: String,
    pub label: String,
    /// The entry's place in the table: the order within a group.
    pub rank: usize,
}

/// What a row says its key does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    /// The label of the label table.
    Label(String),
    /// The command's summary, markdown, for a command string without a
    /// label.
    Summary(String),
    /// The command string, for one `rpc.discover` does not know either.
    Command(String),
}

/// One command string in effect: its first key and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    pub text: Text,
    /// Whether a binding of the `user` layer runs it: such a row is
    /// never cut.
    pub user: bool,
    /// The key context that holds the binding: the section of the
    /// reference the row's entry is in.
    pub context: String,
    /// The bound command string.
    pub command: String,
}

/// A titled run of rows: a group, the context's own keys, or the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub title: String,
    pub rows: Vec<Row>,
}

/// The sheet: its blocks in order, and whether rows were left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sheet {
    pub blocks: Vec<Block>,
    pub cut: bool,
}

/// How many rows one screen holds: a sheet with more shows whole blocks
/// up to this many.
pub const BUDGET: usize = 48;

/// The title of the block of command strings without a label.
pub const OTHER: &str = "Other";

/// The line under a sheet that was cut.
pub const MORE_BELOW: &str = "More keys are in the reference below.";

/// Where a binding stands among the keys of its command string, the
/// lowest first: a key of the context itself before one fallen through
/// to, the user's before a shipped one, fewer keys in the sequence, no
/// modifier, the profile's before the base layer's, the shorter
/// notation; the order listed decides among equals.
fn standing(context: &str, bound: &Bound) -> (bool, bool, usize, bool, bool, usize) {
    let modified = ["ctrl-", "alt-", "shift-"]
        .iter()
        .any(|modifier| bound.keys.contains(modifier));
    (
        bound.context != context,
        bound.origin != USER,
        bound.keys.split(' ').count(),
        modified,
        !bound.origin.starts_with(PROFILE),
        bound.keys.chars().count(),
    )
}

/// The origin of a binding of the user's layer.
const USER: &str = "user";

/// What the origin of a profile's binding starts with.
const PROFILE: &str = "profile:";

/// The keys that run `command` among `bound`, the effective bindings of
/// `context`, the one a sheet shows first.
pub fn keys_of(context: &str, bound: &[Bound], command: &str) -> Vec<String> {
    let mut keys: Vec<&Bound> = bound.iter().filter(|b| b.command == command).collect();
    keys.sort_by_key(|b| standing(context, b));
    keys.into_iter().map(|b| b.keys.clone()).collect()
}

/// The profiles `bound` comes from, in the order met.
pub fn profiles(bound: &[Bound]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in bound.iter().filter_map(|b| b.origin.strip_prefix(PROFILE)) {
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// The context whose keys every other context falls through to: it has
/// no block of its own, its keys are the groups.
const DOCUMENT: &str = "document";

/// One command string in effect, before it is a row.
struct Entry<'a> {
    first: &'a Bound,
    user: bool,
}

impl Entry<'_> {
    fn row(&self) -> Row {
        let text = match (&self.first.labelled, &self.first.summary) {
            (Some(labelled), _) => Text::Label(labelled.label.clone()),
            (None, Some(summary)) => Text::Summary(summary.clone()),
            (None, None) => Text::Command(self.first.command.clone()),
        };
        Row {
            key: self.first.keys.clone(),
            text,
            user: self.user,
            context: self.first.context.clone(),
            command: self.first.command.clone(),
        }
    }

    /// The place in the label table; a command string without a label
    /// comes after every one with.
    fn rank(&self) -> usize {
        self.first.labelled.as_ref().map_or(usize::MAX, |l| l.rank)
    }
}

/// The sheet of `context`, whose effective bindings are `bound`;
/// `groups` are the label table's, in order, as `(name, title)`.
///
/// A command string has one row, with the first of its keys (see
/// [`keys_of`]). The keys `context` holds itself are the first block,
/// unless it is `document`; the others follow as a block per group that
/// has a row, the rows in the label table's order, and a last block
/// [`OTHER`] of the command strings without a label. A sheet of more
/// than [`BUDGET`] rows keeps its blocks, in order, while they fit
/// whole; of the first that does not and of every later one only the
/// rows of user bindings stay, and the sheet is `cut` if a row went.
pub fn sheet(context: &str, bound: &[Bound], groups: &[(String, String)]) -> Sheet {
    let mut entries: Vec<Entry<'_>> = Vec::new();
    for b in bound {
        let user = b.origin == USER;
        match entries.iter_mut().find(|e| e.first.command == b.command) {
            Some(entry) => {
                entry.user |= user;
                if standing(context, b) < standing(context, entry.first) {
                    entry.first = b;
                }
            }
            None => entries.push(Entry { first: b, user }),
        }
    }
    entries.sort_by_key(Entry::rank);
    let own = |e: &Entry<'_>| context != DOCUMENT && e.first.context == context;
    let in_group = |e: &Entry<'_>, name: &str| {
        !own(e) && e.first.labelled.as_ref().is_some_and(|l| l.group == name)
    };
    let listed = |e: &Entry<'_>| groups.iter().any(|(name, _)| in_group(e, name));
    let block = |title: &str, of: &dyn Fn(&Entry<'_>) -> bool| Block {
        title: title.to_owned(),
        rows: entries.iter().filter(|e| of(e)).map(Entry::row).collect(),
    };
    let mut blocks = vec![block(&format!("{context} keys"), &own)];
    for (name, title) in groups {
        blocks.push(block(title, &|e| in_group(e, name)));
    }
    blocks.push(block(OTHER, &|e| !own(e) && !listed(e)));
    let mut room = (entries.len() > BUDGET).then_some(BUDGET);
    let over = room.is_some();
    for block in &mut blocks {
        room = room.and_then(|room| room.checked_sub(block.rows.len()));
        if over && room.is_none() {
            block.rows.retain(|row| row.user);
        }
    }
    let kept: usize = blocks.iter().map(|block| block.rows.len()).sum();
    blocks.retain(|block| !block.rows.is_empty());
    Sheet {
        blocks,
        cut: kept < entries.len(),
    }
}

/// How many of the keys that leave the help the title line names.
const BACK_KEYS: usize = 3;

/// The first line of the help: the context and the profiles the sheet
/// is for, the keys that leave the help (the first [`BACK_KEYS`] of
/// `back`), and the key that pages on to the reference.
pub fn title_line(
    context: &str,
    profiles: &[String],
    back: &[String],
    more: Option<&str>,
) -> String {
    let named: Vec<&str> = std::iter::once(context)
        .chain(profiles.iter().map(String::as_str))
        .collect();
    let mut parts = vec![format!("**Keys: {}**", named.join(", "))];
    let back: Vec<String> = back.iter().take(BACK_KEYS).map(|key| code(key)).collect();
    if let Some((last, others)) = back.split_last() {
        let keys = if others.is_empty() {
            last.clone()
        } else {
            format!("{} or {last}", others.join(", "))
        };
        parts.push(format!("{keys}: back"));
    }
    if let Some(more) = more {
        parts.push(format!("{}: all keys", code(more)));
    }
    parts.join(" · ")
}

/// `text` where a table cell may hold it: no pipe ends the cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// `text` as a table cell that shows it literally: a code span, as in
/// the reference. A backslash before a pipe cannot be written in a code
/// span in a cell (the pipe's escape would join it), so a text with
/// that pair is plain text with every punctuation character escaped.
fn literal(text: &str) -> String {
    if !text.contains("\\|") {
        return cell(&code(text));
    }
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect();
    let mut out = String::new();
    for c in sanitise(&flat).chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The two cells of a row: its key, a link to the line `line_of` gives
/// when there is one, and what it does.
fn cells(row: &Row, line_of: &dyn Fn(&Row) -> Option<usize>) -> (String, String) {
    let text = match &row.text {
        Text::Label(label) => cell(label),
        Text::Summary(summary) => cell(summary),
        Text::Command(command) => literal(command),
    };
    let key = match line_of(row) {
        Some(line) => format!("[{}](#L{line})", literal(&row.key)),
        None => literal(&row.key),
    };
    (key, text)
}

/// The sheet as markdown: one table with at most `columns` pairs of
/// columns (key, what it does), and under it [`MORE_BELOW`] when the
/// sheet was cut. A key is a link `#L<n>` to the line `line_of` gives
/// for its row, its text still the key as a code span. The blocks fill the pairs from the left, each top to
/// bottom under its title, a strong cell; no block is split, and the
/// table is as low as that allows. The first row of a markdown table is
/// its header: here the titles of the blocks the pairs start with.
pub fn table(sheet: &Sheet, columns: usize, line_of: &dyn Fn(&Row) -> Option<usize>) -> String {
    if sheet.blocks.is_empty() {
        return String::new();
    }
    let heights: Vec<usize> = sheet.blocks.iter().map(|b| b.rows.len() + 1).collect();
    let tallest = heights.iter().copied().max().unwrap_or_default();
    let filled = (tallest..)
        .map(|height| fill(&heights, height))
        .find(|pairs| pairs.len() <= columns.max(1))
        .expect("at the height of all blocks one pair holds them");
    let pairs: Vec<Vec<(String, String)>> = filled
        .iter()
        .map(|blocks| {
            blocks
                .iter()
                .flat_map(|&index| {
                    let block = &sheet.blocks[index];
                    std::iter::once((String::new(), format!("**{}**", cell(&block.title))))
                        .chain(block.rows.iter().map(|row| cells(row, line_of)))
                })
                .collect()
        })
        .collect();
    let height = pairs.iter().map(Vec::len).max().unwrap_or_default();
    let mut out = String::new();
    for line in 0..height {
        for pair in &pairs {
            match pair.get(line) {
                Some((key, text)) if key.is_empty() => out.push_str(&format!("| | {text} ")),
                Some((key, text)) => out.push_str(&format!("| {key} | {text} ")),
                None => out.push_str("| | "),
            }
        }
        out.push_str("|\n");
        if line == 0 {
            out.push_str(&"|---".repeat(2 * pairs.len()));
            out.push_str("|\n");
        }
    }
    if sheet.cut {
        out.push_str(&format!("\n{MORE_BELOW}\n"));
    }
    out
}

/// The blocks of these `heights`, by index, shared out in order over
/// pairs of columns at most `height` cells high: each pair takes blocks
/// while they fit.
fn fill(heights: &[usize], height: usize) -> Vec<Vec<usize>> {
    let mut pairs: Vec<Vec<usize>> = Vec::new();
    let mut used = height;
    for (index, block) in heights.iter().enumerate() {
        if used + block > height {
            pairs.push(Vec::new());
            used = 0;
        }
        used += block;
        pairs.last_mut().expect("pushed above").push(index);
    }
    pairs
}
