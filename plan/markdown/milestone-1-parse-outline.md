# Milestone 1 — Parse and outline

Goal: markdown files become documents in the model — blocks and
spans with stable ids and source ranges, links and images resolved,
GFM extras captured, and a heading outline — all reachable from the
command line before any of it has a terminal UI. This is the
foundation every later story in this track, and the nav and search
tracks, read through.

Phase: 1
Depends on: core/milestone-1.

Demo:
```
pathlamp run doc.outline path=idea-review.md | jq -r '.headings[] | "\(.level) \(.slug)"'
pathlamp run doc.links path=idea-review.md | jq -r '.links[] | "\(.id) \(.kind) \(.target)"'
```

## Design notes (apply to all stories)

* Use the current comrak release, not the 0.31 that markless pins
  (24 minor versions behind at the time of the research pass, which
  put current comrak at 0.55.0).
* Every block and span carries its source range. Verify ranges
  against the input: the text at a span's source range must be the
  span's source text. This is the property markless never gave
  itself, and it is what later stories (layout's position map, link
  hit-testing, re-anchoring) build on.
* The parser never panics, whatever the input. Hostile and malformed
  fixtures — deeply nested structures, invalid UTF-8, huge single
  lines, empty files — are part of every story's test suite in this
  milestone.
* Slugs follow GitHub's algorithm, including the numeric suffix for
  duplicate headings, so that links written for GitHub work
  unchanged here.
* Raw HTML in markdown is kept as an `html` block or span and shown
  as literal text. It is never interpreted or executed.

## Stories

* [x] [Block structure](milestone-1-parse-outline/blocks.md) — 5 pts
* [x] [Inline spans](milestone-1-parse-outline/inlines.md) — 5 pts
* [x] [Links](milestone-1-parse-outline/links.md) — 3 pts
* [x] [GitHub-flavoured extras](milestone-1-parse-outline/gfm-extras.md) — 3 pts
* [x] [Outline](milestone-1-parse-outline/outline.md) — 2 pts
* [x] [Parsing on command](milestone-1-parse-outline/parse-command.md) — 3 pts
* [x] [An HTML block in a list does not overlap what follows](milestone-1-parse-outline/html-block-overlap.md) — 2 pts (bug, 2026-10-10)
* [x] [A lone `>` on a lazy quote line keeps its text](milestone-1-parse-outline/lazy-quote-empty-span.md) — 1 pt (bug, 2026-10-10)
* [x] [Emphasis and links after a tab list indent have their own bytes](milestone-1-parse-outline/tab-shift-spans.md) — 3 pts (bug, 2026-10-10)

Total: 27 pts
