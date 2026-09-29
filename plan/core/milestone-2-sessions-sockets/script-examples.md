# Script examples as tests

As a maintainer
I want a handful of bash scripts with expected output, run by CI
so that "bash is a first-class client" stays a fact the build checks,
not a claim in a document.

## Refinement

* `examples/scripts/*.sh`: small, realistic bash scripts using
  `codeless serve --headless`, `codeless ctl` and `codeless run`
  against the fixture corpus from milestone 0 — for example, opening
  a file and printing its outline-equivalent block count, or
  subscribing to events and asserting one arrives after a triggering
  command.
* Each script's expected output is recorded alongside it (for
  example `name.sh` and `name.expected`), and a `cargo xtask scripts`
  sub-task (the placeholder left by `xtask-ci` in milestone 0) runs
  every script and diffs its actual output against the expected file.
* `cargo xtask ci` calls `cargo xtask scripts` as one of its
  sub-tasks, so a script regressing is a CI failure, not something
  noticed later.
* Scripts start their own headless server on a session name unique to
  the test run (to avoid colliding with a developer's own running
  session) and clean it up (`session.close`) at the end, succeeding or
  failing.
* These scripts double as the seed of the scripting guide mentioned in
  `CLAUDE.md`'s Definition of Done ("docs updated where behaviour or
  setup changed"): each script is written to be readable on its own,
  with a comment explaining what it demonstrates, not just to pass.
* Out of scope: exhaustive coverage of every command; four or five
  scripts covering `doc.open`/`doc.text`, `events.subscribe`, `--wait`
  on a job, and `--batch` are enough to prove the mechanism for this
  milestone. Later tracks add their own scripts as they add commands.

## Acceptance criteria

- [ ] `cargo xtask scripts` run against a clean checkout exits 0 and
      reports each script's name as passed.
- [ ] Deliberately editing one script's expected output file to a
      wrong value makes `cargo xtask scripts` fail, naming that
      script.
- [ ] `cargo xtask ci` fails when `cargo xtask scripts` would fail
      (verified by the same broken-expectation fixture as above, run
      through the full `ci` entry point).
- [ ] At least one script exercises `events.subscribe --stream` and
      asserts an event line appears after a triggering command.
- [ ] At least one script exercises a job with `--wait` and asserts
      the final result, not a bare job handle, appears in its output.
- [ ] Running the full script suite twice in a row (simulating CI
      re-runs) succeeds both times, with no leftover socket file or
      session preventing the second run.

## Execution notes

* **Crates:** xtask.
* **Commands:** none (exercises existing commands only).
* **Depends on:** ctl-client, serve-headless, events-over-socket, jobs.
* **Model:** haiku.
