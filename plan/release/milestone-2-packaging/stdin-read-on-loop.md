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

- [ ] In a streaming session whose standard input is an open pipe with
      nothing written, `nav.goto path=-` answers within the bound the test
      of `doc.open` uses (`stdin_idle_producer.rs`), opens `-`, and shows
      what the producer writes later.
- [ ] After `doc.close -` in a streaming session, `doc.open -`,
      `nav.goto -`, a history step to `-` where the history has one, and
      `mark.jump` to a mark in `-` agree: each opens it again with what has
      arrived.
- [ ] In such a session with `-` not open, each command that only reads a
      path answers at once with 1001 `doc.not_open`; a `doc.open -` after
      it still gets every byte.
- [ ] `pathlamp run` with `path=-` reads its input as before.
- [ ] The commands' documentation says so, and the generated reference is
      up to date.

## Execution notes

* **Crates:** pathlamp-core; black-box tests in pathlamp. **Split roles**
  (P100).
* **Points:** 5 (3 before the readers). **Model:** sonnet (writer), opus
  (implementer).
