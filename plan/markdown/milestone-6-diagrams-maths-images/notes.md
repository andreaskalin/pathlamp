# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-26, evening)

* **Three sessions work at the same time.** One orchestrates pathlamp and
  collects questions for Andreas ("Pathlamp session orchestration"). One runs the bug queue of 0.3
  (release 5, term 6) and owns `HANDOFF.md`, `plan/journal.md` and the
  pushes to GitHub. The other, this one, does 0.4. They agree by message:
  **one full build at a time** (`xtask ci`, `red`), none with less than
  120 GB free, and whoever edits `plan/README.md` says so first.
* **Done:** drawing-study, diagram-text-crate (the crate `pathlamp-draw`),
  picture-capability.
* **In progress: mermaid-diagrams**, branch of that name in
  `../pathlamp-wt/mermaid`. The contract and the tests are written
  (scaffold `c2137251`, eight `red:` commits up to `a345a72f`, 49 failing
  tests) and read by the orchestrator. The writer tried them against a
  throwaway prototype, and all passed. **`xtask red`: 8 of 8 red**
  (2026-12-26). The worktree has no `target/`; nothing runs.
* **Next, for that story:** wait until table-padding-cost is in `main`
  (the other session says when) and merge `main` in; the implementer
  (opus), who may not change the tests; read the diff; an opus review
  **before** the merge, with random sequences compared with `main`, as for
  every change to the view; `red` for the implementer's own red commits;
  `ci`; merge; a demo file for Andreas.
* **mermaid-diagrams is implemented and reviewed twice** (`fa29933a`): a
  drawing belongs to the text of its block; no difference from `main` for
  documents without diagrams in 1,123 random walks. Two low defects of the
  second review are with the implementer. Then `red` (each red commit),
  `ci`, merge, a demo file.
* **picture-output is implemented** (`../pathlamp-wt/picture-output`), tried
  in kitty and zellij, reviewed twice; the full `ci` passed at `e9a7e66e`.
  The second review found the pictures sound and four faults in the wait
  before a suspend, three of them new: a second Ctrl-Z, or a `q` meant for
  the shell, is carried out after `fg`. They are with the implementer, by
  these rules of the orchestrator: at most 500 ms, for every answer owed;
  keys typed meanwhile are dropped; one stop for all requests made during
  one wait. Then: the diff read, `red` for the new red commits (the
  others run in `../pathlamp-wt/output-red`), `ci` again, merge.
  Four of the nine defects of the first review are in `main` with
  picture-capability (the worst: Ctrl-Z right after a resize types the
  terminal's answer at the shell), so **nothing is released from `main`,
  and Andreas's binary is not rebuilt, before this is merged**; then tell the
  other session. Known: the red commit `4eb0cbd2` lacks an import and does
  not compile; `0d164a5e`, the next, does and fails. Accepted.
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
* **Next stories, in order:** markdown-as-written (`=`), mermaid-copy,
  mermaid-source, markdown-source-colours, then the pictures. The other
  parts of 0.4 are core 6 (the technical debt, not later than 0.4), tui 10
  and tui 13.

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
