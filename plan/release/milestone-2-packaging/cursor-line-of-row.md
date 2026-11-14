# The status line names the line the reader went to

As a reader
I want `nav.goto line=20` to show line 20 in the status line
so that the number I see is the number I asked for.

## Refinement

* **Found 2026-11-14** by Andreas in ext 2's demo, diagnosed the same
  day. On README.md `nav.goto line=20` shows `19/43`: lines 19 to 22
  are one reflowed paragraph, the cursor's row holds the end of line 19
  and the start of line 20, and a row reports the first source line it
  holds (`cursor_source_line`, `codeless-tui/src/view.rs`; the status
  line in `status.rs`; `view.info`'s `cursor`).
* **Fix.** The view keeps the source offset the cursor was placed at
  (a goto's offset, a search match, the column cursor's character) and
  reports that offset's line while it lies inside the cursor's row; a
  motion that moves the row drops it, and the row's first line is
  reported as now. `view.info`'s description is updated in the command
  (the reference is generated).
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] On README.md, `nav.goto line=20` then `view.info` reports
      `cursor` 20 and the status line shows `20/…`.
- [ ] A row reached by scrolling reports its first line, as now.

## Execution notes

* **Crates:** codeless-tui (`view.rs`, `status.rs`, `motion.rs` only if
  needed: coordinate with scroll-skips-rows, which edits `motion.rs`).
* **Depends on:** scroll-skips-rows if both touch `motion.rs`.
* **Model:** sonnet.
