# Headings, rules and spacing

As a reader
I want headings, rules and their surrounding spacing to look like
markless
so that the document reads with the same clear visual rhythm the
owner already likes.

## Refinement

* Port markless's heading treatment: the literal `#` prefix is kept
  (`## Title` stays `## Title`), two blank lines above a heading and
  one below, with the MIT attribution comment and a `THIRD-PARTY.md`
  entry, as with the other ported layout pieces.
* A heading line's class is `heading.N` only — this story does not
  hardcode markless's per-level colours; classes carry no colour
  themselves, per the track's "classes, not colours" stance, so the
  `themes` story is what chooses the actual colour.
* A horizontal rule renders as a short rule run: `─────` under the
  `unicode` and `basic` glyph sets, `-----` under `ascii`.
* Spacing rules are suppressed at the edges of the document: a
  heading that opens the document gets no blank lines above it, and
  no trailing blank line is added after the last block.

## Acceptance criteria

- [ ] A level-2 heading renders with its literal `## ` prefix
      retained, styled with class `heading.2`.
- [ ] Two blank lines appear above a heading that is not the
      document's first block, and one blank line appears below it.
- [ ] A heading as the very first block in the document has no blank
      lines above it.
- [ ] A horizontal rule renders as `─────` under `unicode`/`basic`
      glyphs and as `-----` under `ascii`.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** layout-core, wrapping.
* **Model:** haiku.
