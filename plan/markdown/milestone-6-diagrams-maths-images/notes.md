# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-27, 00:51)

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
  page-down-in-a-large-markdown. Since 2026-12-27 also mermaid-copy.
* **Full builds day and night** for the next few days (Andreas, 2026-12-26: he
  is travelling); still one at a time. Nothing is published, tagged or
  released. No waiting for a demo: they are collected for him.
* **`main` is not pushed** by anyone until the session of release 5 says so
  (2026-12-27, 01:13). Its mutation test stops within some seven
  minutes when the build turn is asked for.
* **In progress: markdown-source-colours** (colours in the view that `=` shows):
  implemented (`ce68f326`), read, and merged into the branch mermaid-source
  (`b59cc4ff`), so that one `ci` covers both. Since 02:30 `red` for its 13:
  all proven.
* **In progress: mermaid-source** (a search opens the drawing its match is in),
  `../pathlamp-wt/mermaid-source`, on top of mermaid-copy. The contract and the
  tests are in (42 red, 5 guards, `5c827497` to `c7bc287b`), read by the
  orchestrator. A block stays open until `search.clear` or another document,
  also over a new search; while a search is in progress what only an earlier
  pattern opened is drawn again. Implemented
  (`35fc8163`), read, `main` merged in; `red` 11 of 11. The opus review: 144,000
  steps equal to `main` but for five defects, two of them to be mended before a
  merge: a clear scrolled the text sideways in any file, and a reload opened the
  diagram the cursor stood on, though no search had led there. All are
  mended (`ac6e03ef`), each with a red test (`925edbf8`, `99bd0c3e`, `84d8177e`,
  `89c88641`, `3b5051be`, `90d08adb`), and read. The second review
  says merge; `red` 17 of 17. Waits for the build turn: `ci` at `b7140952` or
  later for both stories, merge, ticks; the demos are written. Known and small: a
  diagram with an error, mended in the file while a search is on a match in it,
  is drawn over the match; `n` opens it.
* **In progress: formulas-in-the-model**, `../pathlamp-wt/formulas`, from `main`:
  adjusted (5 pts, was 3: a formula that our rule refuses must be read again as
  text). The contract (`9c9ae658`: "Which dollar signs are a formula's") and the
  tests are in, 38 red, `f92fa517` to `6f650c71`. Implemented
  (`b9d25b54`), its 8,398 tests of the crates touched pass; read. The opus review (27 million texts) found five ways in which text is lost or
  replaced, and signs in quotes or brackets taken for formulas: no merge before
  they are mended. The contract is more exact; since 04:16 the test writer extends the
  tests, then the implementer mends, with a safety net: what the second parse
  cannot give back whole is read as text. Accepted: `H$_2$O` and `2$\times$3` hold
  no formula. The review once more, short. Then:
  merge onto mermaid-source's branch or `main`, where `code_line` in the layout's
  `code.rs` meets `fence_of`, and the colours of the source view get `math.inline`
  and `math.block`, with a test (the generator of source_colours_property has no
  dollar sign); `red` (`f92fa517`, `577d5490`, `7c0d6395`, `87217677`, `77d47824`,
  `dd370eef`, `a132c5c7`, `4b5400f0`, `812d6996`, `6f650c71`, `f1435139`, `3ed67458`).
  For the mathematics story: a formula can be empty, and a `$$…$$`
  under a line of text without an empty line between is a span, though it stands
  on lines of its own and should be drawn as a block.
* **Every probe, demo and viewer started by hand has its own `HOME`,
  `XDG_STATE_HOME`, `XDG_CACHE_HOME` and `XDG_CONFIG_HOME`** (2026-12-27): it
  must not write in Andreas's own folders. In each brief from now on. No git blame,
  diff or status is asked for in folders with hostile test files.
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
* **Next stories, in order:** mermaid-source,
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
