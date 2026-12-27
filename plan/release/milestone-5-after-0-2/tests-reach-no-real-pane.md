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

* **Found by the test writer, 2026-12-27:** it is not only the probes. The random walks in `keys_feed_sequence.rs` have `S` among their keys
  and started a stand-in `tmux` in an ordinary run; the keys `v v S enter` paste into the pane listed first. The viewers of the tests read the
  environment of the process (`SendEnv` in pathlamp-core).
* **Settled after the tests:**
  * `SendEnv` is empty by default; the program installs the lookup of the real environment where it makes its session
    (`term_commands.rs`). So a session that a test or another program makes reaches no pane unless it says so.
  * `bench` and `smoke` of xtask take the names away as well.
  * That each test starts the program by a shared helper is a check of the sources in the tests of the crate pathlamp; running all test
    programs against stand-ins each time costs too much. An explicit `tool=zellij` in a test still needs a fake.

## Acceptance criteria

- [x] A run that `xtask` starts with these names set does not hand them on (test for each kind of run).
- [x] With the names of a pane set and a stand-in `zellij`, `tmux` and `kitten` first on `PATH`, the tests that start the program
      call none of them, but for those that test sending.
- [x] A random walk in pathlamp-tui that presses `S` starts no program.

## Execution notes

* **Crates:** xtask, pathlamp-core (`SendEnv`), pathlamp (where it is installed), tests of pathlamp and pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** opus (writer), opus (implementer).

**As built:** `hostile_home::leave_the_pane` in xtask, for `ci`, `red`, `stress`, `scripts`, `bench` and `smoke`; `common::isolate` in the tests of
pathlamp; `SendEnv` finds nothing unless a lookup is installed, which the program does in `session()` (`term_commands.rs`). For the release notes: a
program that embeds pathlamp-core and sends to panes installs the lookup itself (the doc comment of `SendEnv` has the call).

**Verified 2026-12-27:** 3 red commits proven, 15 tests; the sending tests pass unchanged. Full `ci` at e2ddfd9d: passed. Not covered: a test that
names the tool itself (`tool=zellij`) without a stand-in.
