# A long line full of markup opens in time in proportion to its length

As a reader of files I did not write
I want one very long line of markdown not to freeze the viewer
so that no file can hang it.

## Refinement

* **Found 2026-12-23** by the second implementer of align-older-losses; older.
* Parsing the inline markup of one line costs the square of its length:
  a line of 100 kB dense with markup takes 0.5 s in release, and 8 s in a
  table cell. Text without markup is not affected. Which step it is was not
  looked into: a place is probably turned into an offset by walking the line
  from its start for every node (`offsets`, `unescape_pipes`, `line_shifts`
  and `anchor_literal` in `crates/pathlamp-markdown/src/inlines.rs`).
* Against the rule that no command blocks the main loop, and a file anyone
  can send: **do it early**.

## Acceptance criteria

- [ ] What costs the time is recorded here, for a paragraph and a cell.
- [ ] Twice the length takes about twice the time, from 100 kB to 1 MB, for
      emphasis, links, code spans, images with markup in the alt text, and
      escaped pipes, in a paragraph and in a table cell (a budget with a wide
      margin, as the other cost tests have).
- [ ] The spans and their places are the same as before (property against
      the old way, kept in the tests or in a probe).

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
