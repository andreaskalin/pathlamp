# Milestone 2 — Layout

Goal: the pure layout engine, producing lines that look like
markless — heading prefixes and spacing, framed code blocks,
borderless tables, hanging indents — with a position map in both
directions, the built-in themes those lines are drawn through, and a
way to see the result without a terminal UI running at all. Themes
ship here, not alongside highlighting in milestone 4, because the
terminal UI's own first, phase-1 milestone draws documents through a
theme from the start.

Phase: 1
Depends on: markdown/milestone-1.

Demo:
```
codeless render idea-review.md --width 80
codeless render idea-review.md --width 40 --glyphs ascii
```

## Design notes (apply to all stories)

* The visual specification is `research/markless.md` section 5:
  heading prefixes kept, two blank lines above a heading and one
  below, framed code blocks with a language label, borderless
  tables, hanging indents for lists and quotes.
* `layout(document, width, options, glyphs) -> Layout` with
  `Layout { lines, map }`. Pure: no terminal, no colour resolution,
  no I/O.
* Layout is incremental by block, so a resize can lay out the
  visible blocks first instead of the whole document.
* Glyph sets `unicode`, `basic` and `ascii` are a parameter. Every
  box-drawing shape used has an ASCII equivalent.
* Functions ported from markless carry its MIT copyright notice in a
  comment at the top of the function and an entry in
  `THIRD-PARTY.md`.
* markless's 113 parser tests are a behavioural reference. Port the
  cases as fixtures, not the code structure.
* The `themes` story ships the `codeless-theme` crate's built-in
  themes for element classes only (`heading.1`, `code.block`,
  `link`, …). Token classes (`token.keyword`, …) do not exist yet;
  the `highlighter-trait` story, in milestone 4, defines that
  taxonomy and extends these same built-in themes with it.

## Stories

* [x] [Layout core and position map](milestone-2-layout/layout-core.md) — 5 pts
* [x] [Wrapping](milestone-2-layout/wrapping.md) — 5 pts
* [x] [Headings, rules and spacing](milestone-2-layout/headings-and-spacing.md) — 2 pts
* [x] [Lists](milestone-2-layout/lists.md) — 3 pts
* [x] [Quotes and alerts](milestone-2-layout/quotes-and-alerts.md) — 2 pts
* [x] [Code block frames](milestone-2-layout/code-frames.md) — 3 pts
* [x] [Themes](milestone-2-layout/themes.md) — 5 pts
* [x] [Plain rendering](milestone-2-layout/render-plain.md) — 3 pts
* [x] [A wrapped spacing mark maps to its source](milestone-2-layout/unmapped-mark.md) — 2 pts (bug, 2026-10-07)
* [x] [A control character in a nested list item maps to its source](milestone-2-layout/list-escape-unmapped.md) — 2 pts (bug, 2026-10-10)
* [x] [A link looks like a link whatever is inside it](milestone-2-layout/link-in-emphasis.md) — 2 pts (bug, 2026-10-11)

Total: 34 pts
