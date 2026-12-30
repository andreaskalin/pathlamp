# Markdown track

Turns markdown files into the document model, lays that model out
for a terminal, and makes the result look as good as markless —
spacing, framed code blocks, borderless tables, the whole visual
language the owner singled out as markless's strongest point. It
owns four crates: `pathlamp-markdown` (markdown to model),
`pathlamp-layout` (model to laid-out lines with a position map),
`pathlamp-highlight` (token classes from source text) and
`pathlamp-theme` (classes to abstract styles). This is the first
track that turns pathlamp from a skeleton into something worth
opening: "just navigating text files goes a long way."

The track is built fresh on the crates markless uses (comrak,
syntect), not as a fork of markless itself. markless parses and
wraps in one pass into flat, pre-wrapped lines with no link columns
and no mapping back to the source. That design is why markless
cannot do precise link navigation, character-level selection or
table reflow, and why a request for horizontal table scrolling was
declined as too complex. Here, parsing produces a semantic model
first; layout is a separate, pure function of that model, a width,
options and a glyph set, and it keeps a position map in both
directions between source ranges and screen cells. That one
property — every rendered cell maps back to where it came from — is
what the rest of the track, and later tracks (nav, search, tui),
build on.

Five milestones carry the track from a parser with no visual output
to a live-updating, highlighted, themed document viewer. Milestones
1 and 2 (parse, then layout, which now includes the built-in themes)
are phase 1, alongside core: they are the foundation the terminal
UI's own first milestone draws through. Milestones 3 and 4 (tables,
then highlighting) are phase 3, once the terminal track has style
degradation in place. Milestone 5 (live documents) is phase 4, once
the nav track exists to give re-anchored locations somewhere to
point.

Design stances:

* **Build fresh, borrow the look.** markless is MIT, so its visual
  conventions and selected functions (word wrap, table and
  code-frame rendering, the dark/light foreground adjustment) are
  ported with attribution, each carrying markless's copyright notice
  and an entry in `THIRD-PARTY.md`. Its single-pass, flat-line
  architecture is not ported: it is exactly what blocks link
  navigation and table reflow (`research/markless.md`, sections 3
  and 6).
* **Parse and layout are separate.** The parser knows nothing about
  width; `layout(document, width, options, glyphs) -> Layout` is a
  pure function, and a terminal resize never re-parses the file
  (`docs/architecture.md`, "Layout"; contrast markless's
  `Model::reparse_document` on every resize, `research/markless.md`
  section 3).
* **Every rendered cell maps back to a source range.** `Layout`'s
  `PositionMap` is what markless never built — its
  `RenderedLine.source_range` field exists but is never set
  (`research/markless.md` section 3). Without it, markless's link
  hit-testing re-finds link text by fragile substring search
  (section 4). With it, precise link navigation, character-level
  selection, search highlighting and reload re-anchoring all become
  the same underlying capability.
* **Never discard text.** Long words are broken at the grapheme
  level, wide tables reflow through a shrink/wrap/scroll cascade,
  and wide code blocks wrap or scroll. markless clips wide code (the
  missing right border is its "intended cue") and cuts off wide
  tables outright, and a request to fix the latter with horizontal
  scrolling was declined as too complex (`research/markless.md`
  section 4; `research/web-and-navigator-ux.md` B6).
* **Classes, not colours.** The highlighter emits token classes
  (`token.keyword`, `token.string`, …); themes map classes to
  abstract styles; degradation to what the terminal can actually
  show happens exactly once, in `pathlamp-term`
  (`docs/architecture.md`, "Terminal"). This also keeps the
  highlighter free of markless's global theme and background-mode
  state (`research/markless.md` section 3).
* **comrak as parser.** It gives a CommonMark/GFM AST with source
  positions, which the flat markless model never exposed. It sits
  behind the `pathlamp-markdown` crate boundary and is replaceable.
  Pin the current release, not the 0.31 that markless pins 24 minor
  versions behind (`research/markless.md` section 2; current at
  research time was 0.55.0).
* **syntect with two-face for highlighting.** Pure-Rust
  `default-fancy` avoids the Oniguruma C dependency that would
  complicate static musl builds; two-face adds bat's curated syntax
  set on top of syntect's defaults. It is the same choice bat and
  markless both make (`research/code-intelligence.md` section 1).
  Tree-sitter is deferred to the code track, for structure (outlines,
  definitions), not highlighting.
* **No images, mermaid or math in the first release.** Images render
  as `[image: alt]` with a link, behind an `ImageRenderer` trait for
  later. markless carries typst, resvg and a mermaid renderer as
  unconditional dependencies with no feature gates, adding weight and
  compile time a read-only viewer does not need yet
  (`research/markless.md` section 2; `research/terminal-compatibility.md`
  section 7).

## Milestones

* [x] **Milestone 1 — Parse and outline** ([milestone-1-parse-outline.md](milestone-1-parse-outline.md)) — 27 pts
  Markdown files become documents in the model, with blocks, spans,
  links, GFM extras and a heading outline, reachable from the
  command line.
  Demo: `pathlamp run doc.outline` and `doc.links` on a fixture,
  piped through `jq`.

* [x] **Milestone 2 — Layout** ([milestone-2-layout.md](milestone-2-layout.md)) — 34 pts
  The pure layout engine: headings, lists, quotes, alerts and framed
  code blocks laid out to look like markless, with a two-way
  position map, built-in dark and light themes, and plain-text
  rendering with no terminal UI involved.
  Demo: `pathlamp render` a fixture at several widths and glyph
  sets.

* [x] **Milestone 3 — Tables** ([milestone-3-tables.md](milestone-3-tables.md)) — 18 pts
  Tables that shrink, wrap, scroll or transpose instead of being cut
  off — the fix for one of the owner's main markless complaints.
  Demo: a wide table renders in full at a narrow width and at
  natural width at a wide one.

* [x] **Milestone 4 — Highlighting and themes** ([milestone-4-highlighting-themes.md](milestone-4-highlighting-themes.md)) — 16 pts
  Fenced code blocks highlighted with syntect and two-face,
  extending milestone 2's built-in themes with a token-class
  taxonomy, and coloured rendering that degrades cleanly.
  Demo: `pathlamp render --color=always` piped through `less -R`,
  and the same file with `NO_COLOR=1`.

* [x] **Milestone 5 — Live documents** ([milestone-5-live-documents.md](milestone-5-live-documents.md)) — 56 pts
  Documents that reload on change and keep the reader's place,
  documents from a pipe, large files that open without being read in
  full, and ANSI-coloured input sanitised and parsed into styles.
  Demo: rewrite a file underneath an open view and watch it stay on
  the same section.

* [ ] **Milestone 6 — Diagrams, mathematics and images** ([milestone-6-diagrams-maths-images.md](milestone-6-diagrams-maths-images.md)) — 143 pts
  Phase 6 (0.4): mermaid diagrams as text and markdown as written, then
  TeX formulas, images and diagrams as pictures.
  Demo: a design document in kitty shows its diagram, a formula and a
  picture.

Total: 294 pts across 6 milestones.
