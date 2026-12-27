//! Document model types: blocks, spans, links, anchors, token classes,
//! symbols.
//!
//! Serialisable and pure; no I/O is performed.
//!
//! # Ids
//!
//! Ids are computed from tree position by [`Document::new`] (through
//! [`assign_ids`]) and by nothing else, but for the implicit links below:
//!
//! * a block's id is `b` plus its 1-based index path: the second child of
//!   the third top-level block is `b3.2`;
//! * a link's id is `l` plus its 1-based number in document order: blocks
//!   depth-first, and within a block its own spans first (`spans`, then
//!   the cells of `rows`), then its children. Spans are walked depth-first
//!   in order: a span's link, then its nested `children`.
//!
//! The links that detection adds (`implicit-path`, `implicit-symbol`,
//! found in prose after the parse) are numbered after the written ones: `l<N+1>`, `l<N+2>`,
//! ... in document order among themselves, `N` being the number of
//! links the parse has, so that a written link has the same id whether
//! detection has run or not. [`assign_ids`] is not run again.
//!
//! Styling is by class name, with one exception: a span of input that
//! carried colour (SGR sequences, P58) holds the colours and attributes
//! the input gave it in its [`SpanStyle`], colours in the theme's text
//! form. Every other span has none.

use pathlamp_text::{Pos, Range, TextStore};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a document holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DocumentKind {
    Markdown,
    Source,
    Text,
    Table,
    Directory,
    Results,
    /// The generated help (`help.open`): markdown blocks.
    Help,
    /// `git blame` of a file (`git.blame`): one `line` block per file
    /// line, with the blame gutter in front of the line's text.
    Blame,
    /// A unified diff (`git.diff`, `git.show`): one `line` block per
    /// diff line, classed by what the line is.
    Diff,
}

/// A parsed file: its text and a tree of blocks over that text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Document {
    pub id: String,
    pub kind: DocumentKind,
    pub path: String,
    pub revision: u64,
    pub text: TextStore,
    pub blocks: Vec<Block>,
    /// Source range of a leading `---` ... `---` front matter block,
    /// delimiters included. The YAML is not parsed and the block is not
    /// part of `blocks`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_matter: Option<Range>,
    /// The lower-case name of a `source` document's language (`rust`,
    /// `python`, ...); absent when none was detected and for every
    /// other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The columns between tab stops that the file's `.editorconfig`
    /// gives it, 1 to 16; absent when none does, and for a document
    /// that is not a file. A client lays the document out with it, else
    /// with the option `tabs.width`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 16))]
    pub tab_width: Option<u8>,
    /// Whether the markdown parser failed on the text: the document is then
    /// of the kind `text`. Absent when it did not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parse_failed: bool,
}

/// The revision a freshly built document starts at.
pub const INITIAL_REVISION: u64 = 1;

impl Document {
    /// Build a document and assign every block and link id from tree
    /// position, replacing any ids the given blocks carry.
    pub fn new(
        id: impl Into<String>,
        kind: DocumentKind,
        path: impl Into<String>,
        revision: u64,
        text: TextStore,
        mut blocks: Vec<Block>,
    ) -> Self {
        assign_ids(&mut blocks);
        Document {
            id: id.into(),
            kind,
            path: path.into(),
            revision,
            text,
            blocks,
            front_matter: None,
            language: None,
            tab_width: None,
            parse_failed: false,
        }
    }

    /// The document with its front matter range set.
    pub fn with_front_matter(mut self, range: Range) -> Self {
        self.front_matter = Some(range);
        self
    }

    /// The document with its language set.
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// A document of kind `text`: one `line` block per line of `text`,
    /// with no spans. A block's `source` covers the line's text without
    /// its terminator (an empty line gives an empty range). The document
    /// id is the path and the revision is [`INITIAL_REVISION`].
    pub fn from_text(path: impl Into<String>, text: TextStore) -> Self {
        let path = path.into();
        let blocks = (1..=text.line_count())
            .map(|line| {
                let start = text
                    .resolve(&pathlamp_text::PosSpec::at_line_col(line, 1))
                    .expect("line is within the store");
                let len = text.line_text(line).map_or(0, str::len);
                let end = text
                    .offset_to_pos(start.offset + len)
                    .expect("line end is a character boundary");
                Block::new(BlockKind::Line, Range { start, end })
            })
            .collect();
        Document::new(
            path.clone(),
            DocumentKind::Text,
            path,
            INITIAL_REVISION,
            text,
            blocks,
        )
    }

    /// Every link in document order.
    pub fn links(&self) -> impl Iterator<Item = &Link> {
        let mut out = Vec::new();
        collect_links(&self.blocks, &mut out);
        out.into_iter()
    }

    /// The link `id`, which is in the block with the id `block` or in one
    /// beside it in the same top-level block: found without a look at the
    /// rest of the document, unless it is not there.
    pub fn link_near(&self, block: &str, id: &str) -> Option<&Link> {
        let top = block.strip_prefix('b').and_then(|id| id.split('.').next());
        let number = top.and_then(|top| top.parse::<usize>().ok());
        let index = number.and_then(|number| number.checked_sub(1));
        let near = index.and_then(|index| self.blocks.get(index..=index));
        let mut links = Vec::new();
        collect_links(near.unwrap_or_default(), &mut links);
        let found = links.into_iter().find(|link| link.id == id);
        found.or_else(|| self.links().find(|link| link.id == id))
    }
}

fn collect_span_links<'a>(spans: &'a [Span], out: &mut Vec<&'a Link>) {
    for s in spans {
        out.extend(s.link.as_ref());
        collect_span_links(&s.children, out);
    }
}

fn collect_links<'a>(blocks: &'a [Block], out: &mut Vec<&'a Link>) {
    for b in blocks {
        collect_span_links(&b.spans, out);
        for cell in b.rows.iter().flatten() {
            collect_span_links(cell, out);
        }
        collect_links(&b.children, out);
    }
}

/// Assign block and link ids from tree position (see the crate docs).
pub fn assign_ids(blocks: &mut [Block]) {
    let mut next_link = 1;
    assign_level(blocks, "b", &mut next_link);
}

fn assign_level(blocks: &mut [Block], prefix: &str, next_link: &mut usize) {
    for (i, b) in blocks.iter_mut().enumerate() {
        let sep = if prefix == "b" { "" } else { "." };
        b.id = format!("{prefix}{sep}{}", i + 1);
        assign_span_links(&mut b.spans, next_link);
        for cell in b.rows.iter_mut().flatten() {
            assign_span_links(cell, next_link);
        }
        assign_level(&mut b.children, &b.id, next_link);
    }
}

fn assign_span_links(spans: &mut [Span], next_link: &mut usize) {
    for s in spans {
        if let Some(link) = s.link.as_mut() {
            link.id = format!("l{next_link}");
            *next_link += 1;
        }
        assign_span_links(&mut s.children, next_link);
    }
}

/// A block of a document. Its content is `children`, `spans` or `rows`,
/// whichever the kind uses; empty ones are left out of the JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Block {
    pub id: String,
    #[serde(flatten)]
    pub kind: BlockKind,
    pub source: Range,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Block>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<Span>,
    /// Table rows: each row is a list of cells, each cell a list of spans.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<Vec<Span>>>,
    /// For a `line` block of a `source` document: the line is longer
    /// than `source.long_line_threshold` and is never given to the
    /// highlighter. Absent otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guarded: bool,
    /// For a `line` block of a `directory` document: what the entry is.
    /// Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<DirEntry>,
}

/// What an entry of a directory document is, so that a client draws it
/// from this and never from its text, which a file name can imitate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DirEntry {
    pub role: EntryRole,
    /// 0 for the listed directory's own entries, one more per level of
    /// expanded folder.
    pub depth: usize,
    /// An open folder. Absent otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expanded: bool,
    /// A dotfile or an ignored entry. Absent otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// The message of an entry that could not be read or listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The role of a directory entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EntryRole {
    /// A directory, or a link to one: it sorts and expands as one.
    Directory,
    /// Any other symbolic link, a dangling one included.
    Symlink,
    /// Everything else.
    File,
}

impl Block {
    /// A block without content and without an id; [`Document::new`]
    /// assigns ids.
    pub fn new(kind: BlockKind, source: Range) -> Self {
        Block {
            id: String::new(),
            kind,
            source,
            children: Vec::new(),
            spans: Vec::new(),
            rows: Vec::new(),
            guarded: false,
            entry: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum BlockKind {
    Heading {
        level: u8,
    },
    Paragraph,
    List {
        ordered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<u64>,
        tight: bool,
    },
    Item {
        /// `Some(checked)` for a task list item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<bool>,
    },
    Quote,
    Alert {
        alert: AlertKind,
    },
    Code {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lang: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fence: Option<String>,
    },
    Table {
        alignments: Vec<Alignment>,
        /// Natural width per column: the display width of the column's
        /// widest cell (plain text, narrow ambiguous width), unwrapped.
        /// The layout may recompute it for other width options.
        widths: Vec<usize>,
    },
    Rule,
    Image,
    Html,
    Footnote {
        /// The definition's label, `1` for `[^1]:`; equal to the `target`
        /// of the footnote-reference links that point at it.
        label: String,
    },
    /// A formula alone in its paragraph, `$$…$$`, or in a fence of the
    /// language `math`. Its `spans` hold what is written.
    Math {
        /// The formula without its marks.
        tex: String,
        /// The fence, for a formula in one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fence: Option<String>,
    },
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AlertKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Alignment {
    None,
    Left,
    Center,
    Right,
}

/// Inline content of a block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Span {
    pub kind: SpanKind,
    pub source: Range,
    pub text: String,
    /// Style class such as `code.inline` or `token.keyword`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// The colours and attributes coloured input gave the span (P58),
    /// merged over its class's theme style by the client; absent on
    /// every other span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<SpanStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    /// For a `math` span, the formula without its marks; absent on every
    /// other span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tex: Option<String>,
    /// Nested spans of a container span (`emphasis`, `strong`, `strike`,
    /// `link`, `image`, whose children are the leaves of its alt text,
    /// and `math`, whose children are what is written); empty for leaf
    /// spans.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Span>,
    /// For a `break`, whether it is hard (two trailing spaces or a
    /// backslash before the line ending) or soft (a plain line ending,
    /// which layout joins as a space unless `view.join_lines` is off);
    /// absent on every other span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard: Option<bool>,
}

impl Span {
    pub fn new(kind: SpanKind, source: Range, text: impl Into<String>) -> Self {
        Span {
            kind,
            source,
            text: text.into(),
            class: None,
            style: None,
            link: None,
            tex: None,
            children: Vec::new(),
            hard: None,
        }
    }

    /// A `break` span over `source`, with text `"\n"`, `hard` or soft.
    pub fn line_break(source: Range, hard: bool) -> Self {
        Span {
            hard: Some(hard),
            ..Span::new(SpanKind::Break, source, "\n")
        }
    }

    /// Whether this is a soft `break`: a plain line ending in a
    /// paragraph.
    pub fn is_soft_break(&self) -> bool {
        self.kind == SpanKind::Break && self.hard == Some(false)
    }

    pub fn with_children(mut self, children: Vec<Span>) -> Self {
        self.children = children;
        self
    }

    pub fn with_class(mut self, class: impl Into<String>) -> Self {
        self.class = Some(class.into());
        self
    }

    pub fn with_link(mut self, link: Link) -> Self {
        self.link = Some(link);
        self
    }
}

/// The colours and attributes of a span of coloured input (P58), as its
/// SGR sequences set them. `fg` and `bg` are colours in the theme's text
/// form: a name (`red`, `bright-blue`), `indexed:N` or `#rrggbb`. A flag
/// is serialised only when it is set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct SpanStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub dim: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub strike: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub reverse: bool,
}

impl SpanStyle {
    /// Whether the style sets nothing: no colour and no attribute.
    pub fn is_plain(&self) -> bool {
        *self == SpanStyle::default()
    }
}

fn is_false(flag: &bool) -> bool {
    !*flag
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SpanKind {
    Text,
    Emphasis,
    Strong,
    Strike,
    Code,
    Link,
    Image,
    Break,
    Token,
    /// A formula within text.
    Math,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Link {
    pub id: String,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub kind: LinkKind,
}

impl Link {
    /// A link without an id; [`Document::new`] assigns ids.
    pub fn new(target: impl Into<String>, kind: LinkKind) -> Self {
        Link {
            id: String::new(),
            target: target.into(),
            title: None,
            kind,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LinkKind {
    Explicit,
    Reference,
    Autolink,
    Footnote,
    Anchor,
    ImplicitPath,
    ImplicitSymbol,
}

/// A place in a document: what history, marks, search hits and links
/// point at, and what a session holds as its current location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Location {
    pub path: String,
    pub pos: Pos,
    /// A hint for finding the place again after the file changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    /// What the client showed, so that going back restores the screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<View>,
}

impl Location {
    /// A location with neither anchor nor view.
    pub fn new(path: impl Into<String>, pos: Pos) -> Self {
        Location {
            path: path.into(),
            pos,
            anchor: None,
            view: None,
        }
    }

    /// Whether both locations are the same place for de-duplication:
    /// equal `path` and `pos.line`. `col`, `offset`, `anchor` and `view`
    /// are ignored; `==` still compares every field.
    pub fn same_place(&self, other: &Location) -> bool {
        self.path == other.path && self.pos.line == other.pos.line
    }
}

/// How to find a place again after its file changed: the nearest
/// heading's slug and a short text snippet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Anchor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_slug: Option<String>,
    pub snippet: String,
}

/// What a client showed: a 1-based source line (not a screen row, so it
/// survives a resize) and the horizontal scroll, and where in that line
/// the screen began. The two rows are counted in the client's layout:
/// nothing but the client that gave them reads them, and in a layout of
/// another size or text they are hints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct View {
    pub top_line: usize,
    pub hscroll: usize,
    /// The rows of `top_line` above the screen; none when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_row: Option<usize>,
    /// The cursor's row on the screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_row: Option<usize>,
}

/// The fixed token class taxonomy: the classes a highlighter may put on a
/// `token` span. Styling is by class, so a theme maps each of these to an
/// abstract style; a highlighter never produces colours.
pub const TOKEN_CLASSES: &[&str] = &[
    "token.keyword",
    "token.string",
    "token.comment",
    "token.function",
    "token.type",
    "token.number",
    "token.operator",
    "token.constant",
    "token.attribute",
];

/// Whether `class` belongs to the fixed token taxonomy.
pub fn is_token_class(class: &str) -> bool {
    TOKEN_CLASSES.contains(&class)
}

/// What a symbol is: one closed vocabulary for every symbol source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    /// Also a namespace or a package.
    Module,
    /// Also a struct, an enum or a union.
    Class,
    /// Also a trait or a protocol.
    Interface,
    /// An alias or another named type.
    Type,
    Function,
    Method,
    Constant,
    Variable,
    Macro,
    /// A table of a TOML file, a section of an ini file.
    Section,
}

impl SymbolKind {
    /// Every kind, in the order the vocabulary lists them.
    pub const ALL: [SymbolKind; 10] = [
        SymbolKind::Module,
        SymbolKind::Class,
        SymbolKind::Interface,
        SymbolKind::Type,
        SymbolKind::Function,
        SymbolKind::Method,
        SymbolKind::Constant,
        SymbolKind::Variable,
        SymbolKind::Macro,
        SymbolKind::Section,
    ];

    /// The kind's name as it is serialised, `function`.
    pub fn name(self) -> &'static str {
        match self {
            SymbolKind::Module => "module",
            SymbolKind::Class => "class",
            SymbolKind::Interface => "interface",
            SymbolKind::Type => "type",
            SymbolKind::Function => "function",
            SymbolKind::Method => "method",
            SymbolKind::Constant => "constant",
            SymbolKind::Variable => "variable",
            SymbolKind::Macro => "macro",
            SymbolKind::Section => "section",
        }
    }

    /// The kind called `name`; `None` for a name outside the
    /// vocabulary, which a source rejects and never passes through.
    pub fn from_name(name: &str) -> Option<SymbolKind> {
        SymbolKind::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// Whether a symbol is where a name is defined or where it is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SymbolRole {
    Definition,
    Reference,
}

/// A named thing a source file defines or uses. Every symbol source
/// (the scope tier, tree-sitter, an external index, a language server)
/// produces this one type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub role: SymbolRole,
    /// The start of the name, so a jump lands on it.
    pub location: Location,
    /// The range of the whole definition when the source knows it;
    /// absent at the scope tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extent: Option<Range>,
    /// 1 for a definition at the top of its file, the enclosing
    /// definition's level plus one when the source knows nesting.
    pub level: u8,
    /// For a candidate of an external index: whether its file changed
    /// after the index recorded it; absent when the index gives no time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale: Option<bool>,
}
