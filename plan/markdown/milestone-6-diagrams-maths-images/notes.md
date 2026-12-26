# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-26, evening)

* **Two sessions work at the same time.** One runs the bug queue of 0.3
  (release 5, term 6) and owns `HANDOFF.md`, `plan/journal.md` and the
  pushes to GitHub. The other, this one, does 0.4. They agree by message:
  **one full build at a time** (`xtask ci`, `red`), none with less than
  120 GB free, and whoever edits `plan/README.md` says so first.
* **Done:** drawing-study, diagram-text-crate (the crate `pathlamp-draw`).
* **In progress: mermaid-diagrams**, branch of that name in
  `../pathlamp-wt/mermaid`. The contract is written (`doc.draw`,
  `LayoutOptions::drawings`, the option `view.draw`, four classes). The
  test writer is at work.
* **Then, for that story:** read the tests; `cargo xtask red` over its red
  commits (ask for the slot); merge `main` in, which must have
  table-padding-cost; the implementer (opus), who may not change the
  tests; read the diff; an opus review **before** the merge, with random
  sequences compared with `main`, as for every change to the view; `ci`;
  merge; a demo file for Andreas.
* `crates/pathlamp-tui/src/reload.rs` belongs to callers-list-fills-itself
  (the other session) until that is merged: ask before touching it.
* **Next stories, in order:** markdown-as-written (`=`), mermaid-source,
  then the pictures. The other parts of 0.4 are core 6 (the technical
  debt, not later than 0.4), tui 10 and tui 13.

## Decided by Andreas

P118 (what 0.4 has) and P120 (young libraries, the font licence, Rust
1.92, `=`) in `docs/decisions.md`. How the web client fits the web shell,
if at all, is open on purpose.

## Waits for Andreas

* The first publish of `pathlamp-draw` by hand, before the first release
  that has it (`docs/releasing.md`). A patch of 0.2 before that is cut from
  the tag `v0.2.0`.
* In picture-output: a look at pictures in his own kitty and zellij.

## Kept from the study

`/var/tmp/pathlamp-drawing-study` has the throwaway programs and the
screenshots (235 MB). It may be deleted when the pictures are done.
