# Rules and frames fit with ambiguous characters taken as wide

As a reader whose terminal draws ambiguous characters two cells wide
I want heading rules and code block frames to stay within the width
so that no line wraps or is cut off.

## Refinement

* **Found 2026-12-22** by table-wide-divider, which fixed the same fault in
  a table's divider (`fill` in `crates/pathlamp-layout/src/table.rs`).
* With `AmbiguousWidth::Wide` and the Unicode or Basic glyphs, `─`, `┌`,
  `┐`, `└`, `┘` and `│` are 2 cells each, but:
  * the heading rule (`lay_out_rule` in `heading.rs`) pushes up to
    `RULE_WIDTH` dashes, at most the width in count, not in cells;
  * the frame round a code block (`code.rs`) builds its borders and sides
    as one glyph per cell.
* No option sets `AmbiguousWidth::Wide` today, so no reader sees it yet.

## Acceptance criteria

- [ ] A property: with ambiguous characters wide, no heading rule and no
      line of a framed code block (numbered or not, also at an odd width)
      is wider than the width, and every line of a frame is as wide as the
      others.
- [ ] Narrow ambiguous width and the Ascii glyphs give what they gave
      before.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). Reuse table.rs's
  `fill` (move it where both can use it).
* **Points:** 2. **Model:** sonnet.
