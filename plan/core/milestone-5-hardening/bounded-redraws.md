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

* As built:
  * `REDRAW_RECORD_BOUND` = 256 (exported from `codeless-tui`): about
    230 kB at the observed 0.9 kB per redraw; every test that reads
    the record sees fewer than 256 redraws, so none changed.
  * `Client::redraws()` is still a slice, now the latest at most 256;
    `Client::redraw_count()` is the number made in all (0 for the
    terminal client). A frame without changes is not a redraw and is
    not counted.
  * Measured on a release build, 100 000 changing `view.goto` through
    `ctl --batch`: 17.2 MB to 105.7 MB before, 17.1 MB to 18.6 MB
    after. The record explains the growth.
  * The third criterion is met in process, not over the socket: a
    socket run of 50 000 `view.goto` takes 250 s with a debug server
    (0.7 ms each even in release, 70 s for 100 000), too slow for a
    test, and no command shows the record's size. The test drives the
    event loop with 5 000 `view.goto` as `serve --headless` does, and
    asserts the bound and the count
    (`tests/redraw_record.rs`).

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
