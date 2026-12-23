# Standard input is never read on the main loop

As a reader
I want `nav.goto -`, a history step or a mark to standard input never to
freeze the viewer
so that a terminal or a pipe that is still open cannot hang it.

## Refinement

* **Found 2026-12-22** by the review of history-closed-corners; older.
* In a viewer or `serve` session, `nav.goto path=-` (also the history and
  mark paths) when `-` was never opened goes `load_stamped` → `parse` →
  `read_to_end(io::stdin())` on the main loop
  (`crates/pathlamp-core/src/commands/doc.rs`). It skips the stream reader
  and blocks until end of file: a terminal, or a pipe whose producer is still
  running. Against the hard rule that no command blocks the main loop.
  `doc.open -` does it right through `stream_document`.
* Also inconsistent: in a stream session after `doc.close -`, `doc.open -`
  shows the stream again (`Stream::shown`), while `nav.goto -` and
  `mark.jump` say "standard input was closed".

## Adjusted against the code (orchestrator, 2026-12-23)

* **Wider than found.** Every command that calls `doc::read` with a path
  has the same fault for a `-` that is not open: `doc.text`, `md.*`
  (`read_markdown`), and the callers in `commands/text.rs`, `search.rs`,
  `git_diff.rs`, `git_blame.rs` (there from a job's thread, which would
  take the stream's bytes). `load` and `load_noted` are used by `nav.rs`,
  `mark.rs` and `sym.rs`.
* **A streaming session** is one with a change poster (the viewer,
  `serve`). There only the reader thread of `stream.rs` ever reads standard
  input.
* **Decided:** in a streaming session
  * a command that *opens* a document (`doc.open`, `nav.goto`, a history
    step, `mark.jump`) and is given `-` takes it from the stream: starts it
    when it was never started (the one bounded wait of `doc.open`), else
    shows what the stream has. So after `doc.close -` they all open it
    again, as `doc.open -` does today;
  * a command that only *reads* a path and is given a `-` that is not open
    is error 1001 `doc.not_open`, at once, and starts no stream. `mark.set`
    is one of these. An open `-` is read as it is today.
* **A session without a poster** (`pathlamp run`) is unchanged: `-` is read
  to its end, once, and after a close it is error 1001 "standard input was
  closed and cannot be read again".

## Acceptance criteria

- [x] In a streaming session whose standard input is an open pipe with
      nothing written, `nav.goto path=-` answers within the bound the test
      of `doc.open` uses (`stdin_idle_producer.rs`), opens `-`, and shows
      what the producer writes later.
- [x] After `doc.close -` in a streaming session, `doc.open -`,
      `nav.goto -`, a history step to `-` where the history has one, and
      `mark.jump` to a mark in `-` agree: each opens it again with what has
      arrived.
- [x] In such a session with `-` not open, each command that only reads a
      path answers at once with 1001 `doc.not_open`; a `doc.open -` after
      it still gets every byte.
- [x] `pathlamp run` with `path=-` reads its input as before.
- [x] The commands' documentation says so, and the generated reference is
      up to date.

## Execution notes

* **Crates:** pathlamp-core; black-box tests in pathlamp. **Split roles**
  (P100).
* **Points:** 5 (3 before the readers). **Model:** sonnet (writer), opus
  (implementer).

## Test writer's notes (2026-12-23)

Tests: `crates/pathlamp/tests/stdin_read_on_loop.rs`.

* **The path readers that take `-`:** `doc.parse`, `doc.blocks`,
  `doc.links`, `doc.outline`, `doc.text`, `sym.outline`, `text.search`,
  `mark.set`, and `sym.definition`, `sym.references`, `sym.callers`,
  `sym.callees` when given a position and no `name`.
* **Never read standard input** and keep their own error for `-`:
  `git.blame` and `git.diff` (1003 `doc.not_a_file`, so the adjusted
  section is wrong about `git_blame.rs`), `search.filter_lines` (1001
  `doc.not_found`, also when `-` is open), `bookmark.set`,
  `user.open_with`. No tests; unchanged.
* **Two existing tests contradict the decision** and fail once it is
  implemented: in `crates/pathlamp-core/tests/history_closed_corners.rs`,
  `mark_jump_to_closed_standard_input_is_an_error_at_once_and_reads_nothing`
  and `goto_standard_input_after_it_was_closed_is_an_error_and_the_session_goes_on`
  set a change poster, so theirs is a streaming session. Not edited.
* **An open `-` is not read as it should be today:** `doc.parse`,
  `doc.links` and `text.search` read standard input even then. The test
  asks for an answer that takes nothing from the stream.
* **What arrives while `-` is closed** does not show when it is opened
  again, `doc.open` included (`Stream::shown`), until more arrives, and
  never after the end. The tests ask for all of it.
* **No history step case:** closing `-` removes its entries (P103).
  "Starts the stream when never started" can be reached only through
  `doc.open` and `nav.goto`: without an earlier open there is no history
  entry and no mark in `-`.
* **`mark.jump`:** a lower-case mark belongs to the current document, so
  the cases use an upper-case one and `'`.

**Orchestrator, 2026-12-23, on the writer's questions:**

* The two tests of history-closed-corners that expected an error from
  `mark.jump` and `nav.goto` to a closed `-` in a streaming session
  describe the behaviour this story changes; they now expect it to open
  again. That a closed `-` has no history entry (P103) stays.
* Agreed: `doc.parse`, `doc.links` and `text.search` read an open `-` from
  its document, and opening `-` again shows everything that has arrived,
  also what came while it was closed and after the end of input.
* `git.blame` and `git.diff` refuse `-` with 1003 already: nothing to do.
* `search.filter_lines` with a path that is `-` gives 1001 `doc.not_found`
  and reads nothing: not in this story.

## As built (2026-12-23)

* **Only `stream.rs` reads standard input.** The slot `Stream` is held by
  `Open` (it was a state of its own), so what loads a document always has
  it at hand. `Stream::read_to_end`, the read of a session without a
  poster, gives nothing and reads nothing when a poster is set.
* **Two ways to `-`** in `commands/doc.rs`: a command that opens goes
  through `load_noted` (`doc.open` too, now), which takes a `-` that is not
  open from `Stream::open`; one that only reads goes through `read` or
  `parse`, which take the open documents and get `-` from `stdin`: the open
  document, or 1001 `doc.not_open`. `read_file` and `parse_file`, for a
  job's thread and for resolved paths, know files only: `-` is a file's
  name there.
* **`Stream::open`** starts the stream the first time and always gives
  everything that has arrived. An incomplete character at the end waits
  for its rest, until the stream has ended.
* `doc.parse` of an open `-` gives the open document, with its revision.
* `nav.goto` with a position beyond what has arrived is -32602
  `nav.invalid_position`; it does not wait for more.
* **Left as it was:** a file or directory whose name is `-` in the working
  directory still confuses the commands that resolve the path first
  (`resolve_lenient`: `doc.close`, `doc.info`, `sym.*` at a position), and
  `mark.jump`, which looks for a directory first.

## Verified (orchestrator, 2026-12-23)

`xtask red`: 6 of 6. Full `xtask ci` on the branch: 722 of 722 test
binaries. The contract text is in `docs/command-signatures.md`. An opus
review before the merge found nothing that blocks: no other read of
standard input on the main loop, no bytes lost or repeated, `pathlamp run`
the same as `main` in 80 one-shot runs and 48 sessions. Filed from it:
reopen-in-one-request-stale, stdin-is-the-terminal, file-named-dash,
run-batch-reads-dash. The history step of the second criterion has no case:
closing `-` removes its entries (P103).
