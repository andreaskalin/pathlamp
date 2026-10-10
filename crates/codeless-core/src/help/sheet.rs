//! The key sheet in front of the help's reference (`docs/decisions.md`,
//! P43): the bindings in effect in one key context, one row per command
//! string with its first key and its label, grouped; and that as one
//! markdown table of as many pairs of columns as the client asks for.
//!
//! Pure: it takes what `keys.effective`, the label table and
//! `rpc.discover` gave, and does no I/O.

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
pub const BUDGET: usize = 45;

/// The title of the block of command strings without a label.
pub const OTHER: &str = "Other";

/// The line under a sheet that was cut.
pub const MORE_BELOW: &str = "More keys are in the reference below.";

/// The keys that run `command`, the one a sheet shows first.
pub fn keys_of(_context: &str, _bound: &[Bound], _command: &str) -> Vec<String> {
    Vec::new()
}

/// The profiles `bound` comes from, in the order met.
pub fn profiles(_bound: &[Bound]) -> Vec<String> {
    Vec::new()
}

/// The sheet of `context`, whose effective bindings are `bound`;
/// `groups` are the label table's, in order, as `(name, title)`.
pub fn sheet(_context: &str, _bound: &[Bound], _groups: &[(String, String)]) -> Sheet {
    Sheet::default()
}

/// The first line of the help: the context and the profiles the sheet
/// is for, the keys that leave the help, and the key that pages on to
/// the reference.
pub fn title_line(
    _context: &str,
    _profiles: &[String],
    _back: &[String],
    _more: Option<&str>,
) -> String {
    String::new()
}

/// The sheet as markdown: one table with `columns` pairs of columns
/// (key, what it does), and under it [`MORE_BELOW`] when it was cut.
pub fn table(_sheet: &Sheet, _columns: usize) -> String {
    String::new()
}
