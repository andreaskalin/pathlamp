# A place at the top of a rewritten file is lost

As a reader
I want my place kept when text is inserted above it, even at the very top
so that an agent rewriting the file does not throw me to its start.

## Refinement

* **Found 2026-11-14** by Andreas in markdown 5's demo, diagnosed the
  same day. A file starting with the lines `inserted 1` to `inserted
  40` (one paragraph); the reader at its first row; the file rewritten
  with 40 paragraphs `inserted line N` above. The view jumps to the top
  of the new text ("place found by line"). One row lower, the place is
  kept.
* **Cause.** `codeless-nav/src/anchor.rs` `find` (stage 2,
  `by_snippet`) counts the snippet `inserted 1` as a substring, so it
  also matches `inserted 10`..`inserted 19`; ambiguous, it falls
  through; no heading lies before offset 0; the line stage lands on
  line 1. The rule in `plan/markdown/milestone-5-live-documents/re-anchor.md`
  says "the snippet occurs exactly once" and meant a line.
* **Fix.** Stage 2 counts an occurrence only where the snippet is a
  whole trimmed line (from a line start, after leading whitespace, to
  a line end). If it is still ambiguous, the occurrence nearest the
  old offset shifted by the length difference may be taken (the
  story's call; say which in "As built"). re-anchor.md's rule is
  updated to match.
* **Split roles:** none (nav, not layout's source mapping).
  **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] In `crates/codeless-nav/tests/anchor.rs`: old text the lines
      `inserted 1`..`inserted 40` plus a tail; new text 40 paragraphs
      `inserted line N` plus the old text; re-anchoring offset 0
      returns the offset of the line `inserted 1` in the new text, by
      the snippet stage.
- [ ] A snippet that is part of a longer line no longer counts as an
      occurrence (unit and property test).
- [ ] End to end (the reload-in-the-viewer test): the same rewrite with
      the view at the top keeps the top row on `inserted 1 …`.

## Execution notes

* **Crates:** codeless-nav (`anchor.rs`), codeless (a reload test).
* **Depends on:** none.
* **Model:** sonnet.
