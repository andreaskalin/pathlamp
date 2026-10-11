# A headless session does not keep every redraw

As someone who runs a headless session for hours
I want its memory to stay flat however often the view is redrawn
so that a script driving it cannot make it grow without bound.

## Refinement

* Found rehearsing this milestone's demo (2026-10-11). 100 000
  `view.goto` to changing lines through `ctl --batch` took `serve
  --headless` from 17 MB to 104 MB, another 100 000 to 192 MB; 50 000
  to the same line, `rpc.ping` or `view.info` add nothing. No event is
  involved, so bounded-io holds; this is a second way to grow.
* The cause, read in the code and to be confirmed by the red test:
  the virtual client keeps every redraw it ever made
  (`Output::Virtual(Vec<Redraw>)` in `crates/codeless-tui/src/client.rs`;
  `Client::redraws` is "every redraw so far", each with the bytes a
  terminal would have been sent). Nothing in the program reads the
  record; the tests of `codeless-tui` and one of `codeless` do.
* The record becomes bounded: it holds the most recent redraws up to
  a fixed number, and the client counts every redraw it has made, so
  a test that asks "was there a redraw, and how many" does not depend
  on the bound. The implementer chooses the bound and the shape of
  the two accessors from what the existing tests ask; the tests are
  adapted where they index or count the record, not weakened.
* Not an option: recording only when a test asks. The record is how
  a headless session is observed from Rust, and a switch would leave
  the unbounded path in the program.
* Out of scope: other state a client can grow on purpose and that is
  meant to be kept (the history, marks, open documents). If the red
  test shows growth that the record does not explain, stop and
  report.

## Acceptance criteria

- [ ] A virtual client that has redrawn many times more often than
      the bound holds at most the bound of redraws, the most recent
      ones, and reports the number of redraws it has made in all.
- [ ] Property test: for any sequence of redraws, the record is the
      last `min(n, bound)` of them in order, and the count is `n`.
- [ ] Over the socket, `serve --headless` driven with 50 000
      `view.goto` to changing lines does not grow: the test measures
      the server as the bounded-io black-box test does, or, where the
      process's memory cannot be read portably, checks the record's
      size through the session it drives.
- [ ] The existing tests that read the record pass, changed only
      where they depended on the record being whole.

## Execution notes

* **Crates:** codeless-tui (`client.rs`); tests in codeless-tui and
  codeless.
* **Commands:** none.
* **Depends on:** bounded-io.
* **Model:** sonnet.
