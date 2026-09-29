//! `doc.*`: queries on one file, given by `path`.

use std::io;

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_model::{Block, Document, Link, LinkKind, Span};
use codeless_text::{Pos, Range, RangeSpec, TextStore, sanitise};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, JsonSchema)]
struct ParseParams {
    /// The file to parse.
    path: String,
}

#[derive(Serialize, JsonSchema)]
struct ParseResult {
    document: Document,
}

#[derive(Deserialize, JsonSchema)]
struct OutlineParams {
    /// The markdown file. Required until sessions have a current
    /// document.
    path: String,
}

#[derive(Serialize, JsonSchema)]
struct OutlineResult {
    /// The document's headings in order, whatever their nesting.
    headings: Vec<OutlineHeading>,
}

#[derive(Serialize, JsonSchema)]
struct OutlineHeading {
    /// 1 to 6.
    level: u8,
    /// The GitHub-style anchor, unique within the document.
    slug: String,
    /// The heading's plain text.
    text: String,
    /// Where the heading starts.
    location: HeadingLocation,
}

#[derive(Serialize, JsonSchema)]
struct HeadingLocation {
    path: String,
    pos: Pos,
}

#[derive(Deserialize, JsonSchema)]
struct TextParams {
    /// The file to read.
    path: String,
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

#[derive(Deserialize, JsonSchema)]
struct LinksParams {
    /// The markdown file whose links to list. Required for now: without a
    /// session there is no "current document" to default to. The file is
    /// parsed as markdown whatever its extension. `check` and `range` are
    /// not implemented yet and are rejected as unknown parameters.
    path: String,
}

#[derive(Serialize, JsonSchema)]
struct LinksResult {
    /// Every link, image and footnote reference, in document order.
    links: Vec<LinkEntry>,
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
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "doc.parse",
            Layer::Primitive,
            Stability::Unstable,
            "Parses a file into a document: its text and a tree of blocks. \
             Kind `text` gives one `line` block per line.",
        ),
        |p: ParseParams| {
            let text = read(&p.path)?;
            Ok(ParseResult {
                document: Document::from_text(p.path, text),
            })
        },
    )?;
    registry.register(
        CommandSpec::new(
            "doc.links",
            Layer::Primitive,
            Stability::Unstable,
            "Lists every link of a markdown file in document order: explicit, \
             reference and autolinks, images and footnote references, each \
             with its id, kind, target and source range.",
        ),
        |p: LinksParams| {
            let document = read_markdown(&p.path)?;
            let mut links = Vec::new();
            collect_blocks(&document.blocks, &mut links);
            Ok(LinksResult { links })
        },
    )?;
    registry.register(
        CommandSpec::new(
            "doc.outline",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the headings of a markdown file, in order: level, \
             GitHub-style slug, plain text and location.",
        ),
        |p: OutlineParams| {
            let doc = read_markdown(&p.path)?;
            let headings = codeless_markdown::outline(&doc)
                .into_iter()
                .map(|h| OutlineHeading {
                    level: h.level,
                    slug: h.slug,
                    text: h.text,
                    location: HeadingLocation {
                        path: p.path.clone(),
                        pos: h.pos,
                    },
                })
                .collect();
            Ok(OutlineResult { headings })
        },
    )?;
    registry.register(
        CommandSpec::new(
            "doc.text",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the sanitised text of a file in a range, or all of it.",
        ),
        |p: TextParams| {
            let store = read(&p.path)?;
            let text = match p.range {
                None => store.text(),
                Some(spec) => {
                    let range = store.resolve_range(&spec).map_err(|e| {
                        Error::invalid_params("doc.invalid_range", format!("invalid range: {e}"))
                    })?;
                    &store.text()[range.start.offset..range.end.offset]
                }
            };
            Ok(TextResult {
                text: sanitise(text).into_owned(),
            })
        },
    )
}

/// Reads and decodes a file. Missing is `1001 doc.not_found`; present
/// but unreadable (a directory, no permission) is `1003 doc.unreadable`.
fn read(path: &str) -> Result<TextStore, Error> {
    let bytes = std::fs::read(path).map_err(|e| {
        let message = format!("cannot read `{path}`: {e}");
        let error = if e.kind() == io::ErrorKind::NotFound {
            Error::not_found("doc.not_found", message)
        } else {
            Error::not_permitted("doc.unreadable", message)
        };
        error.with_data("path", path.into())
    })?;
    Ok(TextStore::from_bytes(&bytes))
}

/// Reads a file and parses it as markdown, whatever its extension. The
/// errors are those of [`read`].
pub(crate) fn read_markdown(path: &str) -> Result<Document, Error> {
    Ok(codeless_markdown::parse(path, read(path)?))
}

/// The links of `blocks` with their spans' ranges, in the order of
/// [`Document::links`].
fn collect_blocks(blocks: &[Block], out: &mut Vec<LinkEntry>) {
    for b in blocks {
        collect_spans(&b.spans, out);
        for cell in b.rows.iter().flatten() {
            collect_spans(cell, out);
        }
        collect_blocks(&b.children, out);
    }
}

fn collect_spans(spans: &[Span], out: &mut Vec<LinkEntry>) {
    for s in spans {
        if let Some(Link {
            id,
            target,
            title,
            kind,
        }) = &s.link
        {
            out.push(LinkEntry {
                id: id.clone(),
                kind: *kind,
                target: target.clone(),
                title: title.clone(),
                source: s.source,
            });
        }
        collect_spans(&s.children, out);
    }
}
