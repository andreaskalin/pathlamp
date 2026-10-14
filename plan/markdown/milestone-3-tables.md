# Milestone 3 — Tables

Goal: tables that adjust instead of being cut off. This is one of
the owner's main complaints about markless, where a request for
horizontal scrolling was declined as too complex. codeless answers
it with a cascade: natural width, then proportional shrink with
wrapped cells, then horizontal scroll with a frozen header and first
column, then a transposed record view — never silently dropping a
cell's text.

Phase: 3
Depends on: markdown/milestone-2.

Demo: `codeless render fixtures/wide-table.md --width 60` shows
every cell's text; the same file at width 200 shows natural widths.

## Design notes (apply to all stories)

* The cascade: (1) natural widths if they fit; (2) proportional
  shrink with wrapped cells, with a floor per column of about 8
  cells or the longest unbreakable token, capped; (3) if the floor
  is violated or rows become very tall, horizontal scroll with the
  header and first column frozen; (4) a record view that shows one
  row transposed.
* termimad's `TblFit` (MIT) is the best existing algorithm to study
  for the shrink stage. A known failure to avoid: a short column
  collapsing to zero beside a sibling column's long unbreakable
  token (glow issue 941).
* Layout decides which cascade stage applies and records it in its
  result, so a client can show which stage was used and offer the
  alternatives.
* Horizontal scrolling is a property of the view, not of layout.
  Layout produces wide lines plus metadata about the frozen regions;
  the scrolling interaction itself belongs to a later track.

## Stories

* [x] [Tables at natural width](milestone-3-tables/table-natural.md) — 3 pts
* [x] [Shrink and wrap](milestone-3-tables/table-shrink-wrap.md) — 5 pts
* [x] [Over-wide tables](milestone-3-tables/table-scroll.md) — 5 pts
* [x] [Record view](milestone-3-tables/table-record-view.md) — 3 pts
* [ ] [A table cell is as wide as its graphemes](milestone-3-tables/cell-width-by-grapheme.md) — 2 pts (found 2026-10-14)

Total: 18 pts
