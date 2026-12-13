# Rendering to HTML

As a reader
I want a document rendered as real HTML, not a repainted character
grid
so that I get proportional text, real tables and working accessibility
in the browser, the way research section A1 says a terminal-in-a-
browser cannot deliver.

## Refinement

* Server-side rendering: given an open document (blocks and spans from
  `docs/architecture.md`'s document model), produce HTML with classed
  spans — `<span class="token.keyword">`, `<span class="heading.1">`
  — reusing the theme-class names `pathlamp-theme` already assigns.
  This story owns no new class names; it maps existing ones to markup.
* A code block becomes a `<pre>` with one `<span>` per token, matching
  `pathlamp-highlight`'s output. A table block becomes a real
  `<table>`; the wide-table cascade in `docs/architecture.md`
  (proportional shrink, horizontal scroll, record view) does not
  apply — an HTML table with `overflow-x: auto` is enough, since the
  browser already gives natural column widths for free.
* Links (`Link.kind`: explicit, reference, autolink, footnote, anchor,
  implicit-path, implicit-symbol) render as `<a>` elements; following
  one is a client-side request that calls `nav.follow` over the socket
  and re-renders, not a normal browser navigation — the document's own
  navigation state stays authoritative in the core.
* CSS ships as one small, static stylesheet mapping theme classes to
  colours; it does not reimplement `pathlamp-theme`'s degradation
  logic, a terminal-capability concern that does not apply to a
  browser.
* A small amount of vanilla JavaScript wires clicks and the initial
  page load; this story adds no client-side application framework,
  per the track's "rendered on the server" design stance.
* Out of scope: keyboard handling (`web-keys`) and side panes
  (`web-panes`) — this story renders the main document view only.

## Acceptance criteria

- [ ] Rendering a fixture markdown document with a heading, a
      paragraph, a code block and a table produces HTML containing a
      heading element, a `<table>`, and a `<pre>` with per-token
      `<span>` classes matching the document's token classes.
- [ ] A fixture Rust source file rendered to HTML carries the same
      `token.keyword` (and similar) classes on the same words as the
      terminal renderer's output for the same file.
- [ ] Every link in a fixture document's model appears as an `<a>` in
      the rendered HTML, addressable by the link's stable id.
- [ ] A fixture table wider than a typical viewport renders as one
      `<table>` with no cell text discarded, not a shrunk or
      record-view layout.
- [ ] The rendered response still carries the Content-Security-Policy
      header the `web-security` story requires.

## Execution notes

* **Crates:** pathlamp-web, pathlamp-model, pathlamp-theme.
* **Commands:** none (consumes `doc.*` commands over the socket).
* **Depends on:** web-server, web-security.
* **Model:** sonnet.
