# A reload of a very long line that changed does not hold the viewer

As a reader of one-line JSON that a program rewrites
I want a reload to take no longer than a frame or say that it works
so that the viewer answers my keys.

## Refinement

* **Found 2026-12-24** by the second review of typed-place-after-resize, release
  builds on a machine with a load of 30. One-line JSON of short records, sorted
  another way: 1 MB 0.4 to 1.0 s (`main` before it 0.01 to 0.04 s); 6.4 MB 3.1 s.
  **With a search typed, 6 MB: 27.8 s, and 21.1 s before it: most is older.**
* Also many places on long lines that were all replaced and share 64 bytes: 300
  places on lines of 16 kB 1.2 s, of 64 kB 3.6 s.
* The hard rule: no command blocks the main loop for longer than a frame.
* Directions: the session, `over_reload`, `took_over_reload` and the view each
  compare the same two lines (share one comparison per reload); a cheap hash for
  the 16-byte seeds (`next` in `crates/pathlamp-nav/src/runs.rs`); a limit on the
  work, after which the place is told by the line alone. Find first where the 21 s
  of the search go.
* **Read 2026-12-30, not measured:** the view makes a comparison of its own (`character` in `crates/pathlamp-tui/src/view.rs`), so in cursor mode, on a line that was changed and moved, it hashes every old line of a file of 100 MB
  (`Index::outside` in `crates/pathlamp-nav/src/lines.rs`) on the main loop: perhaps 0.1 to 0.3 s. One comparison per reload mends that too.
* Also here: a character counts as kept when only its first bytes are the same
  (`🏽` on `👍`; 4 of 17.6 million places).

## Acceptance criteria

- [ ] The 21 s are explained here, and a budget test for a reload with a search
      typed in a line of several MB is red before the correction.
- [ ] Budget tests for a reload in the cursor mode, and for many places.

## Execution notes

* **Crates:** pathlamp-nav, pathlamp-core, pathlamp-tui. **Split roles** (P100).
* **Points:** 5. **Model:** opus.
