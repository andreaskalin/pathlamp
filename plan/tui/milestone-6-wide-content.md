# Milestone 6 — Wide content

Goal: nothing is cut off. A table wider than the terminal, or a code
line longer than it, can still be read in full — the complaint Andreas
raised about markless, where a request for horizontal scrolling was
declined as too complex (`research/markless.md`, section 4, issue
#54).

`markdown/milestone-3` does the layout work: the natural-width →
shrink-and-wrap → horizontal-scroll → record-view cascade, and the
frozen-region metadata that goes with it. This milestone is the
client side of that cascade — scrolling sideways, switching to the
record view, and the line-number gutter that sits outside the text
either way.

Phase: 3
Depends on: tui/milestone-1, markdown/milestone-3.

Demo: open a document with a table wider than the terminal; scroll it
sideways with the header and first column fixed; switch to the record
view for one row.

## Design notes (apply to all stories)

* **Three new view commands**: `view.hscroll` (scroll sideways),
  `view.wrap` (choose wrap or scroll for the content under the
  cursor), `view.record` (toggle the transposed record view for the
  row under the cursor).
* **Line numbers are a gutter, outside the text**, for source files
  always and for fenced code blocks when turned on
  (`docs/architecture.md`, "Document model" and the track's milestone
  4 `option-toggles` story, which introduces the underlying toggle
  mechanism this milestone's `line-numbers` story extends to code
  blocks and ties to horizontal scroll). A gutter has no source range,
  so it is excluded from selection and yank by the same position-map
  property milestone 5 relies on — this milestone only needs to draw
  it consistently on the frozen side of a horizontally scrolled view.
* **Horizontal scroll keeps the header and first column fixed**, per
  `markdown/milestone-3`'s frozen-region metadata — the client draws
  those regions every frame regardless of the current horizontal
  offset, rather than scrolling the whole line uniformly.
* **Never discard cell text.** Whatever `codeless-layout` decided —
  shrink-and-wrap, scroll, or record view — the reader can always
  reach the full text of every cell; this milestone's job is to make
  each of the cascade's stages reachable and legible, not to pick
  which stage applies (`research/web-and-navigator-ux.md`, B6: "Never
  silently discard cell text").

## Stories

* [x] [Horizontal scrolling](milestone-6-wide-content/horizontal-scroll.md) — 3 pts
* [x] [Record view](milestone-6-wide-content/record-view-ui.md) — 2 pts
* [x] [Wrap or scroll](milestone-6-wide-content/wrap-toggle.md) — 2 pts
* [x] [Line numbers](milestone-6-wide-content/line-numbers.md) — 3 pts

Total: 10 pts
