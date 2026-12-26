# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-26, evening)

* **Three sessions work at the same time.** One orchestrates pathlamp and
  collects questions for Andreas ("Pathlamp session orchestration"). One runs the bug queue of 0.3
  (release 5, term 6) and owns `HANDOFF.md`, `plan/journal.md` and the
  pushes to GitHub. The other, this one, does 0.4. They agree by message:
  **one full build at a time** (`xtask ci`, `red`), none with less than
  120 GB free, and whoever edits `plan/README.md` says so first.
* **Done:** drawing-study, diagram-text-crate (the crate `pathlamp-draw`),
  picture-capability, picture-output (not called by the viewer yet),
  mermaid-diagrams.
* **In progress: markdown-as-written** (`=`), branch of that name in
  `../pathlamp-wt/as-written`: the contract is in (`9ee4c14b`), an opus test
  writer is at work. Then `red`, the implementer, the diff read, an opus
  review before the merge, `ci`.
* **One at a time over both sessions** (agreed 2026-12-26, 19:45): a full
  `ci` or a series of red checks, never two beside each other. At a load of
  100 on 30 CPUs timing tests fail and each check takes five times as long.
* **A demo waits for Andreas**: the mermaid diagrams, five minutes; are they
  easy to read in his kitty and zellij, and do the colours work in both
  themes?
* **The next two stories are adjusted against the code** and split: see
  "Adjusted" in markdown-as-written and mermaid-source. For the
  implementer of mermaid-diagrams: `drawn_search_copy.rs` pins what
  mermaid-copy and mermaid-source will change; colours of the code
  (`tokens.rs`) and marks of a search must not be painted on a drawing.
* **Disk:** a red run over the viewer took 170 GB in the usual way, and 47
  GB for seven commits without debug information and incremental builds
  (`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
  CARGO_INCREMENTAL=0`).
* **For the implementer's brief**, decided by the orchestrator:
  * The test writer's readings stand: the cursor keeps its text and its
    row on the screen when a drawing comes, so a diagram that grows above
    it moves the top line; a cursor on a diagram stays on it;
    `view.code_line_numbers` and `W` do not change a drawing; `pathlamp
    render` prints a diagram that is too wide whole; closing a document
    cancels its drawings.
  * `pathlamp-tui` gets no new dependency: the core hands it the whole map
    for `LayoutOptions::drawings`, so it need not name the types.
  * The first frame and a terminal's `Event::Resize` do not go through
    `catch_up`; both must start drawings.
  * Files it will need: layout `code.rs`, `builder.rs`; core `draw.rs`,
    `commands/doc.rs`, `session.rs`; theme `classes.rs` and both themes;
    tui `view.rs`, `held.rs`, `front_end.rs`; pathlamp `render.rs`;
    `docs/configuration.md`.
  * A row wider than the screen scrolls by `DocView::shown_columns`.
* callers-list-fills-itself (the other session) changes `indexing.rs`,
  `prompt.rs` and `front_end.rs` in pathlamp-tui, and `open.rs` and
  `commands/sym` in the core. Ask before touching `reload.rs`.
* **Next stories, in order:** markdown-as-written (`=`),
  format-choice-kept (the same for JSON, P122), mermaid-copy,
  mermaid-source, markdown-source-colours, then the pictures. The other
  parts of 0.4 are core 6 (the technical debt, not later than 0.4), tui 10
  and tui 13.

## Decided by Andreas

P118 (what 0.4 has), P120 (young libraries, the font licence, Rust 1.92,
`=`) and P122 (the choice made with `=` is kept for the file) in `docs/decisions.md`. How the web client fits the web shell,
if at all, is open on purpose.

## Waits for Andreas

* The first publish of `pathlamp-draw` by hand, before the first release
  that has it (`docs/releasing.md`). A patch of 0.2 before that is cut from
  the tag `v0.2.0`.
* In picture-output: a look at pictures in his own kitty and zellij.

## Kept from the study

`/var/tmp/pathlamp-drawing-study` has the throwaway programs and the
screenshots (235 MB). It may be deleted when the pictures are done.
