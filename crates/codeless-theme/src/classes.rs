//! The class vocabulary: the dotted class names layout puts on runs.

/// Every element class a reader sees, in document order of introduction.
///
/// Token classes (`token.keyword`, ...) are not here; milestone 4 adds
/// them by extending the built-in theme files.
pub const ELEMENT_CLASSES: &[&str] = &[
    "text",
    "emphasis",
    "strong",
    "strike",
    "link",
    "image",
    "code.inline",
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
    "table.border",
    "table.header",
    "prefix",
    "html.block",
];

/// Classes that are intentionally unstyled in the built-in themes: they
/// resolve to the terminal's default foreground.
pub const PLAIN_CLASSES: &[&str] = &["text", "prefix"];
