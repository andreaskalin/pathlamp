# Symbols in prose

As a reader
I want an identifier written in backticks in markdown, or named in a
code comment, to be a working link when it really is a symbol in the
project
so that prose and comments that mention `dispatch` let me jump
straight to it, the same way a path already does.

## Refinement

* This story registers a **link provider** (`docs/architecture.md`,
  "Links come from providers"): `doc.links` collects links from every
  registered provider and does not know where any of them come from.
  This story does not edit `doc.links` itself, and needs no
  coordination with the markdown or navigation tracks, which register
  their own providers the same way.
* The provider's candidate identifiers are inline code in a markdown
  document, or an identifier inside a `token.comment` span of a source
  document; each candidate is looked up against the project symbol
  index (`sym.search`, from `symbol-index`) before it becomes a link.
  An identifier that is not in the index stays plain text; nothing is
  linked speculatively.
* Verified candidates become a `Link` of kind `implicit-symbol`, the
  kind already named in the document model for exactly this case
  (`docs/architecture.md`, Document model: `implicit-path |
  implicit-symbol`) — no new link kind is invented.
* Source, per the research's approach for prose detection: take
  candidates from the document's own inline-code spans (markdown's
  comrak-derived `code` spans) and comment token spans (this track's
  `token.comment`), not from scanning raw text, so surrounding markup
  or string contents are never mistaken for identifiers
  (`docs/research/code-intelligence.md`, section 6).
* An identifier matching more than one project symbol (a common short
  name) links to all of them, the same shape `sym.definition` already
  returns for an ambiguous name — the link's target carries the
  ranked candidate list rather than picking one silently.
* Out of scope: linking bare words with no code markup (a word in
  plain markdown prose, or ordinary source text outside a comment), and
  linking across languages the grammar set does not cover — those
  identifiers are simply not verified, so they stay plain text.

## Acceptance criteria

- [ ] A markdown document containing an inline-code span `` `dispatch` ``
      where `dispatch` is a real project symbol gets a link of kind
      `implicit-symbol` targeting it.
- [ ] The same inline-code span for a name not in the project index
      stays plain text, with no link.
- [ ] A source file's `// calls dispatch()` comment, with `dispatch` a
      real symbol, produces an `implicit-symbol` link on the comment's
      identifier token, not on the whole comment.
- [ ] An identifier matching two definitions produces one link whose
      target carries both candidates, matching what
      `sym.definition name=<that name>` itself returns.
- [ ] `codeless run doc.links path=README.md` (existing command) lists
      the new `implicit-symbol` links alongside any existing
      `implicit-path` and explicit links, with no change to how those
      other kinds are reported.

## Execution notes

* **Crates:** codeless-index, codeless-core.
* **Commands:** doc.links (existing, unchanged; this story registers a
  link provider behind it).
* **Depends on:** symbol-index.
* **Model:** sonnet.
