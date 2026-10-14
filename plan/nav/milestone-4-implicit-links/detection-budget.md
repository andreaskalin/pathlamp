# Detection within budget

As a keyboard user
I want scrolling through a long document to stay smooth even with
implicit-link detection turned on
so that the feature never makes the viewer feel sluggish.

## Refinement

* Detection (`path-detection`, `line-suffixes`, `basename-resolution`)
  runs lazily: blocks currently visible to a client are scanned
  first, using the client-reported viewport
  (`docs/architecture.md`'s "viewport is client-owned" rule), per the
  milestone's "detection is lazy: visible blocks first" design note.
* Results are cached, keyed by the document's revision
  (`docs/architecture.md`'s document model). A document reload
  (revision change) invalidates the cache for that document.
  Scrolling back into an already-scanned range reuses the cache
  without re-verifying.
* A per-frame budget caps how many candidates are verified in one
  call, so detection never blocks the main loop for longer than a
  frame — the hard rule in `CLAUDE.md`. Once the budget is spent,
  the remaining blocks are detected on a subsequent call, not in the
  same one.
* This story does not add a new command; it changes how the existing
  `doc.links` computation (and whatever internally powers
  `implicit-path` detection) is scheduled, so it degrades gracefully
  on a large document.
* A full-document scan with no viewport given (`check=true`, or the
  milestone demo's plain `codeless run doc.links`) runs to completion
  unbudgeted, since there is no client frame to protect in that case.

## Adjusted 2026-10-14

Against the code as built (orchestrator):

* **The budget is the frame, and the job meets it.** path-detection
  verifies on a worker (`crates/codeless-core/src/links.rs`, the job
  `doc.implicit_links`), so no command stats a file on the main
  thread in a session with a loop, whatever the document's size.
  There is no per-frame candidate budget, no viewport order and no
  `range` to implement (the parameter of `docs/command-signatures.md`
  stays unimplemented, rejected as unknown, as today): a job has no
  frame to protect, and `codeless run` runs in its calling thread to
  completion, as `sym.outline path=` extracts (P50 (3)). What is left
  of this story is the cache, its bounds, and the viewer.
* **The cache is the store**, keyed by path and revision as
  `Symbols` is (`crates/codeless-core/src/symbols.rs`): asked twice
  for one revision, a document is verified once; `doc.close` forgets
  it and cancels its job (as `cancel_highlighting` does); a job runs
  once per revision (`Links::first_ask`, as `Highlights::first_ask`),
  so a second `doc.links` while it runs starts nothing and answers
  what is there with `complete: false`. There is no `doc.reload`
  yet (markdown 5): the revision key is in place for it, and a
  changed revision is tested on the store alone. The option
  `nav.implicit_links` set to false while a job runs lets it finish;
  nothing is woven while it is false.
* **A bound.** At most `LINKS_AT_MOST` (10 000) candidates of a
  document are verified, in document order; the rest are not linked.
  A `doc.links` of ten thousand entries is the size a request line
  may be on the socket (1 MiB, core 5); the layout of a document
  that large is markdown 5's large-files story, with its numbers in
  long-lines' "As built".
* **The viewer**, `crates/codeless-tui/src/implicit.rs` (the module
  `link.rs` is the focus): when the area shows a `markdown` document
  at a (path, revision) it has not asked for, it dispatches
  `doc.links` once, which starts the job (as `toc::refresh` asks
  `doc.outline`, which starts the highlighting); it holds an
  in-process subscription to `doc.finished` (as `tokens::refresh`
  does) and, on one whose `command` is `doc.implicit_links` and whose
  `result.path` and `revision` are the document shown, lays the
  document out again from `Session::current_document()`, which is
  woven (path-detection), keeping the top line, the cursor line, the
  column cursor and the selection; the focused link and the hints
  end as they do at every relayout. It runs in `FrontEnd::dispatched`
  after `view::follow` and before `tokens::refresh` (tokens are
  offsets, and the weave moves no byte). The loop collects the job
  (`Event::JobFinished`) and calls `dispatched` in the same turn, so
  the frame of that turn shows the links, as the contents pane fills
  (`contents-pane-for-code`, "As built"); no thread of its own. A
  client without colour behaves the same. The virtual client of
  `serve --headless` takes the same path, so `view.render`,
  `view.goto target=link` and `hints.show` show the links after the
  job in a test.
* **Under `codeless run`**, `doc.links path=notes.md` runs scan,
  walk and verification in the calling thread to completion:
  `complete: true`, unbounded by any frame (path-detection), bounded
  by `LINKS_AT_MOST`.
* **Points 2 → 3**: the viewer's relayout and its loop tests are new
  to the story. The milestone and the track README carry 14.
* **Tests** drive the loop with the virtual client as
  `reask-after-indexing` does (a throwaway project, the loop turned
  until a predicate holds, never a sleep); the store's rules are unit
  tests on `Links`; the bound is a command test on a generated
  document.

## Acceptance criteria

- [x] In a session with a loop (`set_job_waker`), `doc.open notes.md`
      then `doc.links` twice: `job.list` shows one `doc.implicit_links`
      job, not two; after `wait_job`, `doc.links` twice more starts no
      job and both answers are `complete: true` with the same links.
- [x] `doc.close` then `doc.open` of the same file runs a new job
      (`job.list` shows two); `doc.close` while the job runs leaves it
      `cancelled` in `job.list`.
- [x] Unit test of the store: links stored for revision 1 are not
      given for revision 2 of the same path, as `Symbols::of` answers;
      `forget` drops the path.
- [x] A generated document with more candidates than `LINKS_AT_MOST`,
      all existing files, gets exactly `LINKS_AT_MOST` implicit links,
      the first in document order, and `complete: true`.
- [x] In the loop with the virtual client, `notes.md` opened: the
      first frame shows the mention as plain text, and the loop turned
      until the job has been collected, with nothing sent, shows it as
      a link (`view.render` with `hints.show` labels it;
      `view.goto target=link` focuses it and `view.follow` opens
      `docs/architecture.md`); the top line and the cursor line are
      where they were, and `nav.history` has no new entry.
- [x] The same with a `j` sent together with the open: the view is
      one line down and the link is there; a document shown again
      after `nav.back` shows its links in its first frame, with no
      second job.
- [x] `codeless run doc.links path=notes.md` (no loop, the black-box
      case) still returns the full set of implicit links, matching
      the milestone demo.

## As built

* **Tests.** Criteria 1 and 2 by `crates/codeless-core/tests/links_budget.rs`
  (one job per revision, a new one after close and open, cancelled on
  close); criterion 3 by the unit tests of `Links` in `links.rs`;
  criterion 4 by the same file (`LINKS_AT_MOST`, in the calling thread
  and in the job); criteria 5 and 6 by
  `crates/codeless-tui/tests/implicit_links_viewer.rs`; criterion 7 by
  `crates/codeless/tests/run.rs`.
* **The bound** is `LINKS_AT_MOST` in `links.rs`: the first 10 000
  candidates in document order are verified.
* **The viewer** is `crates/codeless-tui/src/implicit.rs`, called in
  `FrontEnd::dispatched` after `view::follow_config` (and once at open)
  and subscribed to `doc.finished` in-process; the relayout is
  `view::reweave`, which keeps the top and cursor layout lines when the
  layout has as many lines as before (the weave moves no byte) and goes
  by source line otherwise.
* **Focus.** The focused link stays across the relayout (a written
  link keeps its id, `weave` only adds ids); the story said it ends.
  The hints end. Without this a job landing between `tab` and `enter`
  took the focus from the reader.
* **Modal states.** While the link hints show, the relayout waits
  (`Implicit::due`) and is done in the first dispatch after they end,
  so a job never takes the reader out of them
  (`implicit_waits_for_hints.rs`; `mouse_nav` failed 40 of 40 pinned to
  one CPU before). A selection and a prompt are not disturbed by the
  relayout (the selection is kept, the prompt is not part of the
  layout), so they do not make it wait.
* **Event loops in older tests.** A markdown document now has a job
  whose collection is a turn of its own, so the command helpers of 31
  tests under `codeless-tui/tests` turn the loop until the reply
  arrives instead of once.
* **Hyperlink cells.** `implicit-path` links now get a candidate URI
  like the explicit ones, so their cells are links in a frame.
* **Limits.** A markdown document that is shown gets its own job, so
  following a link to another markdown file runs a second job.
  A document that is not the session's current one is not asked for.

## Execution notes

* **Crates:** codeless-core (`links.rs`: the store's rules and the
  bound), codeless-tui (`implicit.rs`: the ask and the relayout;
  `front_end.rs`: one call in `dispatched`).
* **Commands:** doc.links (asked by the client; no change), job.list
  (read by tests).
* **Depends on:** path-detection, line-suffixes, basename-resolution.
* **Model:** sonnet. **Split roles** (`CLAUDE.md`, the main loop's
  client side): one agent writes the `red:` commits, the orchestrator
  runs `cargo xtask red` on them, a second agent implements on the
  same branch without changing those tests; `cargo xtask stress`
  before the merge.
* **Points:** 3.
* **Given tests corrected by the orchestrator's ruling (2026-10-14):**
  `view.goto target=link` takes `direction=next` (the contract; the
  command refused the call without it), and after following the link
  to `docs/architecture.md`, itself markdown, `job.list` holds two
  `doc.implicit_links` jobs, one per document: a second for
  `notes.md` would make three. The focused link is kept when the
  layout is made again (the agent's choice, accepted: written ids do
  not move, and a job landing between `tab` and `enter` took the
  focus).
