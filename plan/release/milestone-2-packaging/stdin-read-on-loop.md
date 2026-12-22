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

## Acceptance criteria

- [ ] `nav.goto -`, a history step and `mark.jump` to standard input go
      through the stream reader as `doc.open -` does, or are an error at
      once; none reads standard input on the main loop (a test with an open
      pipe, bounded).
- [ ] After `doc.close -` in a stream session, `doc.open -`, `nav.goto -`
      and `mark.jump` agree.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
