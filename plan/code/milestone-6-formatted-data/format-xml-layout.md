# XML formatted, with every line mapped to the file

## Refinement

As a reader of XML written on one line
I want it indented, one element per line
so that I can read its structure.

* The draft of 2026-12-13: as format-json-layout, for XML; text
  content kept as it is; mixed content and `xml:space="preserve"`
  never reflowed; comments, CDATA and processing instructions shown
  as written; a pure-Rust tokenizer, a dependency or our own, "decided
  at adjustment".

## Adjusted (2026-12-14, against the code)

* **What exists by the time this story starts.** The rows
  (`pathlamp_data::Row`, `Piece`), the plan and the layout of rows
  (format-json-plan, format-json-layout). XML is a second producer of
  rows in `pathlamp-data`: `Kind::Xml`, `src/xml.rs`. If the rows are
  enough, **the layout is not changed**; the split roles are kept
  because XML brings what JSON never has: tokens that span source
  lines, and text shown exactly as written.
* **The tokenizer** (question 5 in [notes.md](notes.md): written
  here; no XML parser is in `Cargo.lock` today). Tokens: the XML
  declaration and processing instructions (`<?…?>`), `<!DOCTYPE …>`
  with its bracketed internal subset, comments, CDATA sections, start
  tags, end tags and empty-element tags with their attributes (a `>`
  inside a quoted attribute value does not end the tag), and text. No
  recursion; entities are not resolved; no DTD is read. **Valid**
  means: the tokens are well formed, tags balance with matching
  names, and there is one root element. Anything else is `Stopped`
  with an offset and a message in our own words.
* **The rules of a row.**
  * An element whose content is only elements (and white space) puts
    each child on its own row, one level deeper; its end tag is a row
    at its own depth.
  * An element whose content is only text (`<a>text</a>`) is one row
    when it is on one source line.
  * **Mixed content** (text that is not white space beside child
    elements) and everything inside `xml:space="preserve"`: the
    element is shown as written from its start tag to its end tag,
    white space included, never split.
  * Comments, CDATA sections, processing instructions and the DOCTYPE
    are shown as written; attributes stay with their tag.
  * **A row never spans two source lines** (the rule of the plan). A
    token or a kept-as-written element that spans lines gives one row
    per source line: the first at the element's depth, the following
    ones as written, leading white space included and no indent
    added. So the plan's per-line start state is more than a depth
    for XML: it also says "inside a token or a kept element" (extend
    the plan's private per-line data; `Plan::rows` keeps its
    signature).
  * `Class` gains what XML needs (`Tag`, `Attribute`, `Comment`,
    `Text`); the layout maps them to the `token.*` classes the
    highlighter gives XML on a short line (`token.attribute`,
    `token.string` for values, `token.comment`; check with a test),
    as format-json-layout did for JSON. That mapping table is the one
    edit in `crates/pathlamp-layout/src/format.rs` this story may
    need; if it needs more there, it says so before doing it.
  * White space between a start tag and its text is part of the text
    in XML. In an element with only text, the text is shown as
    written, leading and trailing white space included.
* **`Kind::of`** gains XML: the language `xml`; the extensions
  `.svg`, `.xsd`, `.xsl`, `.xslt`, `.plist`, `.rss`, `.atom`; with no
  language, a first character `<`. Never `.html` (question 6).
* **Files touched:** `crates/pathlamp-data/src/xml.rs` (new),
  `lib.rs`, `kind.rs`, `plan.rs` (the per-line state);
  `crates/pathlamp-data/tests/xml.rs`, `xml_props.rs` (new);
  `crates/pathlamp-layout/tests/format_xml.rs` (new: the mapping
  properties of format-json-layout over generated XML);
  `crates/pathlamp-layout/src/format.rs` (the class table only);
  `crates/pathlamp-tui/tests/format_xml.rs` (new: the two tests
  through `view.format`). The tests write their XML themselves: no
  file under `fixtures/`, whose `MANIFEST.md` format-auto edits in the
  same wave.
* **Split roles: yes** (layout's source mapping). The first agent
  writes the red tests in `pathlamp-data` and `pathlamp-layout`; the
  second implements.
* **If it grows past 8 points** (the tokenizer is the risk): stop;
  the fallback is the crate `xmlparser` (question 5), which is the
  orchestrator's to add (`cargo deny check`, `THIRD-PARTY.md`).

## Acceptance criteria

- [ ] One-line XML lays out with one element per row, indented two
      spaces per depth; a snapshot at width 80, and one of the screen
      after `view.format` on a one-line `.xml` file.
- [ ] **Every row maps to the part of the file it shows** (property
      test over generated well-formed XML, red first): each cell with
      a source shows the character at that offset, the indent maps to
      nothing, every byte that is not white space between tags is
      shown exactly once and in source order.
- [ ] **Formatting changes no content** (property test): the tokens
      of the formatted text, read again by the tokenizer, are the
      tokens of the source, and the text of every element with text
      is byte for byte the same.
- [ ] Mixed content, an `xml:space="preserve"` subtree, a comment, a
      CDATA section and a processing instruction are shown as
      written; a comment over three source lines is three rows.
- [ ] Invalid XML (an unclosed tag, mismatched names, two roots, text
      cut in the middle of a tag) gives `Stopped` with an offset
      inside the text; the view then shows the original and the
      message (one test through `view.format`).
- [ ] A document of 100 000 nested elements gets a plan without a
      stack overflow.
- [ ] `Kind::of` names XML by language, by the listed extensions and
      by a first `<`; an `.html` file is not data.

## Execution notes

* **Depends on:** format-json-layout; view-format-command (the tests
  through `view.format`).
* **Points:** 6.
* **Split roles:** yes (layout's source mapping).
* **Model:** opus.
