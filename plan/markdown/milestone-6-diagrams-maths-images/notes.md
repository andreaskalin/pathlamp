# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-26, 21:05)

* **Three sessions work at the same time.** One orchestrates pathlamp and
  collects questions for Andreas ("Pathlamp session orchestration"). One runs the bug queue of 0.3
  (release 5, term 6) and owns `HANDOFF.md`, `plan/journal.md` and the
  pushes to GitHub. The other, this one, does 0.4. They agree by message:
  **one full build at a time** (`xtask ci`, `red`), none with less than
  120 GB free, and whoever edits `plan/README.md` says so first.
* **Done:** drawing-study, diagram-text-crate (the crate `pathlamp-draw`),
  picture-capability, picture-output (not called by the viewer yet),
  mermaid-diagrams.
* **Full builds day and night** for the next few days (Andreas, 2026-12-26: he
  is travelling); still one at a time. Nothing is published, tagged
  or released. No waiting for a demo: they are collected for him.
* **In progress: markdown-as-written** (`=`), branch of that name. The
  contract (`9ee4c14b`) and the tests are in: 12 `red:` commits, `d704ff34` to
  `3bac19d2`, read by the orchestrator.
  * **Implemented** (21:00): the acceptance tests are green and untouched, the
    diff is read, `main` is merged in. One old test (`document_view.rs`) got the
    `format` the contract gives `view.info`; the budget test got a new viewer
    for each round, as only the first switch makes the second document.
  * **`red`: 12 of 12** acceptance commits proven. The build turn is with the
    session of release 5 (18 red checks and a `ci` of send-key, about two
    hours); it says by message when it is over.
  * **Reviewed** (21:55, opus): 250 walks of 20,000 steps equal to `main` where
    nobody asks for the source; 260 walks with 2,334 switches without a wrong
    row or a panic. Three defects: (1) found links make the whole second
    document again on the loop's thread, 54 ms at 1 MB; (2) the screen creeps
    up at each `=` `=` in a long paragraph; (3) `nav.back` brings the sideways
    scroll of the other view, for JSON too.
  * **Mended** (23:05), each with a red test first (`226d1c66`, `8f976d84`,
    `51bbb469`, `4efcf1f4`, `e77ccf0e`): found links are put on the lines that
    are there, 17 ms at 1 MB and about 120 ms at 10 MB; `=` `=` gives back the
    screen that was left; the sideways scroll is of its own view.
  * **Known and accepted:** at 10 MB found links and the first switch take
    longer than a frame; `=` `=` on JSON may still creep.
  * **Measured** (release build): the first switch takes 3 to 20 ms at 1 MB and
    130 to 430 ms at 10 MB, later ones 1 to 40 ms.
* **In progress: format-choice-kept** (JSON and XML keep the choice made with
  `=`), branch of that name in `../pathlamp-wt/choice-kept`, on top of
  markdown-as-written. The contract (`c2d91177`) and the tests are in, 34 red
  and 4 guards (`6e29e14c`, `6fe3844b`, `c9a602f2`, `ea792f3f`), read by the
  orchestrator. Implemented (22:00): one memory of the choice for markdown and
  data; the diff is read. Two faults beside it are mended, each with a red test
  (`cb589576`, `f17ae659`): a "not formatted" message that stayed over the next
  document, and a choice lost when a file was empty for a while.
* **One review and one `ci` for the three:** markdown-as-written,
  format-choice-kept and diagram-arrows are together on the branch
  format-choice-kept (`d23f1dbe`) in `../pathlamp-wt/choice-kept`; lint is
  clean. Since 23:10 the second opus review of `d23f1dbe`. `main` is merged in
  (`13a32346`), `red` is done: 18 of 18. Since 23:30 the full `ci` runs. Then:
  mend what the review finds (and `ci` again), merge, ticks, messages.
* **In progress: mermaid-copy** (copying a drawing copies its source), branch of
  that name in `../pathlamp-wt/mermaid-copy`, on top of format-choice-kept. The
  contract and the tests are in (27 red, 5 guards, `246d4116` to `c88ae3ab`),
  read by the orchestrator. By characters a drawing is its block, by lines it
  is whole lines of the file, the prefix of a quote or a list included.
  Implemented (`e42d897b`) and read. After the three: `red` (`239cbdac`,
  `c539f0de`, `57d701e9`, `19992624`, `82d9f2a8`, `c88ae3ab`, `74bb04b4`), `ci`,
  merge.
* **In progress: mermaid-source** (a search opens the drawing its match is in),
  `../pathlamp-wt/mermaid-source`, on top of mermaid-copy. The contract is in;
  since 23:45 an opus test writer. Settled: a block stays open until
  `search.clear` or another document, also over a new search.
* **How a story goes here:** briefs are kept outside git with the other
  working files; each names the exact cargo prefix, what is not allowed and
  what to report. The `red` helper takes one range: run it once for each commit
  (`c^..c`) when `main` is merged into the branch.
* **One at a time over both sessions** (agreed 2026-12-26, 19:45): a full
  `ci` or a series of red checks, never two beside each other. At a load of
  100 on 30 CPUs timing tests fail and each check takes five times as long.
  A turn is asked for by message, and handed on by message.
* **The mermaid demo is approved** (Andreas, 2026-12-26): readable, the colours
  work (it is not said in which themes), but the arrowheads are too small: that
  is the story **diagram-arrows**, 2 pts, taken at once, on a branch from
  `main` in `../pathlamp-wt/diagram-arrows`; its tests are in
  (`375804ad` to `e9ebb4ce`, three `red:` commits), read by the orchestrator;
  implemented (`4114f07c`), read and tried. Waits for the build turn: `red`,
  `ci`, merge.
* **Stress, soak and mutants are allowed while Andreas is away** (2026-12-26),
  with a time limit, one heavy job at a time over both sessions. The mutants of
  this milestone's code are due when the milestone ends.
* **The next stories are adjusted against the code** and split: see
  "Adjusted" in markdown-as-written and mermaid-source. Their line numbers and
  file names are of before mermaid-diagrams: look them up again.
* **What the reviews of today taught:** no merge while a review runs
  (picture-capability brought four defects to `main`); a mend of a wait or a
  lock is reviewed once more; pathlamp-core and pathlamp-tui are tested with
  both `-p` in one command, or tests are missed (`tree-sitter`).
* **Disk:** a red run over the viewer took 170 GB in the usual way, and 47
  GB for seven commits without debug information and incremental builds
  (`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
  CARGO_INCREMENTAL=0`).
* **Next stories, in order:** markdown-as-written (`=`),
  format-choice-kept (the same for JSON, P122), mermaid-copy,
  mermaid-source, markdown-source-colours, then the pictures. The other
  parts of 0.4 are core 6 (the technical debt, not later than 0.4), tui 10
  and tui 13.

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
