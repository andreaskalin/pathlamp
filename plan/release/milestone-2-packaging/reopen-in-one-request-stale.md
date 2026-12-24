# A document closed and opened again in one request shows its new text

As a script author
I want the screen to show the document I just opened again
so that the reader does not look at old text.

## Refinement

* **Found 2026-12-23** by the review of stdin-read-on-loop; for standard
  input new with that story, for files older.
* `-` is open at revision 1; more arrives, and within the 100 ms window one
  JSON-RPC batch array closes `-` and opens it. `doc.text` has the new
  text, `view.render` the old, until more arrives; for good when the stream
  has ended (10 of 10). A file changed, then closed and opened in one batch,
  was stale in one run on `main`.
* Cause (from reading): the document starts at revision 1 again, so
  `follow` in `crates/pathlamp-tui/src/view.rs` sees the same id and
  revision and keeps its layout. Separate requests are right, since the
  view sees the close between them.

## Acceptance criteria

- [x] After a batch of `doc.close` and `doc.open` of the same path,
      `view.render` shows the text `doc.text` gives, for standard input
      (stream open and ended) and for a changed file.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* Tests in `crates/pathlamp-tui/tests/reopen_in_one_request.rs`; all four
  reproduce the fault every run. For standard input the batch is queued
  before the second line is written, so that it comes before the reload
  the stream posts.
* Also a file that did not change: far down, `doc.close` and `doc.open`
  in one request keep a screen that two requests do not.
* The rule and the rest of the notes are in reload-then-command.md,
  beside this file. `doc.reload` and close-and-open need no case of
  their own: catching up between the commands of a request covers both.

## Settled by the orchestrator (2026-12-24)

* One rule for both stories, now in `docs/command-api.md`: commands of one
  request behave as the same commands sent one at a time. One branch does both.
* So a `nav.update` sent with the way back from a pane or the help moves the
  session only, as in two requests; the old test pinned an effect of the fault.

## Implementer's notes (2026-12-24)

* Catching up between the commands (notes in reload-then-command.md, beside
  this file) makes the batch right: the view sees the close.
* The same fault was there in separate requests: a file closed and opened
  again while the directory pane had the focus kept its old text
  (`reopen_behind_the_pane.rs`). The session now numbers the openings; with
  the revision that is an `Edition` (`crates/pathlamp-core/src/commands/open.rs`),
  which the view, the place left for the pane or the help, the outline and
  the implicit links compare. `doc.info` still says revision 1.
* Seen by reading, not changed: `Marks::take` in
  `crates/pathlamp-tui/src/marks.rs` drops change marks of a lower revision
  than it holds, so a file reloaded, closed and opened again may show none
  until its revision has caught up.

**Verified (orchestrator, 2026-12-24):** one branch for reload-then-command and
reopen-in-one-request-stale: `xtask red` passed; full `xtask ci` passed. The
acceptance tests are unchanged by the implementer; the diff was read by the
orchestrator. An opus review (about 155,000 fuzz cases, one by one against a
batch) found a column cursor on old search marks, events blamed on the wrong
hook and unbounded nesting: fixed, red tests first. Accepted: a batch that
jumps between large documents costs what the commands cost one by one (1,000
jumps between two 5,000-line markdown files about 14 s), and keys wait for it.
