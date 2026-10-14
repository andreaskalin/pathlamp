# Symbol links when the index is there

As a reader
I want the symbol links of the markdown document I am reading to
appear by themselves once the project has been indexed
so that I need not reopen the document after `g d` or `sym.index`
built the index the links are verified against.

## Refinement

* **Split from `symbols-in-prose` on 2026-10-14**, when that story was
  adjusted against nav 4 as built: the command level verifies an
  identifier against the index the session has, and `doc.links`
  asked after the index came runs the document's `doc.implicit_links`
  job once more for the revision (symbols-in-prose, "Where the work
  goes", 2). What is left is the viewer asking, which is the client
  side of the main loop that detection-budget built.
* **The client**, `crates/codeless-tui/src/implicit.rs`
  (detection-budget): `refresh` asks `doc.links` once for each
  document and revision the area shows (`asked`), and lays the
  document out again (`view::reweave`) on the `doc.finished` of its
  job. This story drops `asked` on a `sym.finished` in state `done`
  (the client subscribes to `sym.*` in `indexing.rs` already; the
  event is read where `doc.finished` is), so that the next `refresh`,
  in the same `dispatched`, asks `doc.links` again; the command starts
  the second job when the entry was verified without this index and
  nothing otherwise (`first_ask`), so the client may ask freely, and
  the job's `doc.finished` reweaves as detection-budget does: top
  line, cursor line, column cursor, selection and focused link kept,
  the hints ended, `nav.history` untouched. One ask per
  `sym.finished`; a `sym.finished` in state `cancelled` or `error`
  asks nothing. A document that is not the session's current one is
  not asked for, as today.
* **The links work as any link**: `tab` and `view.goto target=link`
  reach them, the hints label them, `view.follow` is `nav.follow`
  (symbols-in-prose: one definition opens it, several open the
  `results` list). No key. No hyperlink cell: an `implicit-symbol`
  link is not among the kinds the view gives a candidate URI, and a
  `sym:` target names no file.
* **Tests** drive the loop with the virtual client as
  `crates/codeless-tui/tests/implicit_links_viewer.rs` does: the
  fixture project of `codeless-core/tests/sym_support`, the loop
  turned until a predicate holds, never a sleep.
* **Contract**: none. The commands, their results, the events and the
  document model are as symbols-in-prose leaves them.

## Acceptance criteria

- [x] In the loop with the virtual client on the fixture project, not
      indexed, `notes.md` (with `` `dispatch` `` and `` `display` ``)
      opened: the first frame after its detection job shows the
      mentions as plain inline code; `Event::Command { "sym.index" }`
      sent and the loop turned, with nothing else sent, until the
      index job and the second `doc.implicit_links` job have been
      collected: the frame shows them as links (`view.render` with
      `hints.show` labels them; `view.goto target=link direction=next`
      focuses the first); the top line and the cursor line are where
      they were; `nav.history` has no new entry; `job.list` shows two
      `doc.implicit_links` jobs for `notes.md`.
- [x] `view.follow` on the focused `display` link opens `src/main.rs`
      at the definition; `nav.back` shows `notes.md` with its links in
      the first frame and no third job; `view.follow` on the `dispatch`
      link makes `results:sym.definition:dispatch` current.
- [x] The same with a `j` sent together with the open: the view is one
      line down and the links are there after the index.
- [x] A `sym.finished` in state `cancelled` (a `sym.index` of another
      directory sent behind the first) makes no ask: `job.list` shows
      one `doc.implicit_links` job for `notes.md` until the second
      index job has finished, then two.
- [ ] `cargo xtask ci`, `cargo xtask stress` and the keymap lint pass.

## Execution notes

* **Crates:** codeless-tui (`implicit.rs`: the ask after
  `sym.finished`; `indexing.rs` or `front_end.rs`: where the event is
  read), docs (`docs/configuration.md`, "Symbols in prose": what the
  viewer does when the index is there).
* **Commands:** none new. doc.links (asked by the client), job.list
  (read by tests).
* **Depends on:** symbols-in-prose; nav/milestone-4 detection-budget.
* **Model:** sonnet. **Split roles** (`CLAUDE.md`, the main loop's
  client side, as detection-budget): one agent writes the `red:`
  commits, the orchestrator runs `cargo xtask red` on them, a second
  agent implements on the same branch without changing those tests;
  `cargo xtask stress` before the merge.
* **Points:** 2.

## As built

* **Unfinished.** `implicit.rs` subscribes to `sym.finished` of its own
  (the `indexing.rs` queue is emptied after `implicit::refresh` runs in
  `dispatched`) and drops `asked` when one of them is in state `done`;
  the existing `refresh` asks `doc.links` again and the existing
  reweave lays the result out. Cancelled and failed asks nothing.
  Verified by hand that after `sym.index` the second
  `doc.implicit_links` job is collected and the reweaved layout has the
  two links; `view.follow` tests of the story pass.
* **Two tests of `symbol_links_after_indexing.rs` cannot pass with the
  contracts as they are, and were not changed** (split roles):
  1. They count `Screen::link_at` cells as "the links are there". The
     view gives a cell a candidate URI only for `explicit`,
     `reference`, `autolink` and `implicit-path` links (`view.rs`,
     `show_document!`), and this story says there is no hyperlink cell
     for an `implicit-symbol` link. The count is 0 though the layout
     has the two linked runs.
  2. `a_cancelled_index_...` expects a second detection job after the
     `done` of the index of `elsewhere`, a directory with its own
     `.git`. `doc.links` verifies `notes.md` against the index of its
     own project root only, so that index is no different for it and no
     job is started (`links.rs` `first_ask`, `sym::known`).
* **Given tests corrected by the orchestrator's ruling (2026-10-14):**
  a symbol link has no hyperlink cell (no URI reaches the terminal),
  so the tests count the links the hints label (`hints.show`, then
  `hints.cancel`) instead of the frame's link cells; and the
  cancelled-index test starts the index of another project first and
  the document's own second, so the first is cancelled and the one
  that can give `notes.md` its symbol links finishes (an index of
  another root never makes them).
