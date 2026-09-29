# Text store and positions

As an implementer of a later story
I want a `TextStore` built from raw file bytes, with positions that
convert both ways
so that every later crate can address a place in a file without
re-deriving line and column arithmetic.

## Refinement

* `TextStore::from_bytes(&[u8])` decodes UTF-8 lossily: invalid
  sequences become `U+FFFD`, and the store records where each
  replacement happened (offset and length) so `sanitise` and later
  diagnostics can report it, per the file-handling pitfalls in
  `docs/architecture.md`.
* Line endings: both `\r\n` and lone `\r` are recognised as line
  breaks; the store records which ending each line used, since
  `doc.text` and later editing hand-offs must not silently normalise
  a file's line endings.
* A line index gives byte offsets of every line start, built once at
  construction, so offset ↔ line/col conversion in both directions is
  at worst a binary search, not a linear scan.
* `Pos { offset, line, col }` and `Range { start: Pos, end: Pos }`
  (end exclusive), matching the Positions table in
  `docs/architecture.md`. `col` is counted in Unicode scalar values,
  not bytes and not display width (that is `width-and-tabs`'s job).
* Conversion functions: `offset_to_pos` and `pos_to_offset` (accepting
  either an `offset` or a `line`/`col` pair as input), both defined in
  terms of the line index.
* `codeless-text` does no I/O: `TextStore` is built from bytes the
  caller already read. Reading a file from disk belongs to a later
  crate.
* Property test: for arbitrary valid input, `offset_to_pos` followed
  by `pos_to_offset` is the identity for every valid offset,
  including offset 0 and the end-of-file offset.

## Acceptance criteria

- [ ] `TextStore::from_bytes` on valid UTF-8 with CRLF line endings
      reports the correct line count and per-line ending kind.
- [ ] `TextStore::from_bytes` on invalid UTF-8 (from the milestone-0
      fixture corpus) does not panic, and reports at least one
      replacement location matching where the invalid bytes were.
- [ ] `offset_to_pos` on a multi-line fixture returns 1-based `line`
      and `col` matching a hand-checked table for at least five
      offsets, including a line start and a line end.
- [ ] `pos_to_offset` given only `line`/`col` (no `offset`) returns
      the same offset `offset_to_pos` produced for that position.
- [ ] Property test: for arbitrary byte input (via `proptest`),
      `pos_to_offset(offset_to_pos(o)) == o` for every valid offset
      `o` in the decoded text.
- [ ] A lone `\r` (no following `\n`) is treated as a line break,
      verified on a dedicated fixture.

## Execution notes

* **Crates:** codeless-text.
* **Commands:** none.
* **Depends on:** core/milestone-0.
* **Model:** sonnet.
