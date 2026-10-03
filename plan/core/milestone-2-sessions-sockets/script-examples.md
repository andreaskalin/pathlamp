# Script examples as tests

As a maintainer
I want a handful of bash scripts with expected output, run by CI
so that "bash is a first-class client" stays a fact the build checks,
not a claim in a document.

## Refinement

* `examples/scripts/*.sh` (the directory does not exist yet): small,
  realistic bash scripts using `codeless serve --headless`,
  `codeless ctl` and `codeless run` against the fixture corpus from
  milestone 0 — for example, opening a file and printing its block
  count, or subscribing to events and asserting one arrives after a
  triggering command.
* Each script's expected output is recorded alongside it (`name.sh`,
  `name.expected`). `cargo xtask scripts` already exists as a stub that
  prints "no scripts yet" and is already in `cargo xtask ci`'s order;
  this story replaces the stub. It builds the binary first, runs every
  script and diffs actual output against the expected file, with a
  timeout per script so a hung server fails the run rather than CI.
* Each script starts its own headless server with `XDG_RUNTIME_DIR`
  pointed at a fresh temporary directory (unique per run, short enough
  for `sun_path`, no collision with a developer's own session) and
  cleans it up with `session.close` in a trap, succeeding or failing.
* Scripts double as the seed of the scripting guide: each has a comment
  saying what it demonstrates.
* Out of scope: exhaustive coverage. Four or five scripts covering
  `doc.open`/`doc.text`, `events.subscribe`, `--wait` on a job
  (against a build that registers the test job, or skipped with a clear
  note), `--batch`, and `doc.open` then `view.render`. Later tracks add
  their own.

## Acceptance criteria

- [x] `cargo xtask scripts` on a clean checkout exits 0 and reports
      each script's name as passed.
- [x] Editing one expected file to a wrong value makes `cargo xtask
      scripts` fail, naming that script.
- [x] `cargo xtask ci` fails when `cargo xtask scripts` would fail
      (same broken-expectation fixture, through the full `ci` entry).
- [x] At least one script exercises `events.subscribe --stream` and
      asserts an event line appears after a triggering command.
- [x] The job script is not written yet: no shipped command starts a
      job (the test job is never shipped, P19). search 2, tree-search,
      adds a `--wait` script with its first real job. The suite's
      report says so.
- [x] At least one script opens a document and prints `view.render`.
- [x] A script whose server hangs fails by timeout, and leaves no
      process or socket behind.
- [x] Running the suite twice in a row succeeds both times, with no
      leftover socket file or session.

## Execution notes

* **Crates:** xtask.
* **Commands:** none (exercises existing commands only).
* **Depends on:** ctl-client, events-over-socket, jobs,
  view-follows-session.
* **Model:** sonnet.
