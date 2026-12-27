# A test never writes in the reader's own panes

As the maintainer who works in zellij while the tests run
I want no test to be able to send text to one of my panes
so that nothing a test wrote is read as my words, by a shell or by an agent.

## Refinement

* **Found 2026-12-27:** text of a random walk came in as input in a pane where an agent waited for its user.
  Most likely the key `S` (send the selection to a pane), pressed by a probe outside the harness; not proven.
* The harness allows the same: `cargo xtask ci` hands its environment on, 71 test files start the real program and
  five of them take the names of zellij away. In a shell started from a pane, `ZELLIJ_SESSION_NAME` and
  `ZELLIJ_PANE_ID` can be there without `ZELLIJ`.
* Settled: the runs that `xtask` starts (`ci`, `red`, `stress`, `scripts`) take away `ZELLIJ*`, `TMUX*` and `KITTY_*`, in the
  place that gives the tests their home (`xtask/src/hostile_home.rs`). A test that wants a pane names a fake or a private
  `tmux -L` itself, as now.
* A test run by hand with `cargo test` is not covered by that: the shared helpers that start the program under a terminal
  take the names away too. The tests in one process (pathlamp-tui) start no program for `S` without a fake:
  look whether that holds, and make it so if not.
* `docs/execution-guide.md` says it for probes: an environment without these names, or a tmux server of its own.

## Acceptance criteria

- [ ] A run that `xtask` starts with these names set does not hand them on (test for each kind of run).
- [ ] With the names of a pane set and a stand-in `zellij`, `tmux` and `kitten` first on `PATH`, the tests that start the program
      call none of them, but for those that test sending.
- [ ] A random walk in pathlamp-tui that presses `S` starts no program.

## Execution notes

* **Crates:** xtask, tests of pathlamp and pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** opus (writer), sonnet (implementer).
