//! Shared helpers of the XML tests (code 6, format-xml-layout): a
//! generator of well-formed XML that knows which of its bytes are white
//! space between tags, and a small tokenizer of the test's own to read a
//! text back as tokens. Used by `pathlamp-data`'s tests and, through
//! `#[path]`, by `pathlamp-layout`'s `format_xml.rs`.

#![allow(dead_code)]

use std::ops::Range;

use proptest::prelude::*;

/// A generated XML document.
#[derive(Debug, Clone)]
pub struct Xml {
    pub text: String,
    /// Per byte: white space between tags, which a formatted view may
    /// leave out (in element-only content and around the root, never
    /// inside a tag, a text, a mixed element or `xml:space="preserve"`).
    pub droppable: Vec<bool>,
    /// The offset just after the root element's last `>`.
    pub root_end: usize,
}

impl Xml {
    /// Whether byte `i` must be shown: it is neither white space between
    /// tags nor a line terminator (no row holds one).
    pub fn required(&self, i: usize) -> bool {
        !self.droppable[i] && !matches!(self.text.as_bytes()[i], b'\n' | b'\r')
    }
}

// ---------------------------------------------------------------------
// The tree.
// ---------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Node {
    Element(Box<Element>),
    /// The comment's inside, without `<!--` and `-->`.
    Comment(String),
    /// The whole processing instruction.
    Pi(String),
}

#[derive(Debug, Clone)]
struct Element {
    name: String,
    /// Each attribute as written, with the white space before it.
    attributes: Vec<String>,
    /// White space before the `>` or `/>` of the start tag.
    before_close: String,
    preserve: bool,
    content: Content,
}

#[derive(Debug, Clone)]
enum Content {
    /// `<a/>`.
    SelfClosing,
    /// `<a></a>`.
    Empty,
    /// Children, each with the white space before it, then the white
    /// space before the end tag.
    Elements(Vec<(String, Node)>, String),
    /// Text only (with CDATA sections and references); never only white
    /// space.
    Text(String),
    /// Text that is not white space beside child elements.
    Mixed(Vec<Bit>),
}

#[derive(Debug, Clone)]
enum Bit {
    Text(String),
    Node(Node),
}

// ---------------------------------------------------------------------
// Writing it out.
// ---------------------------------------------------------------------

#[derive(Default)]
struct Writer {
    text: String,
    droppable: Vec<bool>,
}

impl Writer {
    /// Bytes that must be shown (line terminators aside).
    fn put(&mut self, s: &str) {
        self.text.push_str(s);
        self.droppable.extend(std::iter::repeat_n(false, s.len()));
    }

    /// White space between tags: droppable unless `keep`; inside a kept
    /// element its line endings are `\n` only and it has no tab, so that
    /// the kept text reads back byte for byte from the laid-out rows
    /// joined with `\n`.
    fn space(&mut self, s: &str, keep: bool) {
        if keep {
            self.put(
                &s.replace("\r\n", "\n")
                    .replace('\r', "\n")
                    .replace('\t', " "),
            );
        } else {
            self.text.push_str(s);
            self.droppable.extend(std::iter::repeat_n(true, s.len()));
        }
    }

    fn node(&mut self, node: &Node, keep: bool) {
        match node {
            Node::Element(e) => self.element(e, keep),
            Node::Comment(c) => {
                self.put("<!--");
                self.put(c);
                self.put("-->");
            }
            Node::Pi(p) => self.put(p),
        }
    }

    fn element(&mut self, e: &Element, keep: bool) {
        let keep = keep || e.preserve;
        self.put("<");
        self.put(&e.name);
        if e.preserve {
            self.put(" xml:space=\"preserve\"");
        }
        for a in &e.attributes {
            self.put(a);
        }
        self.put(&e.before_close);
        match &e.content {
            Content::SelfClosing => {
                self.put("/>");
                return;
            }
            Content::Empty => self.put(">"),
            Content::Elements(children, last) => {
                self.put(">");
                for (space, child) in children {
                    self.space(space, keep);
                    self.node(child, keep);
                }
                self.space(last, keep);
            }
            Content::Text(t) => {
                self.put(">");
                self.put(t);
            }
            Content::Mixed(bits) => {
                self.put(">");
                for bit in bits {
                    match bit {
                        Bit::Text(t) => self.put(t),
                        Bit::Node(n) => self.node(n, true),
                    }
                }
            }
        }
        self.put("</");
        self.put(&e.name);
        self.put(">");
    }
}

// ---------------------------------------------------------------------
// Strategies.
// ---------------------------------------------------------------------

fn lit(s: &'static str) -> BoxedStrategy<String> {
    Just(s.to_string()).boxed()
}

fn concat(pieces: Vec<(u32, BoxedStrategy<String>)>, max: usize) -> BoxedStrategy<String> {
    prop::collection::vec(prop::strategy::Union::new_weighted(pieces), 0..max)
        .prop_map(|v| v.concat())
        .boxed()
}

/// Characters the sanitiser replaces and XML 1.0 allows in text: DEL, a
/// C1 control (CSI) and a bidi override.
fn dirty_pieces(dirty: bool) -> Vec<(u32, BoxedStrategy<String>)> {
    if dirty {
        vec![(1, lit("\u{7f}")), (1, lit("\u{9b}")), (1, lit("\u{202e}"))]
    } else {
        Vec::new()
    }
}

/// White space between tags.
fn between() -> BoxedStrategy<String> {
    prop_oneof![
        5 => lit(""),
        2 => lit(" "),
        2 => lit("\n"),
        2 => lit("\n    "),
        1 => lit("\t"),
        1 => lit("\r\n  "),
        1 => lit("\n\n"),
        1 => lit("  \n  "),
        1 => lit("\r"),
    ]
    .boxed()
}

/// White space inside a tag, before an attribute (never empty).
fn in_tag() -> BoxedStrategy<String> {
    prop_oneof![
        6 => lit(" "),
        1 => lit("  "),
        1 => lit("\n  "),
        1 => lit("\n"),
        1 => lit("\n        "),
    ]
    .boxed()
}

fn before_close() -> BoxedStrategy<String> {
    prop_oneof![6 => lit(""), 1 => lit(" "), 1 => lit("\n")].boxed()
}

fn name() -> BoxedStrategy<String> {
    "[a-z][a-z0-9._-]{0,3}".boxed()
}

fn attribute_value(dirty: bool) -> BoxedStrategy<String> {
    let mut pieces = vec![
        (4, "[a-z ]{1,4}".boxed()),
        (1, lit("é")),
        (1, lit("日本")),
        (1, lit("😀")),
        (1, lit(">")),
        (1, lit("/")),
        (1, lit("&amp;")),
        (1, lit("&lt;")),
        (1, lit("&#x41;")),
        (1, lit("\n")),
    ];
    pieces.extend(dirty_pieces(dirty));
    (concat(pieces, 4), any::<bool>())
        .prop_map(|(v, double)| {
            if double {
                format!("\"{v}'\"")
            } else {
                format!("'{v}\"'")
            }
        })
        .boxed()
}

fn attributes(dirty: bool) -> BoxedStrategy<Vec<String>> {
    let one = (
        in_tag(),
        "[a-z]{1,2}",
        prop_oneof![4 => lit("="), 1 => lit(" = ")],
        attribute_value(dirty),
    );
    prop::collection::vec(one, 0..3)
        .prop_map(|attributes| {
            attributes
                .into_iter()
                .enumerate()
                .map(|(i, (space, name, eq, value))| format!("{space}{name}{i}{eq}{value}"))
                .collect()
        })
        .boxed()
}

fn cdata() -> BoxedStrategy<String> {
    concat(
        vec![(4, "[a-z <>&]{1,5}".boxed()), (1, lit("\n")), (1, lit("é"))],
        4,
    )
    .prop_map(|s| format!("<![CDATA[{s}]]>"))
    .boxed()
}

/// Text that is not only white space: a word first, then anything,
/// with white space before and after it.
fn text(dirty: bool) -> BoxedStrategy<String> {
    let mut pieces = vec![
        (6, "[a-z ]{1,5}".boxed()),
        (1, lit("é")),
        (1, lit("日本")),
        (1, lit("😀")),
        (1, lit(">")),
        (1, lit("'\"")),
        (1, lit("&amp;")),
        (1, lit("&lt;")),
        (1, lit("&#233;")),
        (1, lit("\n")),
        (1, lit("\n   ")),
        (1, cdata()),
    ];
    pieces.extend(dirty_pieces(dirty));
    let edge = || prop_oneof![4 => lit(""), 1 => lit(" "), 1 => lit("  "), 1 => lit("\n  ")];
    (edge(), "[a-z]{1,4}", concat(pieces, 4), edge())
        .prop_map(|(a, word, rest, b)| format!("{a}{word}{rest}{b}"))
        .boxed()
}

fn comment(dirty: bool) -> BoxedStrategy<String> {
    let mut pieces = vec![
        (4, "[a-z ]{1,5}".boxed()),
        (1, lit("<a>")),
        (1, lit("&")),
        (1, lit("é")),
        (1, lit("\n")),
        (1, lit("\n   ")),
    ];
    pieces.extend(dirty_pieces(dirty));
    concat(pieces, 5)
}

fn pi() -> BoxedStrategy<String> {
    let data = concat(
        vec![
            (4, "[a-z =\">]{1,6}".boxed()),
            (1, lit("\n")),
            (1, lit("é")),
        ],
        3,
    );
    ("p[a-z]{0,3}", data)
        .prop_map(|(target, data)| {
            if data.is_empty() {
                format!("<?{target}?>")
            } else {
                format!("<?{target} {data}?>")
            }
        })
        .boxed()
}

fn misc(dirty: bool) -> BoxedStrategy<Node> {
    prop_oneof![
        comment(dirty).prop_map(Node::Comment),
        pi().prop_map(Node::Pi),
    ]
    .boxed()
}

fn element(dirty: bool) -> BoxedStrategy<Element> {
    let leaf_content = prop_oneof![
        2 => Just(Content::SelfClosing),
        1 => Just(Content::Empty),
        4 => text(dirty).prop_map(Content::Text),
    ];
    let head = (
        name(),
        attributes(dirty),
        before_close(),
        prop::bool::weighted(0.12),
    );
    let leaf = (head.clone(), leaf_content)
        .prop_map(
            |((name, attributes, before_close, preserve), content)| Element {
                name,
                attributes,
                before_close,
                preserve,
                content,
            },
        )
        .boxed();
    leaf.prop_recursive(5, 48, 4, move |inner| {
        let child = prop_oneof![
            5 => inner.clone().prop_map(|e| Node::Element(Box::new(e))),
            1 => misc(dirty),
        ];
        let elements = (prop::collection::vec((between(), child), 1..4), between())
            .prop_map(|(children, last)| Content::Elements(children, last));
        let mixed = (
            text(dirty),
            inner.clone(),
            prop::collection::vec(
                prop_oneof![
                    2 => text(dirty).prop_map(Bit::Text),
                    2 => inner.clone().prop_map(|e| Bit::Node(Node::Element(Box::new(e)))),
                    1 => comment(dirty).prop_map(|c| Bit::Node(Node::Comment(c))),
                ],
                0..3,
            ),
        )
            .prop_map(|(t, e, rest)| {
                let mut bits = vec![Bit::Text(t), Bit::Node(Node::Element(Box::new(e)))];
                bits.extend(rest);
                Content::Mixed(bits)
            });
        let content = prop_oneof![4 => elements, 1 => mixed];
        (head.clone(), content)
            .prop_map(
                |((name, attributes, before_close, preserve), content)| Element {
                    name,
                    attributes,
                    before_close,
                    preserve,
                    content,
                },
            )
            .boxed()
    })
    .boxed()
}

fn declaration() -> BoxedStrategy<Option<&'static str>> {
    prop_oneof![
        2 => Just(None),
        1 => Just(Some("<?xml version=\"1.0\"?>")),
        1 => Just(Some("<?xml version=\"1.0\" encoding=\"UTF-8\"?>")),
        1 => Just(Some("<?xml version='1.0'\n    standalone=\"yes\"?>")),
    ]
    .boxed()
}

/// A DOCTYPE for a root named `root`: `{}` stands for the name.
fn doctype() -> BoxedStrategy<Option<&'static str>> {
    prop_oneof![
        3 => Just(None),
        1 => Just(Some("<!DOCTYPE {}>")),
        1 => Just(Some("<!DOCTYPE {} SYSTEM \"r.dtd\">")),
        1 => Just(Some("<!DOCTYPE {} [<!ELEMENT {} ANY>]>")),
        1 => Just(Some("<!DOCTYPE {} [\n  <!ENTITY e \"a>b\">\n  <!ELEMENT {} ANY>\n]>")),
    ]
    .boxed()
}

fn misc_list(dirty: bool) -> BoxedStrategy<Vec<(String, Node)>> {
    prop::collection::vec((between(), misc(dirty)), 0..2).boxed()
}

/// A well-formed XML document: an optional declaration, comments and
/// processing instructions, an optional DOCTYPE, one root element, and
/// white space between them. With `dirty`, texts, attribute values and
/// comments hold characters the sanitiser replaces.
pub fn xml(dirty: bool) -> BoxedStrategy<Xml> {
    (
        declaration(),
        misc_list(dirty),
        doctype(),
        misc_list(dirty),
        between(),
        element(dirty),
        misc_list(dirty),
        between(),
    )
        .prop_map(
            |(declaration, before, doctype, after_doctype, space, root, after, last)| {
                let mut w = Writer::default();
                if let Some(d) = declaration {
                    w.put(d);
                }
                for (space, node) in &before {
                    w.space(space, false);
                    w.node(node, false);
                }
                if let Some(d) = doctype {
                    w.space("\n", false);
                    w.put(&d.replace("{}", &root.name));
                    for (space, node) in &after_doctype {
                        w.space(space, false);
                        w.node(node, false);
                    }
                }
                w.space(&space, false);
                w.element(&root, false);
                let root_end = w.text.len();
                for (space, node) in &after {
                    w.space(space, false);
                    w.node(node, false);
                }
                w.space(&last, false);
                Xml {
                    text: w.text,
                    droppable: w.droppable,
                    root_end,
                }
            },
        )
        .boxed()
}

// ---------------------------------------------------------------------
// The test's own tokenizer, for generated (well-formed) text.
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tok {
    /// A start tag, `<a …>`.
    Start,
    /// An end tag, `</a>`.
    End,
    /// An empty-element tag, `<a …/>`.
    EmptyElement,
    /// A comment, CDATA section, processing instruction or DOCTYPE.
    Other,
    /// Text between markup.
    Text,
}

/// The tokens of a well-formed text, as ranges.
pub fn xml_tokens(text: &str) -> Vec<(Range<usize>, Tok)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let find = |from: usize, needle: &str| {
        text[from..]
            .find(needle)
            .map_or(text.len(), |k| from + k + needle.len())
    };
    while i < b.len() {
        let start = i;
        if b[i] != b'<' {
            i = text[i..].find('<').map_or(text.len(), |k| i + k);
            out.push((start..i, Tok::Text));
            continue;
        }
        let rest = &text[i..];
        let (end, tok) = if rest.starts_with("<!--") {
            (find(i + 4, "-->"), Tok::Other)
        } else if rest.starts_with("<![CDATA[") {
            (find(i + 9, "]]>"), Tok::Other)
        } else if rest.starts_with("<?") {
            (find(i + 2, "?>"), Tok::Other)
        } else if rest.starts_with("<!") {
            let mut depth = 0usize;
            let mut quote = None;
            let mut k = i + 2;
            while k < b.len() {
                let c = b[k];
                k += 1;
                match quote {
                    Some(q) if c == q => quote = None,
                    Some(_) => {}
                    None => match c {
                        b'"' | b'\'' => quote = Some(c),
                        b'[' => depth += 1,
                        b']' => depth = depth.saturating_sub(1),
                        b'>' if depth == 0 => break,
                        _ => {}
                    },
                }
            }
            (k, Tok::Other)
        } else {
            let mut quote = None;
            let mut k = i + 1;
            while k < b.len() {
                let c = b[k];
                k += 1;
                match quote {
                    Some(q) if c == q => quote = None,
                    Some(_) => {}
                    None if c == b'"' || c == b'\'' => quote = Some(c),
                    None if c == b'>' => break,
                    None => {}
                }
            }
            let tok = if rest.starts_with("</") {
                Tok::End
            } else if b[k - 2] == b'/' {
                Tok::EmptyElement
            } else {
                Tok::Start
            };
            (k, tok)
        };
        i = end;
        out.push((start..end, tok));
    }
    out
}

fn is_space(s: &str) -> bool {
    s.bytes().all(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r'))
}

/// The tokens of `text` as strings, text that is only white space left
/// out.
pub fn significant_tokens(text: &str) -> Vec<String> {
    xml_tokens(text)
        .into_iter()
        .map(|(r, _)| &text[r])
        .filter(|t| !is_space(t))
        .map(str::to_string)
        .collect()
}

/// For every element with content, in the order of their start tags:
/// what is between its start tag and its end tag, and whether that is
/// text kept as written (a text that is not only white space among its
/// children, or `xml:space="preserve"` on it).
pub fn element_insides(text: &str) -> Vec<(String, bool)> {
    let tokens = xml_tokens(text);
    let mut out: Vec<(String, bool)> = Vec::new();
    // Per open element: its index in `out`, where its inside starts,
    // and whether it has text.
    let mut open: Vec<(usize, usize, bool)> = Vec::new();
    for (range, tok) in tokens {
        let token = &text[range.clone()];
        match tok {
            Tok::Start => {
                out.push((String::new(), false));
                open.push((
                    out.len() - 1,
                    range.end,
                    token.contains("xml:space=\"preserve\""),
                ));
            }
            Tok::End => {
                let (index, from, has_text) = open.pop().expect("balanced");
                out[index] = (text[from..range.start].to_string(), has_text);
            }
            Tok::Text => {
                if !is_space(token)
                    && let Some(top) = open.last_mut()
                {
                    top.2 = true;
                }
            }
            Tok::Other if token.starts_with("<![CDATA[") => {
                if let Some(top) = open.last_mut() {
                    top.2 = true;
                }
            }
            Tok::EmptyElement | Tok::Other => {}
        }
    }
    out
}
