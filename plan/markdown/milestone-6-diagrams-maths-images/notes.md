# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-27, 00:50)

* **Three sessions work at the same time.** One orchestrates pathlamp and
  collects questions for Andreas ("Pathlamp session orchestration"). One runs the bug queue of 0.3
  (release 5, term 6) and owns `HANDOFF.md`, `plan/journal.md` and the
  pushes to GitHub. The other, this one, does 0.4. They agree by message:
  **one full build at a time** (`xtask ci`, `red`), none with less than
  120 GB free, and whoever edits `plan/README.md` says so first.
* **Done:** drawing-study, diagram-text-crate (the crate `pathlamp-draw`),
  picture-capability, picture-output (not called by the viewer yet),
  mermaid-diagrams; and since 23:40, merged together as `0efed90e` after one
  full `ci`: markdown-as-written (`=`), format-choice-kept and diagram-arrows.
  Their reviews left two stories in release 5: switch-keeps-the-screen and
  page-down-in-a-large-markdown.
* **Full builds day and night** for the next few days (Andreas, 2026-12-26: he
  is travelling); still one at a time. Nothing is published, tagged or
  released. No waiting for a demo: they are collected for him.
* **In progress: mermaid-copy** (copying a drawing copies its source), branch of
  that name in `../pathlamp-wt/mermaid-copy`, on top of format-choice-kept. The
  contract and the tests are in (27 red, 5 guards, `246d4116` to `c88ae3ab`),
  read by the orchestrator. By characters a drawing is its block, by lines it
  is whole lines of the file, the prefix of a quote or a list included.
  Implemented (`e42d897b`) and read; `red` 7 of 7. The `ci` at `82b4917a`
  (00:30) failed on one test only, the length of rustfmt's command line on
  Windows: pathlamp-tui has too many test files. So **fmt-in-parts** (release
  5, 1 pt) goes first, in `../pathlamp-wt/fmt-in-parts`: the red commit
  `c53bde4f` is the orchestrator's, a sonnet agent implements. Then `main` into
  mermaid-copy, `ci` for both, merge, ticks, the demo.
* **In progress: mermaid-source** (a search opens the drawing its match is in),
  `../pathlamp-wt/mermaid-source`, on top of mermaid-copy. The contract and the
  tests are in (42 red, 5 guards, `5c827497` to `c7bc287b`), read by the
  orchestrator. A block stays open until `search.clear` or another document,
  also over a new search; while a search is in progress what only an earlier
  pattern opened is drawn again. Since 00:50 an opus implementer. Then an opus
  review.
* **Next is adjusted:** markdown-source-colours, colours from the parsed
  document and no job; its contract needs one sentence in the architecture.
* **How a story goes here:** briefs are kept outside git with the other
  working files; each names the exact cargo prefix, what is not allowed and
  what to report. The `red` helper takes one range: run it once for each commit
  (`c^..c`) when `main` is merged into the branch.
* **One at a time over both sessions** (agreed 2026-12-26, 19:45): a full
  `ci` or a series of red checks, never two beside each other. At a load of
  100 on 30 CPUs timing tests fail and each check takes five times as long.
  A turn is asked for by message, and handed on by message.
* **The mermaid demo is approved** (Andreas, 2026-12-26) in the dark theme. Two
  demos wait for him: the larger arrows with the light theme, and `=`.
* **Stress, soak and mutants are allowed while Andreas is away** (2026-12-26),
  with a time limit, one heavy job at a time over both sessions. The mutants of
  this milestone's code are due when the milestone ends.
* **What the reviews of today taught:** no merge while a review runs
  (picture-capability brought four defects to `main`); a mend of a wait or a
  lock is reviewed once more; pathlamp-core and pathlamp-tui are tested with
  both `-p` in one command, or tests are missed (`tree-sitter`).
* **Disk:** a red run over the viewer took 170 GB in the usual way, and 47
  GB for seven commits without debug information and incremental builds
  (`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
  CARGO_INCREMENTAL=0`).
* **Next stories, in order:** mermaid-copy, mermaid-source,
  markdown-source-colours, then the pictures and formulas. The other parts of
  0.4 are core 6 (the technical debt, not later than 0.4), tui 10 and tui 13.

## Decided by Andreas

P118 (what 0.4 has), P120 (young libraries, the font licence, Rust 1.92,
`=`) and P122 (the choice made with `=` is kept for the file) in
`docs/decisions.md`. How the web client fits the web shell, if at all, is
open on purpose.

## Waits for Andreas

* The first publish of `pathlamp-draw` by hand, before the first release
  that has it (`docs/releasing.md`). A patch of 0.2 before that is cut from
  the tag `v0.2.0`.
* In picture-output: a look at pictures in his own kitty and zellij.

## Kept from the study

`/var/tmp/pathlamp-drawing-study` has the throwaway programs and the
screenshots (235 MB). It may be deleted when the pictures are done.
