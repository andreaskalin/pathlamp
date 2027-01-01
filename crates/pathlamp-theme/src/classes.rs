//! The class vocabulary: the dotted class names layout puts on runs.

/// Every element class a reader sees, in document order of introduction.
///
/// `dir`, `dir.directory`, `dir.file`, `dir.hidden` and `dir.error` are
/// the classes of a directory document's entries (the quiet tree): the
/// name of a folder, of a file or a symlink, of a hidden entry (a
/// dotfile, hidden wins over the role), and of an entry that could not
/// be read; the message after an entry's name is `dir.hidden` (dim). A
/// link run in a `dir.*` class takes the class's style only: no link
/// colour, no underline. `dir` is what the others fall back to.
///
/// `results.link` is the class of a `results` document's line links
/// (`git.status`, the search lists, `sym.callers`, ...): the built-in
/// themes give it a colour and no underline, so the list is quiet. A
/// link run in this class takes the class's style only, no link look;
/// a user theme may add an underline to it.
///
/// `diff.meta`, `diff.hunk`, `diff.added`, `diff.removed` and
/// `diff.context` are the classes of a diff document's lines: a header
/// line, an `@@` line, and a hunk line's code by its side (the code of an
/// added or a context line is plain, its tokens show);
/// `diff.added.marker`, `diff.removed.marker` and `diff.context.marker`
/// are a hunk line's marker. The change marks in the gutter of a file's
/// normal view (`+`, `~`, `-`) are `diff.added.marker`,
/// `diff.changed.marker` and `diff.removed.marker`: the cell of each is
/// the client's, outside the layout.
///
/// `diagram.node`, `diagram.edge`, `diagram.label` and `diagram.group`
/// are the parts of a diagram drawn in a code block's frame: the outline
/// of a node (or the bar of a task), a line between nodes, text, and the
/// frame round a group with its title. Their characters tell them apart
/// where there is no colour.
///
/// `math.inline` is a formula within text and `math.block` one of its own,
/// in a fence or not. Where it is not drawn, it is its TeX as it is written.
///
/// The last eight are the client's, not layout's: `cursor.line` is an
/// overlay, not a class of its own: the cursor line's runs keep the style
/// of their own class, and the modifiers of `cursor.line` (bold) are
/// merged on top of each. It sets no colour, so it never hides what a
/// run means. `cursor.entry` is the overlay that takes its place on the
/// row of a list that the cursor is on, where bold would not be seen on
/// a name that is bold already (reverse, no colour). `cursor` is an
/// overlay too (reverse, no colour) on the cells of the character the
/// column cursor stands on, and so is `selection` on the cells of the
/// selected text. `status`, `status.pending`, `status.message` and
/// `status.position` style the parts of the status line (reverse).
///
/// Token classes (`token.keyword`, ...) are not here: they are the fixed
/// taxonomy `pathlamp_model::TOKEN_CLASSES`, mapped in the built-in theme
/// files.
pub const ELEMENT_CLASSES: &[&str] = &[
    "text",
    "emphasis",
    "strong",
    "strike",
    "link",
    "image",
    "code.inline",
    "math.inline",
    "html.inline",
    "footnote.ref",
    "heading.1",
    "heading.2",
    "heading.3",
    "heading.4",
    "heading.5",
    "heading.6",
    "heading.1.prefix",
    "heading.2.prefix",
    "heading.3.prefix",
    "heading.4.prefix",
    "heading.5.prefix",
    "heading.6.prefix",
    "rule",
    "list.marker",
    "list.task.done",
    "list.task.todo",
    "quote.bar",
    "alert.note",
    "alert.tip",
    "alert.important",
    "alert.warning",
    "alert.caution",
    "alert.note.title",
    "alert.tip.title",
    "alert.important.title",
    "alert.warning.title",
    "alert.caution.title",
    "code.block",
    "code.frame",
    "code.lang",
    "math.block",
    "diagram.node",
    "diagram.edge",
    "diagram.label",
    "diagram.group",
    "table.border",
    "table.header",
    "prefix",
    "html.block",
    "dir",
    "dir.directory",
    "dir.file",
    "dir.hidden",
    "dir.error",
    "results.link",
    "blame.id",
    "blame.author",
    "blame.date",
    "diff.meta",
    "diff.hunk",
    "diff.added",
    "diff.removed",
    "diff.context",
    "diff.added.marker",
    "diff.removed.marker",
    "diff.context.marker",
    "diff.changed.marker",
    "cursor.line",
    "cursor.entry",
    "cursor",
    "selection",
    "status",
    "status.pending",
    "status.message",
    "status.position",
];

/// Classes that are intentionally unstyled in the built-in themes: they
/// resolve to the terminal's default foreground.
pub const PLAIN_CLASSES: &[&str] = &[
    "text",
    "prefix",
    "dir",
    "dir.file",
    "diff.added",
    "diff.context",
    "diff.context.marker",
];
