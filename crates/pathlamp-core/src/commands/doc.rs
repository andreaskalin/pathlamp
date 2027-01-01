//! `doc.*`: queries on one file, given by `path` or, without one, the
//! session's current document; and the open documents themselves.

use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use pathlamp_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_data::Kind;
use pathlamp_fs::Read;
use pathlamp_model::{Block, BlockKind, Document, DocumentKind, Link, LinkKind, Span, SymbolKind};
use pathlamp_text::{Pos, Range, RangeSpec, TextStore, byte_order_mark_len, sanitise};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::json;

use pathlamp_nav::{ComparedLines, Found, Heading};
use pathlamp_platform::fs::{Special, special_at};
use pathlamp_platform::paths;
use pathlamp_platform::regular::{self, Refusal, Unread};
use pathlamp_platform::sight::Sight;

use super::changes::{Changes, note_unread};
use super::fallback_root;
use super::open::{Open, Resolution};
use super::sym::{Asked, Data, asked};
use crate::aside::drop_aside;
use crate::config_files::ConfigLoad;
use crate::data_outline::{
    DEFAULT_DEPTH, DataOutlines, Item, Outlined, Slugs, data_kind, items_of,
};
use crate::draw::{self, Diagrams, Drawings};
use crate::format::{Formats, INLINE_BYTES};
use crate::highlight::{Highlights, symbol_source};
use crate::jobs::{Handle, Jobs, State};
use crate::links::{self, Known, Links};
use crate::reading::ReadAt;
use crate::reading::{self, OtherView, Readings};
use crate::stream::{Taken, leads_to_pipe, names_stdin};
use crate::symbols::Outline;
use crate::watch::Watch;

#[derive(Deserialize, JsonSchema)]
struct ParseParams {
    /// The file to parse; `-` is standard input.
    path: String,
}

#[derive(Serialize, JsonSchema)]
struct ParseResult {
    document: Arc<Document>,
}

#[derive(Deserialize, JsonSchema)]
struct OpenParams {
    /// The file to open; `-` reads standard input.
    path: String,
}

#[derive(Deserialize, JsonSchema)]
struct OptionalPath {
    /// An open document. Omitted: the current document.
    #[serde(default)]
    path: Option<String>,
}

/// What `doc.open`, `doc.info`, `doc.list` and `session.info` say about
/// an open document.
#[derive(Serialize, JsonSchema)]
pub(super) struct DocInfo {
    /// The resolved absolute path, which identifies the document.
    path: String,
    kind: DocumentKind,
    revision: u64,
    /// The number of top-level blocks.
    blocks: usize,
    /// True for a markdown file on which the parser failed, and for a large
    /// file whose job failed, whose `kind` is then `text`; absent for any
    /// other.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    parse_failed: bool,
    /// False while the job `job` parses the large file that the document is
    /// of: its plain text, or what it was before the file changed. And, in `doc.info` of standard input and a pipe,
    /// until the stream has ended (then true); absent for any other.
    #[serde(skip_serializing_if = "Option::is_none")]
    complete: Option<bool>,
    /// The job that parses the file, while it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    job: Option<String>,
}

impl DocInfo {
    pub(super) fn of(document: &Document) -> Self {
        DocInfo {
            path: document.path.clone(),
            kind: document.kind,
            revision: document.revision,
            blocks: document.blocks.len(),
            parse_failed: document.parse_failed,
            complete: None,
            job: None,
        }
    }

    /// [`DocInfo::of`] a document that is open in `registry`, with the job
    /// that parses it, or that it failed.
    pub(super) fn of_open(registry: &Registry, document: &Document) -> Self {
        let info = DocInfo::of(document);
        let job = reading::job(registry, &document.path).map(str::to_owned);
        DocInfo {
            complete: job.is_some().then_some(false),
            job,
            parse_failed: info.parse_failed || reading::has_failed(registry, &document.path),
            ..info
        }
    }

    /// Of every open document, the most recently opened last.
    pub(super) fn of_all(registry: &Registry) -> Vec<Self> {
        let open = registry.state::<Open>().into_iter();
        open.flat_map(Open::documents)
            .map(|document| DocInfo::of_open(registry, document))
            .collect()
    }
}

/// What `doc.reload` says: the document's info, and the stage that found
/// the current location again.
#[derive(Serialize, JsonSchema)]
struct ReloadInfo {
    #[serde(flatten)]
    info: DocInfo,
    /// `exact`, `text`, `heading` or `line`: how the current location
    /// was found again in the new text. Absent when the reloaded
    /// document is not the current one.
    #[serde(skip_serializing_if = "Option::is_none")]
    stage: Option<&'static str>,
    /// The first line of the new text that differs from the revision
    /// before (the shorter text's end when one is a prefix of the
    /// other). Absent when no line differs, and for standard input.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct ListResult {
    /// The open documents, the most recently opened last.
    documents: Vec<DocInfo>,
}

#[derive(Serialize, JsonSchema)]
struct BlocksResult {
    /// The document's top-level blocks, as in `doc.parse`.
    #[serde(serialize_with = "blocks_of")]
    #[schemars(with = "Vec<Block>")]
    blocks: Arc<Document>,
}

/// Writes the blocks of `document` in its place, without a copy of them.
fn blocks_of<S: Serializer>(document: &Document, serializer: S) -> Result<S::Ok, S::Error> {
    document.blocks.serialize(serializer)
}

#[derive(Deserialize, JsonSchema)]
struct OutlineParams {
    /// The file; `-` is standard input, as `doc.text` reads it.
    /// Omitted: the current document.
    #[serde(default)]
    path: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct OutlineResult {
    /// The document's headings in order, whatever their nesting; of a
    /// `source` document, its definitions.
    headings: Vec<OutlineHeading>,
    /// False while an open `source` document's symbols are still being
    /// extracted, or a large file is still being parsed: `headings` is
    /// empty until they are.
    complete: bool,
}

#[derive(Serialize, JsonSchema)]
struct OutlineHeading {
    /// 1 to 6; a definition's level.
    level: u8,
    /// The GitHub-style anchor, unique within the document; of a
    /// definition, its name made unique the same way.
    slug: String,
    /// The heading's plain text; a definition's name.
    text: String,
    /// Where the heading starts; of a definition, its name.
    location: HeadingLocation,
    /// What a definition is; absent for a heading.
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<SymbolKind>,
}

#[derive(Serialize, JsonSchema)]
struct HeadingLocation {
    path: String,
    pos: Pos,
}

#[derive(Deserialize, JsonSchema)]
struct TextParams {
    /// The file to read; `-` is standard input. Omitted: the current
    /// document.
    #[serde(default)]
    path: Option<String>,
    /// The range to return, by `offset` or `line`/`col` bounds; `end` is
    /// exclusive. Omitted: the whole file.
    #[serde(default)]
    range: Option<RangeSpec>,
}

#[derive(Serialize, JsonSchema)]
struct TextResult {
    /// The text in the range, sanitised: control and bidi characters are
    /// replaced by visible stand-ins.
    text: String,
}

/// The characters `doc.draw` draws with.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum DrawGlyphs {
    /// Box drawing characters.
    #[default]
    Unicode,
    /// ASCII only; a label keeps its own characters.
    Ascii,
}

/// What `doc.draw` draws a block as.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum DrawAs {
    /// Rows of text: a diagram.
    Text,
    /// An SVG: a formula.
    Svg,
}

#[derive(Deserialize, JsonSchema)]
struct DrawParams {
    /// The file the block is in; `-` is standard input. Omitted: the
    /// current document.
    #[serde(default)]
    path: Option<String>,
    /// The id of the block, as `doc.blocks` gives it.
    block: String,
    /// What to draw the block as. Default what it can be: `text` for a
    /// diagram, `svg` for a formula; the other of the two gives the reason
    /// `unsupported`.
    #[serde(default, rename = "as")]
    form: Option<DrawAs>,
    /// The most cells a row may take. Default 80.
    #[serde(default)]
    width: Option<usize>,
    /// What the diagram is drawn with. Default `unicode`.
    #[serde(default)]
    glyphs: DrawGlyphs,
}

#[derive(Deserialize, JsonSchema)]
struct LinksParams {
    /// The markdown file whose links to list; `-` is standard input, as
    /// `doc.text` reads it. Omitted: the current document. Parsed as markdown whatever the extension.
    #[serde(default)]
    path: Option<String>,
    /// Ask the link resolver whether each link's target exists, and
    /// report `broken` on every link, or `unchecked` on one that is not
    /// looked at. Default false.
    #[serde(default)]
    check: bool,
    /// Only the links that share a character with this range, by `offset`
    /// or `line`/`col` bounds with `end` exclusive, or begin where it
    /// does: an empty range gives the link at that place. Omitted: all.
    #[serde(default)]
    range: Option<RangeSpec>,
}

#[derive(Serialize, JsonSchema)]
struct LinksResult {
    /// Every link, image and footnote reference, and every file name
    /// written in prose that names a file (`implicit-path`), and every
    /// identifier in inline code that the project defines
    /// (`implicit-symbol`), in document order. A written link keeps its id; the implicit ones are
    /// numbered after the written ones.
    links: Vec<LinkEntry>,
    /// False while the document's `doc.implicit_links` job runs or has
    /// not been collected: `links` has the written ones until it has.
    complete: bool,
}

#[derive(Serialize, JsonSchema)]
struct LinkEntry {
    /// Stable id of the link within this parse: `l1`, `l2`, ...
    id: String,
    kind: LinkKind,
    /// The destination: a URL or path, or a footnote id. For an image, its
    /// source.
    target: String,
    /// The link's title; for an image its alt text.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// Where the link is written in the file.
    source: Range,
    /// Whether the target does not exist; present only under `check`.
    /// Never true for an external URL, which is not looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    broken: Option<bool>,
    /// True, and `broken` absent, when the target is on another server
    /// than the document: under `check` it is not looked at.
    #[serde(skip_serializing_if = "Option::is_none")]
    unchecked: Option<bool>,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    let bus = registry.bus().clone();
    registry.insert_state(Open::default())?;
    registry.insert_state(Highlights::new(bus.clone()))?;
    registry.insert_state(Links::default())?;
    registry.insert_state(Formats::default())?;
    registry.insert_state(Readings::default())?;
    registry.insert_state(Drawings::default())?;
    registry.insert_state(DataOutlines::new(bus.clone()))?;
    registry.insert_state(Watch::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.parse",
            Layer::Primitive,
            Stability::Unstable,
            "Parses a file into a document: its text and a tree of blocks. \
             Markdown files (by extension, or by content when the file has \
             no extension) get kind `markdown` and their block tree; any \
             other file is kind `text` and gets one `line` block per line, \
             and so does a markdown file on which the parser failed, with \
             `parse_failed` true. \
             The path `-` is standard input, sniffed by content, as a file \
             with no extension is: in a session that streams it (see \
             `doc.open`) the open document, 1001 `doc.not_open` when `-` is \
             not open; in any other it is read to its end, once. So is a pipe \
             (see `doc.open`). A socket and a character or block device are \
             refused with `1003 doc.unreadable`.",
        ),
        |context: &mut Context<'_, Open>, p: ParseParams| {
            let threshold = long_line_threshold(context);
            Ok(ParseResult {
                document: parse(context.state_mut(), &p.path, threshold)?,
            })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.blocks",
            Layer::Primitive,
            Stability::Unstable,
            "Returns just the block list of `doc.parse` for a file, or for \
             the current document when `path` is omitted: the same blocks, \
             without the text and metadata. A file that is open gives the \
             open document's blocks, as loaded or last reloaded, not what \
             the file holds now. `-` is standard input, as for \
             `doc.parse`. The current document's blocks \
             also have the implicit links found so far (see `doc.links`) on \
             spans of their own.",
        ),
        |context: &mut Context<'_, Open>, p: OptionalPath| {
            let threshold = long_line_threshold(context);
            let blocks = match p.path {
                Some(path) => match open_document(context.state_mut(), &path) {
                    Some(open_already) => Arc::clone(open_already),
                    None => parse(context.state_mut(), &path, threshold)?,
                },
                None => current_with_links(context)?,
            };
            Ok(BlocksResult { blocks })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.draw",
            Layer::Primitive,
            Stability::Unstable,
            "Draws a block by a job of any size of block: the diagram of a \
             code block in the language `mermaid` as rows of text no wider \
             than `width`, or a formula (a `math` block) as an SVG. The \
             job's result for a diagram is `block`, `width` (what the widest \
             row takes) and `rows`, each a list of runs with their `text` \
             and `role` (`node`, `edge`, `label`, `group` or `blank`); for a \
             formula it is `block`, `svg` (outlines in `currentColor`, but \
             for the colours the formula itself names, with no text, script \
             or reference to anything outside it) and its size in em, \
             `width`, `height` and `depth`, the part of `height` below the \
             baseline. What is not drawn has `block` and the `reason`: \
             `unsupported`, a kind of diagram that is not drawn as text, a \
             formula in a build without the feature `pictures`, or a block \
             that is not drawn as `as` asks; `invalid`, for a formula also a \
             command that is not drawn and a macro that is more than an \
             abbreviation; `too_large`; or, for \
             a diagram, `too_narrow`, with a width in `needs` that is \
             enough. Error 1002 (doc.not_a_diagram) for a block that is \
             neither, 1001 (doc.block_not_found) for an id the document \
             does not have.",
        ),
        |context: &mut Context<'_, Open>, p: DrawParams| {
            let threshold = long_line_threshold(context);
            let open = context.state_mut();
            let found = match &p.path {
                Some(path) => open_document(open, path),
                None => Some(current(open)?),
            };
            let is_open = found.is_some();
            let document = match (found, &p.path) {
                (None, Some(path)) => parse(open, path, threshold)?,
                (found, _) => Arc::clone(found.expect("the current document")),
            };
            let size = draw::Size {
                width: p.width.unwrap_or(DEFAULT_DRAW_WIDTH),
                glyphs: match p.glyphs {
                    DrawGlyphs::Unicode => pathlamp_draw::Glyphs::Unicode,
                    DrawGlyphs::Ascii => pathlamp_draw::Glyphs::Ascii,
                },
            };
            let registry = context.registry_mut();
            draw_block(registry, &document, is_open, &p.block, p.form, size)
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.links",
            Layer::Primitive,
            Stability::Unstable,
            "Lists every link of a markdown file, or of the current document \
             when `path` is omitted, or of the open `results` document \
             `path` names by its id, in document order: explicit, reference \
             and autolinks, images and footnote references, each with its \
             id, kind, target and source range (`target` is as written in \
             the document; in a `results` document it is a path with `%` as \
             `%25` and `#` as `%23`, mostly followed by `:LINE:COL`: give it \
             to `fs.resolve` rather than cut it; in a directory document it \
             is the entry's absolute path as it is); and the file names written \
             in the prose or the inline code that name a file that exists, \
             as kind `implicit-path` with the name as written, punctuation \
             stripped, as target; a name that does not resolve as written but \
             ends a path of the project (ignore rules honoured) has that \
             path as target, or, with several, stays the target and \
             `nav.follow` lists them; and the identifiers written in inline \
             code that the project defines (the session's index or an open \
             source document; the last segment of `Point::new` is looked \
             up), as kind `implicit-symbol` with target `sym:` and the text \
             as written, none while there is no index, and this never starts \
             one. Their ids are numbered after the written \
             links', which never move. For the current document in a \
             session with a loop they are found by a job, \
             `doc.implicit_links`, which this starts when nothing is stored \
             for the revision, or, while one runs for the text before a \
             reload, when that one has ended: until it is collected the \
             result has the written links and `complete` false, and \
             `doc.finished` says when it is done. While a large file is still \
             being parsed (see `doc.open`) there are none, and `complete` is \
             false. Otherwise (a `path`, a \
             session with no loop, the option `nav.implicit_links` off) \
             `complete` is true at once. A job looks again, once, when the session's \
             index of the project is there or another. With `check`, each link also has \
             `broken`, from the registered link resolver: true when its \
             target file, or the heading its `#slug` names, does not exist. \
             External URLs are never looked up and are never broken. A \
             target that is a named pipe, a socket or a device is broken, \
             and is not opened. On \
             Windows a target on another server than the document's is not \
             looked at, as a look alone contacts that server: it has \
             `unchecked` true and no `broken`, and `nav.follow` opens it as \
             any other. Without \
             a link resolver, `check` is error 1004.",
        ),
        |context: &mut Context<'_, Open>, p: LinksParams| {
            let (document, complete) = with_implicit_links(context, p.path.as_deref())?;
            let within = match &p.range {
                Some(spec) => Some(resolve_range(&document.text, spec)?),
                None => None,
            };
            let open = context.state_mut();
            let resolver = if p.check {
                Some(open.link_resolver().ok_or_else(|| {
                    Error::unavailable(
                        "doc.no_link_resolver",
                        "no link resolver is registered, so links cannot be checked",
                    )
                })?)
            } else {
                None
            };
            let mut links = Vec::new();
            let written = open.written(&document);
            let check = resolver.map(|r| move |link: &Link| r(link, written));
            collect_blocks(
                &document.blocks,
                check.as_ref().map(|c| c as Check<'_>),
                within,
                &mut links,
            );
            Ok(LinksResult { links, complete })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.outline",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the headings of a file, or of the current document when \
             `path` is omitted, in order (a `path` that is open, a file or \
             the id of a generated document, gives the open document's, as \
             loaded or last reloaded; one that is not open is parsed from \
             disk): level, GitHub-style slug, plain \
             text and location. A source file's headings are its \
             definitions, as `sym.outline` gives them: `text` is the name, \
             `slug` the name made unique as heading slugs are, and `kind` \
             says what is defined. A diff document's headings are its `@@` \
             lines (level 1), or, when it has several files, each file's \
             path (level 1) with its `@@` lines under it (level 2). A JSON \
             document's headings are its keys, and an XML document's its \
             elements, down to the option `format.outline_depth` (`level` \
             the depth, `text` the key or the element's name, `[0]`, `[1]`, \
             … for an object or array that is an element of an array, \
             `kind` `section`), at most 2000 of them and then one that \
             counts the rest; whether a view shows it formatted makes no \
             difference, and they are not symbols. JSON Lines, text and \
             table files have no headings. \
             `complete` is false, with no headings, while an open source \
             document's symbols, or a large data document's keys or \
             elements, are still being extracted; `sym.upgraded` says when \
             they are. Asking starts that, as `sym.outline` does. So it is \
             while a large file is still being parsed (see `doc.open`), of \
             any kind, until `doc.reloaded`.",
        ),
        |context: &mut Context<'_, Open>, p: OutlineParams| {
            let document = match asked(context, p.path.as_deref())? {
                Asked::Unparsed => {
                    return Ok(OutlineResult {
                        complete: false,
                        ..no_headings()
                    });
                }
                Asked::Source(outline) => return Ok(definitions_as_headings(outline)),
                Asked::Data(data) => return data_headings(context, data),
                Asked::Other(Some(document)) if document.kind == DocumentKind::Markdown => document,
                Asked::Other(Some(document)) if document.kind == DocumentKind::Diff => {
                    return Ok(diff_headings(&document));
                }
                Asked::Other(Some(document)) if has_no_outline(&document) => {
                    return Ok(no_headings());
                }
                Asked::Other(Some(document)) => {
                    pathlamp_markdown::parse(&document.path, document.text.clone()).into()
                }
                Asked::Other(None) => {
                    let current = current(context.state_mut())?;
                    if current.kind == DocumentKind::Diff {
                        return Ok(diff_headings(current));
                    }
                    if has_no_outline(current) {
                        return Ok(no_headings());
                    }
                    markdown_of(context.state_mut(), None)?
                }
            };
            let headings = pathlamp_markdown::outline(&document)
                .into_iter()
                .map(|h| OutlineHeading {
                    level: h.level,
                    slug: h.slug,
                    text: h.text,
                    location: HeadingLocation {
                        path: document.path.clone(),
                        pos: h.pos,
                    },
                    kind: None,
                })
                .collect();
            Ok(OutlineResult {
                headings,
                complete: true,
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "doc.text",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the sanitised text of a file, or of the current document \
             when `path` is omitted, in a range, or all of it. A `path` \
             that is open (a file, or the id of a `results` document) gives \
             the open document's text, as loaded or last reloaded. The \
             `path` `-` is standard input. In a session that streams it \
             (see `doc.open`) only an open `-` can be read: when it is not \
             open, the error is 1001 `doc.not_open`, at once, and nothing is \
             taken from standard input. In any other session it is read to \
             its end, once; where standard input holds the requests \
             (`run --batch`) it is 1003 `doc.unreadable`. A pipe is read as \
             `-` is, but a session that does not stream opens a named one \
             again each time.",
        ),
        |open: &mut Open, p: TextParams| {
            let store = match p.path {
                Some(path) => match open_document(open, &path) {
                    Some(open_already) => open_already.text.clone(),
                    None => read(open, &path)?,
                },
                None => current(open)?.text.clone(),
            };
            let text = match p.range {
                None => store.text(),
                Some(spec) => {
                    let range = resolve_range(&store, &spec)?;
                    &store.text()[range.start.offset..range.end.offset]
                }
            };
            Ok(TextResult {
                text: sanitise(text).into_owned(),
            })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.open",
            Layer::Session,
            Stability::Unstable,
            "Opens a file and makes it the current document, moving the \
             current location to its start. Opening another document than the \
             current one is a jump, as with `nav.goto`: it adds a history \
             entry, and `nav.back` returns to the place left. Opening the \
             current one adds none. A path that is open already \
             keeps its document. The path is resolved to an absolute one, \
             which identifies the document. `-` is standard input, to every \
             command, also where a file or directory has that name: `./-` \
             names that one. A session \
             with a change poster (the viewer, `serve`) streams it: the \
             first command that opens it starts a reader thread, the only \
             reader of standard input there, and shows what that has read \
             within 100 ms (up to 64 KiB, possibly nothing: the one wait, \
             once per stream), the rest as it arrives (see `doc.reload`); \
             after `doc.close`, opening it again shows everything that has \
             arrived, also while it was closed. Any other session reads it \
             to its end, once: after `doc.close` it is 1001 `doc.not_open`. \
             Where standard input holds the requests (`run --batch`), every \
             command that would read `-` is 1003 `doc.unreadable`. \
             `/dev/stdin`, `/dev/fd/0` and `/proc/self/fd/0` are `-`. A path \
             that leads to a pipe, a named one or the `/dev/fd/N` that a \
             shell gives for `<(command)`, is read as `-` is, each pipe by a \
             thread of its own that opens it once: with no writer yet the \
             document is empty. Its path is the one given, made absolute, \
             and nothing in it is followed; by another path the same pipe is \
             the same document; its kind is told by the name, or \
             when that has no extension by the first text. It is no file: it \
             is not watched and takes no bookmark. A socket and a device are \
             1003 `doc.unreadable`. A \
             directory opens as a `directory` document, as `dir.open` \
             makes it. In a session with a change poster a file of more than \
             256 KiB that is not plain text opens at once as a `text` \
             document, with `complete` false and `job`, the job `doc.read` \
             that parses it; when that is done the parsed document takes its \
             place, one revision higher, and `doc.reloaded` is published. A \
             job that fails or is cancelled leaves the text. On a socket \
             the connection waits for that job, as for `job.wait`, and the \
             answer is the info of the parsed document; a request in an \
             array is answered at once, and so is one for a file that is \
             open and only read again. \
             Publishes `doc.opened` with the path.",
        ),
        {
            let bus = bus.clone();
            move |context: &mut Context<'_, Open>, p: OpenParams| {
                let threshold = long_line_threshold(context);
                let open = context.state_mut();
                if is_directory_to_open(&p.path) {
                    let document = super::dir::open_path(open, &bus, &p.path)?;
                    return Ok(DocInfo::of(&document));
                }
                let Loaded { document, unparsed } = load_opened(open, threshold, &p.path)?;
                let document = Arc::clone(open.open(document));
                open.take_entered();
                let registry = context.registry_mut();
                if unparsed {
                    reading::start(registry, &document.path, threshold);
                }
                bus.publish("doc.opened", json!({"path": document.path}));
                Ok(DocInfo::of_open(registry, &document))
            }
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.reload",
            Layer::Session,
            Stability::Unstable,
            "Reads an open document's file again and replaces the document \
             with the result, one revision higher; without `path`, the \
             current one. The kind and the tab width are detected again. \
             Every location in it, the current one, the history entries \
             and the marks, is found again in the new text: by its offset \
             when the text around it is unchanged, else by the text of its \
             line (of several equal lines, the one with the same lines \
             around it; in a line that was changed, by the part of it \
             that was not), else by its heading, else by its line number (the \
             last line when the file got shorter). Returns the document's \
             info with \
             `stage` (`exact`, `text`, `heading` or `line`: how the current \
             location was found again, absent when the document is not the \
             current one) and `line` (the first line of the new text that \
             differs from the revision before, the shorter text's end when \
             one is a prefix of the other; absent when no line differs and \
             for standard input and a pipe), and publishes `doc.reloaded` with the \
             path, the new revision, the stage and the line. In a session \
             with a change poster a text of more than 256 KiB that is not \
             plain is parsed by a job, `doc.read`: the document that is open \
             stays as it is until then, and the answer is its info with \
             `complete` false and `job`, whose result is the answer above. A \
             reload that comes while a job reads the file answers with that \
             job, and the file is read once more when it has ended, whose \
             result then has the next `job`, or `unread`, the error, when \
             the file cannot be read then; `job.cancel` drops that too. A \
             job that fails or is cancelled leaves the document. On a socket \
             the connection waits for that job, as for `job.wait`, and for \
             the next one if there is one, but for none after it, and \
             answers with the document that came last, without `complete` \
             and `job`; `unread` of the first job, and a job that ends \
             without a document, are its error; a request in an array is \
             answered at once. A file that \
             cannot be read leaves the document as it was and reports the \
             error of `doc.open`; so does one that has become a named pipe, \
             a socket or a device, which is not opened. `-`, and a directory, results or help \
             document, have no file: 1003 `doc.not_a_file`. `-` is standard \
             input: while a stream of it is open (`doc.open` of `-` in a \
             session that reads it as it arrives) this takes what has \
             arrived since, and does nothing, publishes nothing, when \
             nothing has; with no stream open it is 1003 `doc.not_a_file`. \
             A pipe is reloaded as `-` is. The file watcher posts this command when an open file \
             changes, and the reader of standard input or of a pipe when \
             more of it has arrived.",
        ),
        {
            move |context: &mut Context<'_, Open>, p: OptionalPath| {
                let threshold = long_line_threshold(context);
                let open = context.state_mut();
                let leads_away = |path: &str| open.sight().leads_by_now(Path::new(path)).away();
                let path = match p.path {
                    // To resolve what leads away by now is to look at it.
                    Some(path) if open.get(&path).is_some() && leads_away(&path).is_some() => path,
                    Some(path) => resolve_lenient(open, &path),
                    None => current(open)?.path.clone(),
                };
                if path == STDIN || open.is_pipe(&path) {
                    return reload_stream(context, &path, threshold);
                }
                let document = open.get(&path).ok_or_else(|| not_open(&path))?;
                if !open.has_file(document) {
                    return Err(not_a_file(&path));
                }
                // The file, or a directory above it, may have been replaced.
                if let Err(error) = refuse_away(open.sight(), &path) {
                    note_unread(context.registry_mut(), &path, true);
                    return Err(error);
                }
                let streams = open.streams().is_streaming();
                let watched = context
                    .other_state::<Watch>()
                    .is_some_and(|w| w.is_active());
                let at = Instant::now();
                let (decoded, read) = match read_stamped(&path, watched) {
                    Ok(read) => read,
                    Err(unread) => {
                        note_unread(context.registry_mut(), &path, true);
                        if is_leased(&unread) {
                            context.state_mut().note_leased(&path);
                        }
                        return Err(unread_error(&path, unread));
                    }
                };
                let stamp = read.as_ref().map(|read| read.stamp.clone());
                let read_at = ReadAt { at, stamp };
                if let (Some(read), Some(watch)) = (read, context.other_state::<Watch>()) {
                    watch.note_read(&path, read);
                }
                let registry = context.registry_mut();
                if streams && needs_job(&path, &decoded.0) {
                    let (text, tab_width) = decoded;
                    let file = reading::File {
                        text,
                        tab_width,
                        threshold,
                        read: read_at,
                    };
                    reading::read_again(registry, &path, file);
                    let document = open_in(registry).get(&path).cloned();
                    let document = document.ok_or_else(|| not_open(&path))?;
                    return Ok(ReloadInfo {
                        info: DocInfo::of_open(registry, &document),
                        stage: None,
                        line: None,
                    });
                }
                let document = parse_decoded(&path, decoded, threshold);
                match reading::asked_for(registry, &path) {
                    // It takes the place of a reload that a job makes.
                    Some(others) => super::asked_for_too(registry, &others, |registry| {
                        reload(registry, document, None, read_at)
                    }),
                    None => reload(registry, document, None, read_at),
                }
            }
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.close",
            Layer::Session,
            Stability::Unstable,
            "Closes an open document; without `path`, the current one. If it \
             was current, the most recently opened remaining document becomes \
             current, or none. Its highlighting, its detection of implicit \
             links, the job that parses it and its `dir.preview`, if \
             running, are cancelled. \
             A document with no file or directory to open again (standard \
             input, a pipe, the help, a results list, what a git command made) also \
             leaves the history: its entries are removed, and when the \
             current entry was one, the entry before it becomes the current \
             one, or the first left; when that is in the document that \
             becomes current, the location is the entry's, with its cursor \
             and view, not the start. \
             Publishes `doc.closed` with the path.",
        ),
        move |context: &mut Context<'_, Open>, p: OptionalPath| {
            let open = context.state_mut();
            let path = match p.path {
                Some(path) => resolve_lenient(open, &path),
                None => current(open)?.path.clone(),
            };
            if open.close(&path) {
                reading::stop(context.registry_mut(), &path);
                cancel_highlighting(context, &path);
                cancel_detection(context, &path);
                cancel_formatting(context.registry_mut(), &path);
                cancel_drawing(context, &path);
                super::preview::cancel(context, &path);
                super::sym::forget_list(context.registry_mut(), &path);
                bus.publish("doc.closed", json!({"path": path}));
                Ok(Empty {})
            } else {
                Err(not_open(&path))
            }
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.list",
            Layer::Session,
            Stability::Unstable,
            "Lists the open documents, the most recently opened last.",
        ),
        |context: &mut Context<'_, Open>, _: NoParams| {
            Ok(ListResult {
                documents: DocInfo::of_all(context.registry_mut()),
            })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "doc.info",
            Layer::Session,
            Stability::Unstable,
            "Returns the path, kind, revision and block count of an open \
             document; without `path`, the current one. `parse_failed` is \
             true for a markdown file on which the parser failed, and for a \
             large file whose job failed (see `doc.open`), whose kind is then \
             `text`, and absent for any other. For standard input \
             (`-`) and a pipe also `complete`: false until the stream has \
             ended. For a large file that is still being parsed (see \
             `doc.open`), or parsed again since it changed (see \
             `doc.reload`), `complete` is false and `job` is the job that \
             does it; both are absent once that has ended.",
        ),
        |context: &mut Context<'_, Open>, p: OptionalPath| {
            let open = context.state_mut();
            let document = match p.path {
                Some(path) => {
                    let path = resolve_lenient(open, &path);
                    open.get(&path).ok_or_else(|| not_open(&path))?
                }
                None => current(open)?,
            };
            let document = Arc::clone(document);
            let streamed = open.streams().is_complete(&document.path);
            let mut info = DocInfo::of_open(context.registry_mut(), &document);
            info.complete = info.complete.or(streamed);
            let unwatched = context
                .other_state::<Watch>()
                .and_then(|watch| watch.failure(&info.path).map(str::to_owned));
            Ok(WatchInfo { info, unwatched })
        },
    )
}

/// What `doc.info` says: the info, and whether the file is watched.
#[derive(Serialize, JsonSchema)]
struct WatchInfo {
    #[serde(flatten)]
    info: DocInfo,
    /// Why the file is not watched for changes, so that it is shown
    /// without live reload (`inotify watch limit reached`, or the
    /// system's own text). Absent when it is watched, and for what is
    /// no file.
    #[serde(skip_serializing_if = "Option::is_none")]
    unwatched: Option<String>,
}

pub(super) use crate::stream::STDIN;

/// What a reload needs of the old and the new document alone: a job works it
/// out beside the loop.
pub(crate) struct Compared {
    /// The text that was open.
    old: TextStore,
    line: Option<usize>,
    /// Those of an old document that is markdown: of any other the session
    /// has them.
    old_headings: Option<Vec<Heading>>,
    new_headings: Vec<Heading>,
    lines: ComparedLines,
    /// What there is to draw in the new document.
    diagrams: Diagrams,
}

impl Compared {
    /// `new` is of a large text and has these `headings`.
    pub(crate) fn of(
        old: &Document,
        new: &Document,
        headings: &[pathlamp_markdown::Heading],
    ) -> Compared {
        let is_markdown = old.kind == DocumentKind::Markdown;
        Compared {
            old: old.text.clone(),
            line: pathlamp_nav::first_differing_line(&old.text, &new.text),
            old_headings: is_markdown.then(|| markdown_headings(old)),
            new_headings: headings.iter().map(place_of_heading).collect(),
            lines: ComparedLines::whole(&old.text, &new.text),
            diagrams: Diagrams::of(new),
        }
    }
}

/// A document that took the place of another, for [`crate::reading`].
pub(crate) struct Reloaded {
    pub(crate) revision: u64,
    /// What `doc.reload` answers then.
    pub(crate) answer: serde_json::Value,
}

impl Reloaded {
    fn of(info: Result<ReloadInfo, Error>) -> Option<Self> {
        // It fails for a document that is not open, which has no job.
        let info = info.ok()?;
        Some(Reloaded {
            revision: info.info.revision,
            answer: serde_json::to_value(info).expect("an info serialises"),
        })
    }
}

/// Replaces the open document of `document`'s path by it, which was read
/// again as `read` says, and notes that for the change feed.
fn reload(
    registry: &mut Registry,
    document: Document,
    compared: Option<Compared>,
    read: ReadAt,
) -> Result<ReloadInfo, Error> {
    let info = replace(registry, document, compared, false)?;
    if let Some(changes) = registry.state_mut::<Changes>() {
        changes.note_reload(&info.info.path, info.line, read);
    }
    Ok(info)
}

/// Replaces the open document of `document`'s path by it, one revision
/// higher, re-anchoring what points into it, and publishes
/// `doc.reloaded`. The job that reads the file is cancelled. What was
/// `compared` with another text than the open one is worked out here.
/// The highlights of an accepted search stay when `document` is what the
/// open one was, parsed (`exchanged`), or more of standard input or of a
/// pipe; with a file that has changed they go.
fn replace(
    registry: &mut Registry,
    document: Document,
    compared: Option<Compared>,
    exchanged: bool,
) -> Result<ReloadInfo, Error> {
    let path = document.path.clone();
    reading::stop(registry, &path);
    let open = open_in(registry);
    let old = open.get(&path).ok_or_else(|| not_open(&path))?.text.clone();
    let streamed = path == STDIN || open.is_pipe(&path);
    let compared = compared.filter(|compared| compared.old.is_same(&old));
    let highlighted = (exchanged || streamed) && open.keeps_highlights(&path);
    let (mut lines, mut diagrams) = (None, None);
    let (line, old_headings, new_headings) = if old.is_same(&document.text) {
        // Each place in the text is where it was: none is looked for.
        Default::default()
    } else if let Some(compared) = compared {
        (lines, diagrams) = (Some(compared.lines), Some(compared.diagrams));
        let old_headings = compared.old_headings;
        let old_headings = old_headings.unwrap_or_else(|| old_headings_of(registry, &path));
        (compared.line, old_headings, compared.new_headings)
    } else {
        let line = (!streamed).then(|| pathlamp_nav::first_differing_line(&old, &document.text));
        let old_headings = old_headings_of(registry, &path);
        (
            line.flatten(),
            old_headings,
            new_headings(registry, &document),
        )
    };
    let (document, stage) = open_in(registry)
        .reload_compared(document, lines, &old_headings, &new_headings)
        .ok_or_else(|| not_open(&path))?;
    let info = ReloadInfo {
        info: DocInfo::of(document),
        stage: stage.map(pathlamp_nav::Stage::name),
        line,
    };
    if highlighted {
        open_in(registry).highlight_in_new_revision(&path);
    }
    if diagrams.is_some() {
        // Of a large text: hundreds of thousands.
        drop_aside((old_headings, new_headings));
    }
    let mut data = json!({"path": info.info.path, "revision": info.info.revision});
    if let Some(stage) = info.stage {
        data["stage"] = json!(stage);
    }
    if let Some(line) = line {
        data["line"] = json!(line);
    }
    cancel_formatting(registry, &info.info.path);
    Drawings::reloaded(registry, &info.info.path, diagrams);
    registry.bus().publish("doc.reloaded", data);
    Ok(info)
}

/// Puts `document`, a large file that its job has parsed, in the place of
/// its text: no change of the file, so the change feed is told of none.
pub(crate) fn exchange(registry: &mut Registry, document: Document) -> Option<Reloaded> {
    Reloaded::of(replace(registry, document, None, true))
}

/// Puts `document`, a large file that was read again as `read` says and that its
/// job has parsed, in the place of the one that is open: a reload.
pub(crate) fn reload_parsed(
    registry: &mut Registry,
    document: Document,
    compared: Option<Compared>,
    read: ReadAt,
) -> Option<Reloaded> {
    Reloaded::of(reload(registry, document, compared, read))
}

fn open_in(registry: &mut Registry) -> &mut Open {
    registry
        .state_mut::<Open>()
        .expect("the open documents are inserted at registration")
}

/// The document to open standard input or the pipe `name` with: in a
/// session with a change poster the first chunk of a new stream, or
/// everything an open stream has, and an error when no stream can be
/// started; in any other, read to its end here.
fn load_stream(open: &mut Open, threshold: usize, name: &str) -> Result<Arc<Document>, Error> {
    let document = match open.streams_mut().open(name) {
        Some(Ok(taken)) => stream_parse(open, name, taken, threshold).into(),
        Some(Err(e)) if name == STDIN => return Err(stdin_unreadable(&e)),
        Some(Err(e)) => return Err(io_error(name, &e)),
        None if name == STDIN && open.stdin_taken() => return Err(stdin_taken()),
        None => parse(open, name, threshold)?,
    };
    open.note_pipe(name);
    Ok(document)
}

/// `1003 doc.unreadable` for standard input.
fn stdin_unreadable(e: &io::Error) -> Error {
    Error::not_permitted("doc.unreadable", format!("cannot read stdin: {e}"))
        .with_data("path", STDIN.into())
}

/// Parses what the stream `name` gave. A name with an extension says the
/// kind, as a file's does; for any other the kind is the one found on the
/// first non-empty text, which this finds, once, when `taken` has none
/// yet.
fn stream_parse(open: &mut Open, name: &str, taken: Taken, threshold: usize) -> Document {
    if let Some(kind) = taken.kind {
        return parse_as(kind, name, taken.text, threshold);
    }
    let found = !taken.text.text().is_empty() && Path::new(name).extension().is_none();
    let document = parse_text(name, taken.text, threshold);
    if found {
        open.streams_mut().set_kind(name, kind_of_stream(&document));
    }
    document
}

/// The kind to parse the rest of a stream as, whose first text is
/// `document`: markdown again when the parser failed on that.
fn kind_of_stream(document: &Document) -> DocumentKind {
    if document.parse_failed {
        DocumentKind::Markdown
    } else {
        document.kind
    }
}

/// `doc.reload` of standard input or the pipe `name`: takes what has
/// arrived on its open stream.
fn reload_stream(
    context: &mut Context<'_, Open>,
    name: &str,
    threshold: usize,
) -> Result<ReloadInfo, Error> {
    let open = context.state_mut();
    if !open.streams().is_open(name) {
        return Err(not_a_file(name));
    }
    if open.get(name).is_none() {
        return Err(not_open(name));
    }
    match open.streams_mut().take(name) {
        Some(taken) => {
            let document = stream_parse(open, name, taken, threshold);
            reload(
                context.registry_mut(),
                document,
                None,
                Instant::now().into(),
            )
        }
        None => open
            .get(name)
            .map(|document| ReloadInfo {
                info: DocInfo::of(document),
                stage: None,
                line: None,
            })
            .ok_or_else(|| not_open(name)),
    }
}

/// Whether `doc.open` lists `path`, as typed, as a directory.
fn is_directory_to_open(path: &str) -> bool {
    !names_stdin(path) && Path::new(path).is_dir()
}

/// Whether `doc.open` of `path`, as typed, gives the document open under
/// that very name, such as a results list or the help, whatever file of
/// that name the disk holds.
pub(super) fn opens_by_name(open: &Open, path: &str) -> bool {
    !is_directory_to_open(path) && open.get(path).is_some()
}

/// The document the typed `path` names, as `doc.open` keys it, for a
/// command that does not open it: the open one, else read from disk (or
/// standard input for `-`) and parsed. The errors are those of [`read`].
pub(super) fn load(open: &Open, threshold: usize, path: &str) -> Result<Arc<Document>, Error> {
    if let Some(open_already) = open_document(open, path) {
        return Ok(Arc::clone(open_already));
    }
    let key = resolve(path)?;
    if key == STDIN && open.stdin_taken() {
        return Err(stdin_taken());
    }
    parse(open, &key, threshold)
}

/// A document about to be opened.
pub(super) struct Loaded {
    pub(super) document: Arc<Document>,
    /// Whether it is the plain text of a large file that needs a parser: a
    /// job is to be started for it once it is open ([`reading::start`]).
    pub(super) unparsed: bool,
}

/// The document of the typed `path` for `doc.open` and `nav.goto`, which
/// leave the parsing of a large file to a job in a session that streams;
/// else as [`load_typed`] gives it.
pub(super) fn load_opened(open: &mut Open, threshold: usize, path: &str) -> Result<Loaded, Error> {
    let whole = |document| Loaded {
        document,
        unparsed: false,
    };
    let key = match typed(open, threshold, path)? {
        Typed::Loaded(document) => return Ok(whole(document)),
        Typed::File(key) => key,
    };
    let decoded = read_noted(open, &key)?;
    let unparsed = open.streams().is_streaming() && needs_job(&key, &decoded.0);
    if !unparsed {
        return Ok(whole(parse_decoded(&key, decoded, threshold).into()));
    }
    let (text, tab_width) = decoded;
    let document = Document {
        tab_width,
        ..Document::from_text(&*key, text)
    };
    Ok(Loaded {
        document: document.into(),
        unparsed,
    })
}

/// Whether `text`, read from the file `path`, is left to a job to parse in a
/// session that streams.
fn needs_job(path: &str, text: &TextStore) -> bool {
    reading::is_large(text) && Parser::of(path, text.text()) != Parser::Plain
}

/// [`load`] for a document about to be opened, parsed at once.
pub(super) fn load_typed(
    open: &mut Open,
    threshold: usize,
    path: &str,
) -> Result<Arc<Document>, Error> {
    match typed(open, threshold, path)? {
        Typed::Loaded(document) => Ok(document),
        Typed::File(key) => load_file(open, threshold, &key),
    }
}

/// What a typed path names.
enum Typed {
    /// A document that is open, or standard input or a pipe.
    Loaded(Arc<Document>),
    /// The file at this key, still to be read.
    File(String),
}

/// What the typed `path` names, about to be opened. Standard input and a pipe
/// come from their stream, started if it was not, in a session that
/// streams them, also when the pipe has left the disk since, or is typed by
/// another name than the first time.
fn typed(open: &mut Open, threshold: usize, path: &str) -> Result<Typed, Error> {
    if let Some(open_already) = open_document(open, path) {
        return Ok(Typed::Loaded(Arc::clone(open_already)));
    }
    // `-` is no path: the file `./-` has no part in it.
    if !names_stdin(path)
        && let Some(name) = open.held(&absolute(path))
    {
        return load_stream(open, threshold, &name).map(Typed::Loaded);
    }
    let key = resolve(path)?;
    if key == STDIN || leads_to_pipe(&key) {
        open.streams_mut().renew(&key);
        return load_stream(open, threshold, &key).map(Typed::Loaded);
    }
    Ok(Typed::File(key))
}

/// The document at `path`, about to be opened, that nobody typed now: the
/// path of a document of this session, or what a link or a list leads
/// to. So a named pipe, a socket and a device are refused
/// ([`refuse_special`]), but for a pipe that was opened by its name
/// before.
pub(super) fn load_noted(
    open: &mut Open,
    threshold: usize,
    path: &str,
) -> Result<Arc<Document>, Error> {
    if let Some(open_already) = open.get(path) {
        return Ok(Arc::clone(open_already));
    }
    if path == STDIN {
        return load_stream(open, threshold, path);
    }
    if let Some(name) = open.held(path) {
        return load_stream(open, threshold, &name);
    }
    // A session that does not stream opens a pipe again.
    if !open.streams().is_streaming() && open.is_pipe(path) && leads_to_pipe(path) {
        return load_stream(open, threshold, path);
    }
    refuse_special(Path::new(path), path)?;
    let key = canonical(path)?;
    match open.get(&key) {
        Some(existing) => Ok(Arc::clone(existing)),
        None => load_file(open, threshold, &key),
    }
}

/// Whether `nav.goto` may go to `path` when nobody typed that: it stands
/// in a list, or is a place left earlier. The error is that of `nav.back`,
/// for a named pipe, a socket and a device, but not for a document of the
/// session or a pipe that was opened by its name.
///
/// # Errors
///
/// `1003 doc.unreadable`, saying what is there.
pub fn check_untyped(registry: &Registry, path: &str) -> Result<(), Error> {
    let open = registry.state::<Open>();
    if path == STDIN || open.is_some_and(|open| open.held(path).is_some()) {
        return Ok(());
    }
    refuse_special(Path::new(path), path)
}

/// The file at `key` read and parsed, see [`read_noted`].
fn load_file(open: &mut Open, threshold: usize, key: &str) -> Result<Arc<Document>, Error> {
    let decoded = read_noted(open, key)?;
    Ok(parse_decoded(key, decoded, threshold).into())
}

/// The text of the file at `key`, about to be opened, and its tab width.
/// What was read of it is kept in `open` for the watch of it, which compares
/// with that.
fn read_noted(open: &mut Open, key: &str) -> Result<Decoded, Error> {
    let (decoded, read) =
        read_stamped(key, open.is_watching()).map_err(|unread| unread_error(key, unread))?;
    open.note_file(key, read);
    Ok(decoded)
}

/// Whether the document at `path` may have headings, as far as is known
/// without looking for them: any that is not open may.
pub(crate) fn may_have_outline(open: &Open, path: &str) -> bool {
    open_document(open, path).is_none_or(|document| !has_no_outline(document))
}

/// Whether `document` has no headings: plain text, a table, a blame and a
/// results document are not parsed as markdown to look for them (P62). Data
/// has its keys or elements, also in a document of kind `text`.
fn has_no_outline(document: &Document) -> bool {
    let kind_has_none = matches!(
        document.kind,
        DocumentKind::Text | DocumentKind::Table | DocumentKind::Blame | DocumentKind::Results
    );
    kind_has_none && data_kind(document).is_none()
}

/// A `diff` document's outline: its `@@` lines are headings, level 1
/// in a diff of one file; in a diff of several, each file's
/// `diff --git` line is a level-1 heading whose text is the file's
/// path and its `@@` lines are level 2. Slugs are made as a markdown
/// document's are, one table for all of them.
fn diff_headings(document: &Document) -> OutlineResult {
    let text = document.text.text();
    let lines: Vec<(&str, &str, Pos)> = document
        .blocks
        .iter()
        .filter_map(|block| {
            let class = match block.spans.as_slice() {
                [span] => span.class.as_deref()?,
                _ => return None,
            };
            let line = &text[block.source.start.offset..block.source.end.offset];
            Some((
                class,
                line.trim_end_matches(['\r', '\n']),
                block.source.start,
            ))
        })
        .collect();
    let is_file = |(class, line, _): &(&str, &str, Pos)| {
        *class == "diff.meta" && line.starts_with("diff --git ")
    };
    let many = lines.iter().filter(|l| is_file(l)).count() > 1;
    let mut slugger = pathlamp_markdown::Slugger::default();
    let mut headings = Vec::new();
    let mut push = |level: u8, heading: &str, pos: Pos| {
        headings.push(OutlineHeading {
            level,
            slug: slugger.slug(heading),
            text: heading.to_owned(),
            location: HeadingLocation {
                path: document.path.clone(),
                pos,
            },
            kind: None,
        });
    };
    for (i, entry) in lines.iter().enumerate() {
        let (class, line, pos) = *entry;
        if is_file(entry) {
            if many {
                let after = lines[i + 1..]
                    .iter()
                    .take_while(|l| !is_file(l) && l.0 != "diff.hunk")
                    .map(|l| l.1);
                push(1, &diff_file_path(line, after), pos);
            }
        } else if class == "diff.hunk" {
            push(if many { 2 } else { 1 }, line, pos);
        }
    }
    OutlineResult {
        headings,
        complete: true,
    }
}

/// The repository-relative path a `diff --git` line is about: the new
/// one for a rename; the line's own `a/X b/X` when nothing else says.
pub(crate) fn diff_file_path<'a>(line: &'a str, after: impl Iterator<Item = &'a str>) -> String {
    let mut path = None;
    for next in after {
        if let Some(to) = next.strip_prefix("rename to ") {
            return to.to_owned();
        }
        if let Some(new) = next.strip_prefix("+++ b/") {
            return new.to_owned();
        }
        if let Some(old) = next.strip_prefix("--- a/") {
            path = Some(old.to_owned());
        }
    }
    if let Some(path) = path {
        return path;
    }
    let both = line.strip_prefix("diff --git ").unwrap_or(line);
    let name_len = both.len().saturating_sub(5) / 2;
    match both.get(2..2 + name_len) {
        Some(name) if both.starts_with("a/") && !name.is_empty() => name.to_owned(),
        _ => both.to_owned(),
    }
}

fn no_headings() -> OutlineResult {
    OutlineResult {
        headings: Vec::new(),
        complete: true,
    }
}

/// The width `doc.draw` draws at without one, in cells.
const DEFAULT_DRAW_WIDTH: usize = 80;

/// Starts the job of `doc.draw` for the block `id` of `document`, which
/// may be `open`.
fn draw_block(
    registry: &mut Registry,
    document: &Document,
    open: bool,
    id: &str,
    form: Option<DrawAs>,
    size: draw::Size,
) -> Result<Handle, Error> {
    let block = draw::find(&document.blocks, id).ok_or_else(|| {
        Error::not_found("doc.block_not_found", format!("no block `{id}`"))
            .with_data("block", id.into())
    })?;
    let job = match (&block.kind, form) {
        (BlockKind::Math { .. }, Some(DrawAs::Text)) => draw::start_unsupported(registry, block),
        (BlockKind::Math { tex, .. }, _) => draw::start_formula(registry, block, tex),
        _ if !draw::is_diagram(block) => {
            return Err(Error::nothing_to_do(
                "doc.not_a_diagram",
                format!(
                    "block `{id}` is neither a code block in the language `mermaid` nor a formula"
                ),
            )
            .with_data("block", id.into()));
        }
        (_, Some(DrawAs::Svg)) => draw::start_unsupported(registry, block),
        _ => Drawings::start(registry, document, open, block, size),
    };
    Ok(job.expect("the drawing and the job slots are inserted at registration"))
}

/// The headings a reload re-anchors by in the open document at `path`,
/// before it is replaced: a markdown document's, or the definitions a
/// `source` document's highlighting job has extracted, named as
/// `doc.outline` names them; none while that job has not run, and none
/// for any other kind.
fn old_headings_of(registry: &mut Registry, path: &str) -> Vec<Heading> {
    let sources = registry.state_mut::<Highlights>().map(|h| h.sources());
    let depth = outline_depth(registry);
    let outlines = registry.state_mut::<DataOutlines>().cloned();
    let Some(document) = open_in(registry).get(path) else {
        return Vec::new();
    };
    if let (Some(kind), Some(outlines)) = (data_kind(document), outlines) {
        let (revision, text) = (document.revision, document.text.clone());
        return data_anchors(registry, &outlines, (path, revision), &text, kind, depth);
    }
    let (Some(sources), DocumentKind::Source) = (sources, document.kind) else {
        return markdown_headings(document);
    };
    let (revision, source) = (document.revision, symbol_source(document, &sources));
    let Some(highlights) = registry.state_mut::<Highlights>() else {
        return Vec::new();
    };
    definitions_as_headings(highlights.outline(path, revision, source))
        .headings
        .into_iter()
        .map(|h| Heading {
            slug: h.slug,
            offset: h.location.pos.offset,
        })
        .collect()
}

/// The depth of `format.outline_depth`.
fn outline_depth(registry: &mut Registry) -> u8 {
    registry
        .state_mut::<ConfigLoad>()
        .map_or(DEFAULT_DEPTH, |c| c.outline_depth())
}

/// The keys or elements of a data document as re-anchoring takes them:
/// what was made, or made now when the text is small; none for a large
/// one that has no outline yet.
fn data_anchors(
    registry: &mut Registry,
    outlines: &DataOutlines,
    (path, revision): (&str, u64),
    text: &TextStore,
    kind: Kind,
    depth: u8,
) -> Vec<Heading> {
    let known = registry
        .state_mut::<Jobs>()
        .and_then(|jobs| outlines.known(jobs, path, revision, depth));
    let items = match known {
        Some(Outlined::Ready(items)) => items,
        Some(Outlined::Pending) => return Vec::new(),
        None if text.text().len() <= INLINE_BYTES => Arc::new(items_of(text, kind, depth)),
        None => return Vec::new(),
    };
    items
        .iter()
        .map(|item| Heading {
            slug: item.slug.clone(),
            offset: item.pos.offset,
        })
        .collect()
}

/// The headings of the new revision of a reloaded document as
/// re-anchoring takes them: a markdown document's, or a small data
/// document's keys or elements.
fn new_headings(registry: &mut Registry, document: &Document) -> Vec<Heading> {
    let (Some(kind), true) = (
        data_kind(document),
        document.text.text().len() <= INLINE_BYTES,
    ) else {
        return markdown_headings(document);
    };
    let depth = outline_depth(registry);
    items_of(&document.text, kind, depth)
        .iter()
        .map(|item| Heading {
            slug: item.slug.clone(),
            offset: item.pos.offset,
        })
        .collect()
}

/// The headings of a markdown document as re-anchoring takes them;
/// none for any other kind. A new `source` revision has no definitions
/// yet: its highlighting job has not run.
fn markdown_headings(document: &Document) -> Vec<Heading> {
    if document.kind != DocumentKind::Markdown {
        return Vec::new();
    }
    let headings = pathlamp_markdown::outline(document);
    headings.iter().map(place_of_heading).collect()
}

fn place_of_heading(heading: &pathlamp_markdown::Heading) -> Heading {
    Heading {
        slug: heading.slug.clone(),
        offset: heading.pos.offset,
    }
}

/// Drops the drawings of the closed document at `path` and cancels the
/// jobs making more.
fn cancel_drawing(context: &mut Context<'_, Open>, path: &str) {
    let drawings = context.other_state::<Drawings>();
    let stopped = drawings.map_or_else(Vec::new, |drawings| drawings.close(path));
    if let Some(jobs) = context.other_state::<Jobs>() {
        for number in stopped {
            jobs.cancel(number);
        }
    }
}

/// Drops what was made of the document at `path` as formatted data
/// (it was closed or reloaded) and cancels the job making its plan, if
/// one is running.
fn cancel_formatting(registry: &mut Registry, path: &str) {
    let stopped = registry
        .state_mut::<Formats>()
        .and_then(|formats| formats.close(path));
    if let (Some(n), Some(jobs)) = (stopped, registry.state_mut::<Jobs>()) {
        jobs.cancel(n);
    }
    let stopped = registry
        .state_mut::<DataOutlines>()
        .and_then(|outlines| outlines.close(path));
    if let (Some(n), Some(jobs)) = (stopped, registry.state_mut::<Jobs>()) {
        jobs.cancel(n);
    }
}

/// Stops the highlighting of the closed document at `path` and
/// cancels its job, if one is running; its symbols are dropped.
fn cancel_highlighting(context: &mut Context<'_, Open>, path: &str) {
    let stopped = context
        .other_state::<Highlights>()
        .and_then(|highlights| highlights.close(path));
    if let (Some(n), Some(jobs)) = (stopped, context.other_state::<Jobs>()) {
        jobs.cancel(n);
    }
}

/// Stops the detection of implicit links in the closed document at
/// `path` and cancels its job, if one is running; what it found is
/// dropped.
fn cancel_detection(context: &mut Context<'_, Open>, path: &str) {
    let stopped = context
        .other_state::<Links>()
        .and_then(|links| links.close(path));
    if let (Some(n), Some(jobs)) = (stopped, context.other_state::<Jobs>()) {
        jobs.cancel(n);
    }
}

/// The headings of a document of data: its keys or elements down to
/// `format.outline_depth`. A large open document's are made by a job
/// ([`DataOutlines`]) and not there until `sym.upgraded`; a file that is
/// not open is made in the calling thread.
fn data_headings(context: &mut Context<'_, Open>, data: Data) -> Result<OutlineResult, Error> {
    let depth = context
        .other_state::<ConfigLoad>()
        .map_or(DEFAULT_DEPTH, |c| c.outline_depth());
    let (path, revision, kind) = match data {
        Data::Parsed(document, kind) => {
            let items = items_of(&document.text, kind, depth);
            return Ok(items_as_headings(&document.path, &items));
        }
        Data::Open(path, revision, kind) => (path, revision, kind),
    };
    let outlines = context
        .other_state::<DataOutlines>()
        .map(|outlines| outlines.clone())
        .expect("the data outline slot is inserted at registration");
    let known = {
        let jobs = context
            .other_state::<Jobs>()
            .expect("the job slot is inserted at registration");
        outlines.known(jobs, &path, revision, depth)
    };
    let outlined = match known {
        Some(known) => known,
        None => {
            let text = context
                .state_mut()
                .get(&path)
                .map(|document| document.text.clone())
                .ok_or_else(|| not_open(&path))?;
            let jobs = context
                .other_state::<Jobs>()
                .expect("the job slot is inserted at registration");
            outlines.ask(jobs, (&path, revision), &text, kind, depth)
        }
    };
    Ok(match outlined {
        Outlined::Ready(items) => items_as_headings(&path, &items),
        Outlined::Pending => OutlineResult {
            headings: Vec::new(),
            complete: false,
        },
    })
}

/// A data document's headings in the shape of `doc.outline`'s.
fn items_as_headings(path: &str, items: &[Item]) -> OutlineResult {
    let headings = items
        .iter()
        .map(|item| OutlineHeading {
            level: item.level,
            slug: item.slug.clone(),
            text: item.text.clone(),
            location: HeadingLocation {
                path: path.to_owned(),
                pos: item.pos,
            },
            kind: Some(SymbolKind::Section),
        })
        .collect();
    OutlineResult {
        headings,
        complete: true,
    }
}

/// A source document's outline in the shape of headings: each
/// definition's name is its text, and its slug once made unique as
/// github-slugger makes a heading's (`pathlamp_markdown::outline`): a
/// slug already handed out gets the first free suffix `-1`, `-2`, …
fn definitions_as_headings(outline: Outline) -> OutlineResult {
    let mut slugs = Slugs::default();
    let headings = outline
        .symbols
        .into_iter()
        .map(|definition| {
            let slug = slugs.make(&definition.name);
            OutlineHeading {
                level: definition.level,
                slug,
                text: definition.name,
                location: HeadingLocation {
                    path: definition.location.path,
                    pos: definition.location.pos,
                },
                kind: Some(definition.kind),
            }
        })
        .collect();
    OutlineResult {
        headings,
        complete: outline.complete,
    }
}

/// The current document, or `1001 doc.no_current`.
pub(super) fn current(open: &Open) -> Result<&Arc<Document>, Error> {
    open.current().ok_or_else(no_current)
}

fn no_current() -> Error {
    Error::not_found("doc.no_current", "no document is open")
}

pub(super) fn not_a_file(path: &str) -> Error {
    Error::not_permitted("doc.not_a_file", format!("`{path}` is not a file on disk"))
        .with_data("path", path.into())
}

/// `1001 doc.not_found` if the file `path` of an open document leads away by
/// now, in `sight`: it, or a directory above it, may have been replaced by a
/// link since it was read. Nothing behind the link is looked at.
pub(super) fn refuse_away(sight: &Sight, path: &str) -> Result<(), Error> {
    let Some(why) = sight.leads_by_now(Path::new(path)).away() else {
        return Ok(());
    };
    let message = format!("cannot read `{path}`: by now it {why}");
    Err(Error::not_found("doc.not_found", message).with_data("path", path.into()))
}

/// Standard input, opened before and closed since: it is read once.
fn stdin_taken() -> Error {
    Error::not_found(
        "doc.not_open",
        "standard input was closed and cannot be read again",
    )
    .with_data("path", STDIN.into())
}

fn not_open(path: &str) -> Error {
    Error::not_found("doc.not_open", format!("`{path}` is not open")).with_data("path", path.into())
}

/// The document of `path` read from disk as markdown, or the current
/// document as markdown when there is no path. A directory document is
/// returned as it is: its links are its own, not parsed from its text.
/// So is a markdown document, which is held parsed already, without its
/// implicit links: parsing 3.5 MiB again took half a second in a debug
/// build.
pub(super) fn markdown_of(open: &Open, path: Option<&str>) -> Result<Arc<Document>, Error> {
    match path {
        Some(path) => read_markdown(open, path).map(Arc::new),
        None => current(open).map(as_markdown),
    }
}

/// `document` when its links are its own, else its text parsed as markdown:
/// a document of its own, not of the revision of `document`.
pub(super) fn as_markdown(document: &Arc<Document>) -> Arc<Document> {
    if matches!(
        document.kind,
        DocumentKind::Markdown
            | DocumentKind::Directory
            | DocumentKind::Results
            | DocumentKind::Blame
            | DocumentKind::Diff
    ) {
        return Arc::clone(document);
    }
    pathlamp_markdown::parse(&document.path, document.text.clone()).into()
}

fn links_of<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Links {
    detection(context.registry_mut())
}

fn detection(registry: &mut Registry) -> &mut Links {
    registry
        .state_mut::<Links>()
        .expect("the detection slot is inserted at registration")
}

fn jobs_of<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Jobs {
    context
        .other_state::<Jobs>()
        .expect("the jobs slot is inserted at registration")
}

/// Whether the option `nav.implicit_links` is on.
fn implicit_links_on(context: &mut Context<'_, Open>) -> bool {
    context
        .other_state::<ConfigLoad>()
        .is_none_or(|config| config.implicit_links())
}

/// The implicit links stored for the current document as it is now:
/// none while the option is off, for a document that is not markdown,
/// and until its job was collected.
pub(super) fn stored_links(context: &mut Context<'_, Open>) -> Vec<Found> {
    if !implicit_links_on(context) {
        return Vec::new();
    }
    let Some((path, revision)) = context
        .state_mut()
        .current()
        .filter(|d| d.kind == DocumentKind::Markdown)
        .map(|d| (d.path.clone(), d.revision))
    else {
        return Vec::new();
    };
    links_of(context).of(&path, revision).unwrap_or_default()
}

/// The current document as it is open, with the links in it that
/// [`stored_links`] gives woven in, or `1001 doc.no_current`.
pub(super) fn current_with_links(context: &mut Context<'_, Open>) -> Result<Arc<Document>, Error> {
    links::current(context.registry_mut()).ok_or_else(no_current)
}

/// The document `doc.links` lists, as [`markdown_of`] gives it with
/// the implicit links woven in, and whether they are all there. A
/// `path` is read and its links found here, in the calling thread. The
/// current document's are found by a job when the session has a loop,
/// and here, and kept, when it has none; the job is started once for a
/// document and revision.
fn with_implicit_links(
    context: &mut Context<'_, Open>,
    path: Option<&str>,
) -> Result<(Arc<Document>, bool), Error> {
    let enabled = implicit_links_on(context);
    let Some(path) = path else {
        return current_with_implicit_links(context, enabled);
    };
    // A `results` document is the session's alone: its id names no file.
    if let Some(open_already) =
        open_document(context.state_mut(), path).filter(|d| d.kind == DocumentKind::Results)
    {
        return Ok((Arc::clone(open_already), true));
    }
    let document = markdown_of(context.state_mut(), Some(path))?;
    if !enabled {
        return Ok((document, true));
    }
    let known = super::sym::known(context.registry_mut(), &document.path);
    let found = links::extract(
        &document,
        &fallback_root(),
        &known,
        context.state_mut().sight(),
    );
    Ok((links::woven(document, &found), true))
}

fn current_with_implicit_links(
    context: &mut Context<'_, Open>,
    enabled: bool,
) -> Result<(Arc<Document>, bool), Error> {
    let path = current(context.state_mut())?.path.clone();
    if reading::reading(context.registry_mut(), &path).is_some() {
        // The text has none, and is not parsed here to look for them.
        let open = context.state_mut();
        return Ok((Arc::clone(current(open)?), false));
    }
    let open = context.state_mut();
    let document = markdown_of(open, None)?;
    let key = open
        .current()
        .filter(|d| enabled && d.kind == DocumentKind::Markdown)
        .map(|d| (d.path.clone(), d.revision));
    let Some((path, revision)) = key else {
        return Ok((document, true));
    };
    let known = super::sym::known(context.registry_mut(), &path);
    let stored = links_of(context).entry(&path, revision);
    if let Some((_, with)) = &stored
        && known
            .index
            .as_ref()
            .is_none_or(|index| with.as_ref().is_some_and(|with| Arc::ptr_eq(with, index)))
    {
        return Ok((current_with_links(context)?, true));
    }
    if jobs_of(context).has_loop() {
        // What was found stands until the job that looks again at the
        // identifiers is collected.
        ask_detection(context.registry_mut(), &path, revision, known);
        return Ok((current_with_links(context)?, false));
    }
    let found = links::extract(
        &document,
        &fallback_root(),
        &known,
        context.state_mut().sight(),
    );
    links_of(context).store(&path, revision, found, known.index);
    Ok((current_with_links(context)?, true))
}

/// The links of `found` that name a file: what a job that only looks
/// at the identifiers again keeps.
fn paths_of(found: &[Found]) -> Vec<Found> {
    found
        .iter()
        .filter(|f| f.kind == LinkKind::ImplicitPath)
        .cloned()
        .collect()
}

/// Has the links of the open document at `path` looked for, unless that
/// was asked for this `revision` and the index in `known` before: a job
/// that was cancelled or failed is not started again by every ask. While
/// a job runs for the document, which looks at the text before or knows
/// another index, the ask waits for it ([`carry_out_ask`]).
fn ask_detection(registry: &mut Registry, path: &str, revision: u64, known: Known) {
    if !detection(registry).first_ask(path, revision, known.index.as_ref()) {
        return;
    }
    let Some(job) = running_detection(registry, path) else {
        if let Some(document) = registry.state::<Open>().and_then(|open| open.get(path)) {
            let document = Arc::clone(document);
            start_detection(registry, document, known);
        }
        return;
    };
    detection(registry).wait(path);
    let path = path.to_owned();
    // The job is `running` until the next one is started, so who waits
    // for the jobs that run waits for both.
    let next = move |registry: &mut Registry, result| {
        carry_out_ask(registry, &path);
        result
    };
    if let Some(jobs) = registry.state_mut::<Jobs>() {
        jobs.after(job, Box::new(next));
    }
}

/// Carries out the ask that waits for the document at `path`, if one
/// does, for the text that is open now. It is dropped when the document
/// is closed or its links are not shown any more.
fn carry_out_ask(registry: &mut Registry, path: &str) {
    if !detection(registry).take_waiting(path) {
        return;
    }
    let document = registry
        .state::<Open>()
        .and_then(|open| open.get(path))
        .filter(|document| links::shown_in(registry, document))
        .cloned();
    let Some(document) = document else {
        detection(registry).forget_ask(path);
        return;
    };
    let known = super::sym::known(registry, path);
    // Later than what was asked for, perhaps: asked for from now on.
    detection(registry).first_ask(path, document.revision, known.index.as_ref());
    start_detection(registry, document, known);
}

/// Carries out the asks whose job ended with no result, cancelled or
/// failed: nothing follows such a job. The session calls this after every
/// command and every collection of jobs.
pub(crate) fn carry_out_asks(registry: &mut Registry) {
    for path in detection(registry).waiting() {
        if running_detection(registry, &path).is_none() {
            carry_out_ask(registry, &path);
        }
    }
}

/// The number of the detection job that runs for the document at `path`.
fn running_detection(registry: &Registry, path: &str) -> Option<u64> {
    let job = registry.state::<Links>()?.job(path)?;
    let state = registry.state::<Jobs>()?.table().state(job);
    (state == Some(State::Running)).then_some(job)
}

/// Starts the detection job of the open `document`. When the paths in
/// this revision are found, the job checks the identifiers only.
fn start_detection(registry: &mut Registry, document: Arc<Document>, known: Known) {
    let Some(sight) = registry.state::<Open>().map(|open| open.sight().clone()) else {
        return;
    };
    let links = detection(registry);
    let paths = links
        .entry(&document.path, document.revision)
        .map(|(found, _)| paths_of(&found));
    let plan = links.plan(document, fallback_root(), known, paths, sight);
    let Some(jobs) = registry.state_mut::<Jobs>() else {
        return;
    };
    let (_, started) = plan.spawn(jobs);
    detection(registry).started(started);
}

/// The path that identifies the document of a typed `path`: the absolute
/// path of an existing file, symlinks resolved. Errors as
/// [`read_file`] does. `-` is standard input and stays `-`, whatever the
/// working directory holds under that name, which is `./-`; so are the
/// other names of it ([`names_stdin`]). A pipe keeps the path typed, made
/// absolute: what the link of a `<(command)` leads to has no path. So a
/// typed path goes through here before it is looked up. A link's target is
/// not typed: `nav.follow` joins it to its document's directory first.
pub(super) fn resolve(path: &str) -> Result<String, Error> {
    if names_stdin(path) {
        return Ok(STDIN.to_owned());
    }
    match special_at(Path::new(path)) {
        Some(Special::NamedPipe) => Ok(absolute(path)),
        // One of a file descriptor has no path either.
        Some(Special::Socket) => Err(special_refusal(path, Special::Socket)),
        _ => canonical(path),
    }
}

/// `path` made absolute, with nothing in it followed.
fn absolute(path: &str) -> String {
    std::path::absolute(path).map_or_else(
        |_| path.to_owned(),
        |path| path.to_string_lossy().into_owned(),
    )
}

/// The absolute path of an existing file, symlinks resolved, or the error
/// of a read of it.
fn canonical(path: &str) -> Result<String, Error> {
    paths::canonicalize(path)
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| io_error(path, &e))
}

/// The absolute path of a file that may no longer exist: what
/// [`resolve`] gives for one that exists; for one that does not, its
/// directory resolved and its name kept. The error is [`resolve`]'s
/// when the directory cannot be resolved either.
pub(super) fn resolve_gone(path: &str) -> Result<String, Error> {
    resolve(path).or_else(|error| {
        let path = Path::new(path);
        let Some(name) = path.file_name() else {
            return Err(error);
        };
        let dir = match path.parent() {
            Some(dir) if !dir.as_os_str().is_empty() => dir,
            _ => Path::new("."),
        };
        paths::canonicalize(dir)
            .map(|dir| paths::join(&dir, &name.to_string_lossy()))
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|_| error)
    })
}

/// The open document a path or an id names, if there is one.
pub(super) fn open_document<'a>(open: &'a Open, path: &str) -> Option<&'a Arc<Document>> {
    open.get(&resolve_lenient(open, path))
}

/// Like [`resolve`], but a pipe the session streams has the path it was
/// first opened by, and the path of a document that is open is that
/// document (never the file `./-` for `-`), whatever became of its file, and a path that cannot be
/// resolved stays as given.
pub(super) fn resolve_lenient(open: &Open, path: &str) -> String {
    if names_stdin(path) {
        return STDIN.to_owned();
    }
    [path.to_owned(), absolute(path)]
        .into_iter()
        .find(|own| open.get(own).is_some())
        .or_else(|| open.streams().of_pipe(path).map(str::to_owned))
        .unwrap_or_else(|| resolve(path).unwrap_or_else(|_| path.to_owned()))
}

/// Where a command that only reads the typed `path` gets it.
enum Source<'a> {
    /// The open document of standard input or a pipe, in a session that
    /// streams them.
    Open(&'a Arc<Document>),
    /// Standard input read to its end, in a session that does not.
    Input(TextStore),
    /// A named pipe, to be read to its end as a file is.
    Pipe,
    /// A file: whatever is there and is no pipe.
    File,
}

/// The source of the typed `path` for a command that only reads it: `1001
/// doc.not_open` for standard input and a pipe when the session streams
/// them and it is not open. Every such command gets it here, through
/// [`read`] or [`parse`]; one that opens it, through [`load_typed`] or
/// [`load_noted`].
fn source<'a>(open: &'a Open, path: &str) -> Result<Source<'a>, Error> {
    let streamed = |name: &str| {
        let document = open_document(open, name).map(Source::Open);
        document.ok_or_else(|| not_open(name))
    };
    if names_stdin(path) {
        return match open.streams().read_to_end() {
            Some(read) => read.map(Source::Input).map_err(|e| stdin_unreadable(&e)),
            None => streamed(STDIN),
        };
    }
    if !leads_to_pipe(path) {
        Ok(Source::File)
    } else if open.streams().is_streaming() {
        streamed(&absolute(path))
    } else {
        Ok(Source::Pipe)
    }
}

/// The text of the typed `path` for a command that only reads it, see
/// [`source`].
pub(super) fn read(open: &Open, path: &str) -> Result<TextStore, Error> {
    Ok(match source(open, path)? {
        Source::Open(document) => document.text.clone(),
        Source::Input(text) => text,
        Source::Pipe => read_pipe(path)?.0,
        Source::File => read_as_declared(path)?.0,
    })
}

/// Reads and decodes a file that nobody typed now. Missing is `1001
/// doc.not_found`; present but unreadable (a directory, no permission, a
/// pipe, a socket, a device) is `1003 doc.unreadable`. `-` is a file's
/// name here, never standard input. For a job, which waits no longer than
/// a command does for what others hold.
pub(super) fn read_file(path: &str) -> Result<TextStore, Error> {
    regular::with_time_of_its_own(|| read_as_declared(path)).map(|(text, _)| text)
}

/// Reads a file and decodes it as its `.editorconfig` declares it:
/// ISO 8859-1 under `charset = latin1`, lossy UTF-8 otherwise. Also
/// returns the tab width the `.editorconfig` gives the file. The
/// `.editorconfig` files are read again on every call. The errors are
/// those of [`read_file`].
fn read_as_declared(path: &str) -> Result<Decoded, Error> {
    let bytes = read_bytes(path).map_err(|unread| unread_error(path, unread))?;
    Ok(decode(path, &bytes))
}

/// [`read_as_declared`] for the pipe `path`, which the reader typed: its
/// writer is waited for.
fn read_pipe(path: &str) -> Result<Decoded, Error> {
    let bytes = regular::open_pipe(Path::new(path))
        .and_then(regular::read_all)
        .map_err(|unread| unread_error(path, unread))?;
    Ok(decode(path, &bytes))
}

/// The bytes of the regular file `path`. Nothing else is opened, and only
/// a file that another program holds is waited for, within the time that
/// the command has.
fn read_bytes(path: &str) -> Result<Vec<u8>, Unread> {
    open_file(path).and_then(regular::read_all)
}

/// Opens the regular file `path`. One that is not given back in time is
/// refused as leased ([`is_leased`]).
fn open_file(path: &str) -> Result<File, Unread> {
    regular::open(Path::new(path)).map_err(|unread| match unread {
        Unread::Failed(e) if e.kind() == io::ErrorKind::WouldBlock => {
            Unread::Refused(Refusal::Unreadable(e.kind()))
        }
        Unread::Failed(e) if e.kind() == io::ErrorKind::IsADirectory => {
            Unread::Failed(regular::directory_error())
        }
        other => other,
    })
}

/// Whether the file is not read because another program holds it and has
/// not given it back.
fn is_leased(unread: &Unread) -> bool {
    matches!(
        unread,
        Unread::Refused(Refusal::Unreadable(io::ErrorKind::WouldBlock))
    )
}

fn unread_error(path: &str, unread: Unread) -> Error {
    io_error(path, &unread.into())
}

/// Reads at most `cap` bytes of the regular file `path` and decodes them as
/// [`read_as_declared`] does, and says whether the file has more. A
/// prefix cut short ends at its last line ending; with none, at the
/// cap.
pub(super) fn read_prefix(path: &str, cap: usize) -> Result<(TextStore, Option<u8>, bool), Error> {
    let mut bytes = Vec::new();
    open_file(path)
        .map_err(io::Error::from)
        .and_then(|file| {
            // Some files of `/proc` give their bytes only by eights.
            let most = (cap as u64 + 1).next_multiple_of(8);
            io::Read::read_to_end(&mut io::Read::take(file, most), &mut bytes)
        })
        .map_err(|e| io_error(path, &e))?;
    let more = bytes.len() > cap;
    if more {
        bytes.truncate(cap);
        if let Some(newline) = bytes.iter().rposition(|&b| b == b'\n') {
            bytes.truncate(newline + 1);
        }
    }
    let (text, tab_width) = decode(path, &bytes);
    Ok((text, tab_width, more))
}

/// `bytes` of the file `path` as text: Latin-1 when its
/// `.editorconfig` says so, else UTF-8; and the tab width it gives.
fn decode(path: &str, bytes: &[u8]) -> Decoded {
    let declared = pathlamp_fs::editorconfig(std::path::Path::new(path));
    let text = if declared.latin1 {
        TextStore::from_latin1(bytes)
    } else {
        TextStore::from_bytes(bytes)
    };
    (text, declared.tab_width)
}

/// `1003 doc.unreadable` if `file` (shown as `path`), symlinks followed,
/// is a named pipe, a socket or a device: for a target that nobody
/// typed, which must not hold the program. It is not opened.
pub(super) fn refuse_special(file: &Path, path: &str) -> Result<(), Error> {
    match special_at(file) {
        Some(what) => Err(special_refusal(path, what)),
        None => Ok(()),
    }
}

/// What the file `path` is when [`refuse_special`] refuses it, in the words
/// of a status line that has the path beside them; `None` when it does not.
pub(crate) fn file_refusal(path: &str) -> Option<String> {
    let what = named(special_at(Path::new(path))?);
    Some(format!("the file is a {what} now"))
}

/// Why the file of a document was not read again that another program holds
/// ([`is_leased`]), in the words of a status line, as [`file_refusal`].
pub(crate) fn leased_refusal() -> String {
    let why = Refusal::Unreadable(io::ErrorKind::WouldBlock);
    format!("the file {why}")
}

fn named(what: Special) -> &'static str {
    match what {
        Special::NamedPipe => "named pipe",
        Special::Socket => "socket",
        Special::Device => "device",
    }
}

fn special_refusal(path: &str, what: Special) -> Error {
    let what = named(what);
    Error::not_permitted(
        "doc.unreadable",
        format!("cannot read `{path}`: is a {what}"),
    )
    .with_data("path", path.into())
}

fn io_error(path: &str, e: &io::Error) -> Error {
    let message = format!("cannot read `{path}`: {e}");
    let error = if e.kind() == io::ErrorKind::NotFound {
        Error::not_found("doc.not_found", message)
    } else {
        Error::not_permitted("doc.unreadable", message)
    };
    error.with_data("path", path.into())
}

/// The value of the option `source.long_line_threshold`, in bytes.
pub(super) fn long_line_threshold<S: 'static>(context: &mut Context<'_, S>) -> usize {
    context
        .other_state::<ConfigLoad>()
        .map_or(ConfigLoad::DEFAULT_LONG_LINE_THRESHOLD, |config| {
            config.long_line_threshold()
        })
}

/// The document of the typed `path` for a command that only reads it, see
/// [`source`]: a file as [`parse_file`] parses it; no `.editorconfig`
/// applies to standard input.
pub(crate) fn parse(open: &Open, path: &str, threshold: usize) -> Result<Arc<Document>, Error> {
    Ok(match source(open, path)? {
        Source::Open(document) => Arc::clone(document),
        Source::Input(text) => parse_text(STDIN, text, threshold).into(),
        Source::Pipe => parse_decoded(path, read_pipe(path)?, threshold).into(),
        Source::File => parse_file(path, threshold)?.into(),
    })
}

/// Reads a file and parses it by its detected kind: table (`.csv`,
/// `.tsv`), markdown, coloured text (SGR sequences in its first 4 096
/// bytes), source or text. A line of a source file longer
/// than `threshold` bytes is guarded. The document has the tab width
/// the file's `.editorconfig` gives it.
pub(super) fn parse_file(path: &str, threshold: usize) -> Result<Document, Error> {
    Ok(parse_decoded(path, read_as_declared(path)?, threshold))
}

/// The text of a file, and the tab width its `.editorconfig` gives it.
type Decoded = (TextStore, Option<u8>);

/// The document of a file whose text and tab width are `decoded`.
fn parse_decoded(path: &str, decoded: Decoded, threshold: usize) -> Document {
    let (text, tab_width) = decoded;
    let mut document = parse_text(path, text, threshold);
    document.tab_width = tab_width;
    document
}

/// Reads a file and decodes it, and says what was read: the stamp the file
/// had just before the read, so that a write during or after it is a change
/// to the stamp, and a hash of the very bytes that were decoded. No read for a
/// file that cannot be examined, or when nothing is `watched`: the read would
/// be dropped, and a racy one is not hashed for nothing.
fn read_stamped(path: &str, watched: bool) -> Result<(Decoded, Option<Read>), Unread> {
    let started = SystemTime::now();
    let stamp = pathlamp_fs::stamp_of(Path::new(path));
    let bytes = read_bytes(path)?;
    let read = stamp
        .filter(|_| watched)
        .map(|stamp| Read::of(stamp, &bytes, started));
    Ok((decode(path, &bytes), read))
}

/// Parses `text` as a document of `kind`, which was found already.
/// Coloured input has no kind of its own (it is text), so a text
/// document is parsed as coloured again when its text has SGR (P58).
fn parse_as(kind: DocumentKind, path: &str, text: TextStore, threshold: usize) -> Document {
    match kind {
        DocumentKind::Markdown => pathlamp_markdown::parse(path, text),
        DocumentKind::Source => pathlamp_source::parse(path, text, threshold),
        _ if pathlamp_source::has_sgr(text.text()) => pathlamp_source::parse_ansi(path, text),
        _ => Document::from_text(path, text),
    }
}

/// What a file is parsed with.
#[derive(Clone, Copy, PartialEq)]
enum Parser {
    Table,
    Markdown,
    /// Coloured input (P58): its SGR colours become span styles, whatever
    /// the file's extension says.
    Coloured,
    Source,
    /// None: it is plain text.
    Plain,
}

impl Parser {
    /// The one for the file `path`, told by its name and the first bytes of
    /// its `text`.
    fn of(path: &str, text: &str) -> Parser {
        if pathlamp_source::is_table(path) {
            Parser::Table
        } else if is_markdown(path, text) {
            Parser::Markdown
        } else if pathlamp_source::has_sgr(text) {
            Parser::Coloured
        } else if pathlamp_source::is_source(path, text) {
            Parser::Source
        } else {
            Parser::Plain
        }
    }
}

/// The other view that the file `path` has once it is parsed.
pub(crate) fn other_view(path: &str, text: &str) -> Option<OtherView> {
    let language = match Parser::of(path, text) {
        Parser::Markdown => return Some(OtherView::Rendered),
        Parser::Table => return None,
        Parser::Source => pathlamp_source::detect_language(path, text),
        Parser::Coloured | Parser::Plain => None,
    };
    Kind::of(path, language, text).map(OtherView::Rows)
}

/// Parses `text` as what the file `path` is.
pub(crate) fn parse_text(path: &str, text: TextStore, threshold: usize) -> Document {
    match Parser::of(path, text.text()) {
        Parser::Table => pathlamp_source::parse_table(path, text),
        Parser::Markdown => pathlamp_markdown::parse(path, text),
        Parser::Coloured => pathlamp_source::parse_ansi(path, text),
        Parser::Source => pathlamp_source::parse(path, text, threshold),
        Parser::Plain => Document::from_text(path, text),
    }
}

/// Bytes of an extensionless file's text that are looked at when sniffing.
const SNIFF_BYTES: usize = 4096;

/// Whether a file is markdown. A known extension decides (case-insensitive);
/// any other extension means text, for now. Only a file with no extension is
/// sniffed: it is markdown if its text starts with a `---` front matter line,
/// or its first non-blank line is an ATX heading (one to six `#`, then a
/// space or tab). A byte order mark at the start is passed over. Only the
/// first [`SNIFF_BYTES`] bytes are looked at.
fn is_markdown(path: &str, text: &str) -> bool {
    match std::path::Path::new(path).extension() {
        Some(ext) => {
            let ext = ext.to_string_lossy().to_lowercase();
            pathlamp_fs::MARKDOWN_EXTENSIONS.contains(&ext.as_str())
        }
        None => sniff_markdown(text),
    }
}

fn sniff_markdown(text: &str) -> bool {
    let mut end = text.len().min(SNIFF_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let prefix = &text[..end];
    let prefix = &prefix[byte_order_mark_len(prefix)..];
    let starts_with_front_matter = prefix.lines().next().is_some_and(|l| l.trim_end() == "---");
    starts_with_front_matter
        || prefix
            .lines()
            .find(|l| !l.trim().is_empty())
            .is_some_and(is_atx_heading)
}

fn is_atx_heading(line: &str) -> bool {
    let rest = line.trim_start_matches('#');
    let hashes = line.len() - rest.len();
    (1..=6).contains(&hashes) && rest.starts_with([' ', '\t'])
}

/// What [`read`] gives for `path` parsed as markdown, whatever its
/// extension.
fn read_markdown(open: &Open, path: &str) -> Result<Document, Error> {
    let (path, text) = match source(open, path)? {
        Source::Open(document) => (document.path.as_str(), document.text.clone()),
        Source::Input(text) => (STDIN, text),
        Source::Pipe => (path, read_pipe(path)?.0),
        Source::File => (path, read_as_declared(path)?.0),
    };
    Ok(pathlamp_markdown::parse(path, text))
}

/// What the link resolver says of a link of the document listed.
type Check<'a> = &'a dyn Fn(&Link) -> Resolution;

/// The links of `blocks` with their spans' ranges, in the order of
/// [`Document::links`].
fn collect_blocks(
    blocks: &[Block],
    check: Option<Check<'_>>,
    within: Option<Range>,
    out: &mut Vec<LinkEntry>,
) {
    for b in blocks {
        collect_spans(&b.spans, check, within, out);
        for cell in b.rows.iter().flatten() {
            collect_spans(cell, check, within, out);
        }
        collect_blocks(&b.children, check, within, out);
    }
}

/// Whether `source` shares a character with `range` or begins where it
/// does.
fn in_range(source: Range, range: Range) -> bool {
    let (from, to) = (range.start.offset, range.end.offset);
    let (start, end) = (source.start.offset, source.end.offset);
    start == from || (start < to && from < end)
}

fn collect_spans(
    spans: &[Span],
    check: Option<Check<'_>>,
    within: Option<Range>,
    out: &mut Vec<LinkEntry>,
) {
    for s in spans {
        if let Some(link) = &s.link
            && within.is_none_or(|range| in_range(s.source, range))
        {
            let checked = check.map(|check| check(link));
            let unchecked = checked.as_ref().is_some_and(|c| c.unchecked);
            out.push(LinkEntry {
                id: link.id.clone(),
                kind: link.kind,
                target: link.target.clone(),
                title: link.title.clone(),
                source: s.source,
                broken: checked.filter(|c| !c.unchecked).map(|c| !c.exists),
                unchecked: unchecked.then_some(true),
            });
        }
        collect_spans(&s.children, check, within, out);
    }
}

fn resolve_range(store: &TextStore, spec: &RangeSpec) -> Result<Range, Error> {
    store
        .resolve_range(spec)
        .map_err(|e| Error::invalid_params("doc.invalid_range", format!("invalid range: {e}")))
}

/// Hands the watch what was read of the files opened since the last
/// call, whichever command opened them; the session calls this after
/// every command, before the watch follows the open documents.
pub(crate) fn note_reads(registry: &mut Registry) {
    let Some(reads) = registry.state_mut::<Open>().map(Open::take_reads) else {
        return;
    };
    if let Some(watch) = registry.state_mut::<Watch>() {
        for (path, read) in reads {
            watch.note_read(&path, read);
        }
    }
}

/// Publishes `doc.opened` for each file or directory that entered the
/// open set since the last call, whichever command put it there; the
/// session calls this after every command, before the hooks run (and
/// `hooks` after a hook's own follow-up, so that it is attributed).
/// `doc.open` and `dir.open` publish their own and take theirs.
pub(crate) fn publish_entered(registry: &mut Registry) {
    let Some(paths) = registry.state_mut::<Open>().map(Open::take_entered) else {
        return;
    };
    for path in paths {
        registry.bus().publish("doc.opened", json!({"path": path}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gone_file_named_without_a_directory_is_in_the_working_directory() {
        let name = "pathlamp-resolve-gone-no-such-file.txt";
        let want = std::fs::canonicalize(".").unwrap().join(name);
        assert_eq!(resolve_gone(name).unwrap(), want.to_string_lossy());
    }

    #[test]
    fn a_file_with_no_header_lines_is_named_by_its_diff_git_line() {
        let named = |line| diff_file_path(line, std::iter::empty());
        assert_eq!(named("diff --git a/empty b/empty"), "empty");
        assert_eq!(named("diff --git a/dir/f.txt b/dir/f.txt"), "dir/f.txt");
    }

    #[test]
    fn a_diff_git_line_without_the_a_prefix_is_its_own_name() {
        let named = |line| diff_file_path(line, std::iter::empty());
        assert_eq!(named("diff --git x/f y/f"), "x/f y/f");
        assert_eq!(named("diff --git a/ b/"), "a/ b/");
    }

    #[test]
    fn sniff_ignores_text_past_the_prefix() {
        let late = format!("{}\n# late\n", "x".repeat(SNIFF_BYTES));
        assert!(!sniff_markdown(&late));
        assert!(!sniff_markdown(""));
        assert!(!sniff_markdown("#nospace\n"));
    }

    #[test]
    fn sniff_survives_a_multibyte_char_at_the_cut() {
        let text = format!("{}\u{e9}\u{e9}", "x".repeat(SNIFF_BYTES - 1));
        assert!(!sniff_markdown(&text));
    }

    /// A stream's kind is found once, on its first text; later text is
    /// parsed as that kind. Plain text stays plain (no spans), and only
    /// text with SGR is parsed as coloured.
    #[test]
    fn parse_as_text_is_coloured_only_when_the_text_has_sgr() {
        let plain = parse_as(
            DocumentKind::Text,
            "-",
            TextStore::from_bytes(b"a\nb\n"),
            1000,
        );
        assert_eq!(plain.kind, DocumentKind::Text);
        assert!(plain.blocks.iter().all(|b| b.spans.is_empty()));

        let coloured = parse_as(
            DocumentKind::Text,
            "-",
            TextStore::from_bytes(b"\x1b[31mred\x1b[0m\n"),
            1000,
        );
        assert_eq!(coloured.kind, DocumentKind::Text);
        assert!(coloured.blocks[0].spans.iter().any(|s| s.style.is_some()));
    }

    #[test]
    fn a_stream_the_parser_failed_on_is_parsed_as_markdown_again_when_more_arrives() {
        pathlamp_markdown::panic_on("core-stream-kind");
        let parsed = |text: &str| parse_text(STDIN, TextStore::from_bytes(text.as_bytes()), 1000);
        let failed = parsed("# core-stream-kind\n");
        assert!(failed.parse_failed);
        assert_eq!(kind_of_stream(&failed), DocumentKind::Markdown);
        assert_eq!(kind_of_stream(&parsed("# a\n")), DocumentKind::Markdown);
        assert_eq!(kind_of_stream(&parsed("a\n")), DocumentKind::Text);
    }

    fn definition(name: &str) -> crate::symbols::Definition {
        crate::symbols::Definition {
            name: name.to_owned(),
            kind: SymbolKind::Function,
            level: 1,
            location: pathlamp_model::Location::new(
                "/x.sh",
                Pos {
                    offset: 0,
                    line: 1,
                    col: 1,
                },
            ),
            extent: None,
            stale: None,
        }
    }

    /// As github-slugger does it: a slug made unique is checked against
    /// the slugs handed out so far, so it never repeats a name that is
    /// written that way.
    #[test]
    fn a_slug_made_unique_never_repeats_a_name_written_with_the_suffix() {
        let outline = Outline {
            symbols: ["run", "run-1", "run", "run", "run-1"]
                .map(definition)
                .into(),
            source: crate::symbols::Source::Scopes,
            complete: true,
        };
        let slugs: Vec<String> = definitions_as_headings(outline)
            .headings
            .into_iter()
            .map(|h| h.slug)
            .collect();
        assert_eq!(slugs, ["run", "run-1", "run-2", "run-3", "run-1-1"]);
    }

    fn registry_with_resolver(resolver: Option<super::super::open::LinkResolver>) -> Registry {
        let mut registry = Registry::new();
        register(&mut registry).unwrap();
        if let Some(resolver) = resolver {
            registry
                .state_mut::<Open>()
                .unwrap()
                .set_link_resolver(resolver);
        }
        registry
    }

    /// A file with two links, in a directory of its own: the directory
    /// (removed when dropped) and the file's path.
    fn links_file(name: &str) -> (tempfile::TempDir, String) {
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-doc-{name}-"))
            .tempdir()
            .unwrap();
        let path = temp.path().join("links.md");
        std::fs::write(&path, "[a](a.md) [b](b.md)\n").unwrap();
        (temp, path.to_string_lossy().into_owned())
    }

    #[test]
    fn check_without_a_registered_resolver_is_1004() {
        let mut registry = registry_with_resolver(None);
        let (_dir, path) = links_file("none");
        let error = registry
            .dispatch("doc.links", json!({"path": path, "check": true}))
            .unwrap_err();
        assert_eq!(error.code(), 1004);
        assert_eq!(error.kind(), "doc.no_link_resolver");
    }

    #[test]
    fn without_check_the_resolver_is_not_asked() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let mut registry = registry_with_resolver(Some(Box::new(move |_, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            Resolution {
                exists: false,
                unchecked: false,
            }
        })));
        let (_dir, path) = links_file("count");
        for params in [json!({"path": path}), json!({"path": path, "check": false})] {
            let result = registry.dispatch("doc.links", params).unwrap();
            assert!(result["links"][0].get("broken").is_none());
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        let result = registry
            .dispatch("doc.links", json!({"path": path, "check": true}))
            .unwrap();
        assert_eq!(result["links"][1]["broken"], true);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    /// One detection job per document at a time: a document of a new
    /// revision is not detected again while its job runs, and is, asked
    /// for meanwhile or later, once that job is done. Closing a document
    /// cancels its own job only.
    #[test]
    fn a_new_revision_starts_a_job_only_when_the_documents_job_is_done() {
        use std::sync::mpsc;
        use std::sync::{Arc, Mutex};

        let temp = tempfile::Builder::new()
            .prefix("pathlamp-doc-detect-")
            .tempdir()
            .unwrap();
        let file = |name: &str| {
            let path = temp.path().join(name);
            std::fs::write(&path, "See a.md here.\n").unwrap();
            path.to_string_lossy().into_owned()
        };
        let (a, b, c) = (file("a.md"), file("b.md"), file("c.md"));

        let mut session = crate::Session::new();
        let (wake, woken) = mpsc::channel();
        session.set_job_waker(move || {
            let _ = wake.send(());
        });
        let (gate, gated) = mpsc::channel::<()>();
        let gated = Mutex::new(gated);
        session.hold_implicit_links(move || {
            let _ = gated.lock().unwrap_or_else(|e| e.into_inner()).recv();
        });
        let gate = Arc::new(Mutex::new(Some(gate)));

        let states = |session: &mut crate::Session| -> Vec<String> {
            let jobs = session.dispatch("job.list", json!({})).unwrap();
            jobs["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|j| j["command"] == "doc.implicit_links")
                .map(|j| j["state"].as_str().unwrap().to_owned())
                .collect()
        };
        let new_revision = |session: &mut crate::Session| {
            let mut document = Document::clone(&session.current_document().unwrap());
            document.revision += 1;
            session
                .state_mut::<Open>()
                .unwrap()
                .replace_derived(document);
        };

        session.dispatch("doc.open", json!({"path": a})).unwrap();
        session.dispatch("doc.links", json!({})).unwrap();
        session.dispatch("doc.open", json!({"path": b})).unwrap();
        session.dispatch("doc.links", json!({})).unwrap();
        assert_eq!(states(&mut session), ["running", "running"]);

        session.dispatch("doc.open", json!({"path": c})).unwrap();
        session.dispatch("doc.close", json!({})).unwrap();
        assert_eq!(
            states(&mut session),
            ["running", "running"],
            "closing a document that has no job cancels no job"
        );

        session.dispatch("doc.close", json!({"path": a})).unwrap();
        assert_eq!(states(&mut session), ["cancelled", "running"]);

        new_revision(&mut session);
        session.dispatch("doc.links", json!({})).unwrap();
        assert_eq!(
            states(&mut session),
            ["cancelled", "running"],
            "no second job while the first runs"
        );

        gate.lock().unwrap().take();
        let turn = |session: &mut crate::Session| {
            woken
                .recv_timeout(std::time::Duration::from_secs(20))
                .unwrap();
            session.collect_jobs();
        };
        while states(&mut session).len() < 3 {
            turn(&mut session);
        }
        assert_eq!(states(&mut session)[..2], ["cancelled", "done"]);
        while states(&mut session)[2] == "running" {
            turn(&mut session);
        }
        assert_eq!(states(&mut session), ["cancelled", "done", "done"]);

        new_revision(&mut session);
        session.dispatch("doc.links", json!({})).unwrap();
        assert_eq!(
            states(&mut session).len(),
            4,
            "a job for the new revision once the last one is done"
        );
    }
}
