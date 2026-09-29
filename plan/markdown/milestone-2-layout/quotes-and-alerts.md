# Quotes and alerts

As a reader
I want block quotes and GitHub-style alerts prefixed and labelled
clearly, including when nested
so that I can tell quoted material and callouts apart from ordinary
prose at a glance.

## Refinement

* A quote's lines are prefixed with a vertical-bar-style hanging
  indent (`│ ` under `unicode`/`basic` glyphs, `| ` under `ascii`),
  reusing the `wrapping` story's prefix mechanism; this shape is a
  new decision for this track, since markless's documented visual
  spec (`research/markless.md` section 5) does not cover quote
  rendering.
* A quote nested inside a quote stacks the prefix once per level
  (`│ │ `), rather than merging into one.
* An alert block renders its kind as a leading label (`Note`,
  `Warning`, `Important`, `Tip`, `Caution`) before its content,
  styled with class `alert.<kind>`; an icon or emoji per kind is out
  of scope for v1, to avoid a glyph-set-dependent branch here.
* Wrapping inside a quote or an alert keeps the prefix on every
  wrapped line, by passing the quote/alert prefix through as the
  `prefix_next` value to the shared wrap function.

## Acceptance criteria

- [ ] A single-level quote's lines are prefixed with `│ ` under
      `unicode` glyphs and `| ` under `ascii`.
- [ ] A quote nested inside a quote stacks the prefix twice (`│ │ `),
      one instance per level.
- [ ] An alert block renders its kind as a label (e.g. `Note`) before
      its content, styled with class `alert.note`.
- [ ] Wrapping inside a quote keeps the `│ ` prefix on every wrapped
      continuation line.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** layout-core, wrapping.
* **Model:** haiku.
