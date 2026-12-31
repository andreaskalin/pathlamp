# Execution guide

Status: proposed 2026-09-27 (Claude, planning session), modelled on the
web-shell execution guide. How the plan under `plan/` is executed. The
Definition of Done lives in `CLAUDE.md`; this document is the working
method around it.

## Roles

* **Orchestrator** — Opus with superpowers, in the main session. Owns
  sequencing, context packing, verification, DoD ticking, commits, and
  all contract decisions.
* **Implementation subagents** — run in **git worktrees**, one story per
  worktree/branch. They implement; they never tick. Each story file
  names a model:
  * `haiku` — mechanical, fully specified work: scaffolding, data
    tables, profile files, documentation.
  * `sonnet` — a well-specified story with clear acceptance criteria.
    The usual default.
  * `opus` — ambiguous design, cross-cutting changes, anything touching
    terminal lifecycle, signals, the socket or sanitising.
* **Architect** — Fable, escalation only; see the policy below. Used
  deliberately, not habitually.

## Before a milestone

**Before a milestone starts, its stories are adjusted against the
code.** A strong model (today Fable) reads each story beside the code
as it now is and adds an "Adjusted" section to each story file: what
already exists, what is stale, corrected criteria, the files the story
touches, and whether it needs split roles. What applies to the whole
milestone goes to the milestone's `notes.md`, beside its story files,
never into the milestone file, which stays a short index. It splits any story over 8 points, notes
stories that can run in parallel, and writes down product or contract
questions with a recommended default, without deciding them. Nothing
is dispatched until the orchestrator has read the result and Andreas
has answered the open questions that block it.

## Story workflow

1. **Context pack.** The orchestrator assembles what the subagent gets:
   the story file + the milestone's goal section and, while the
   milestone is open, its `notes.md` + the track README +
   the contract sections the story touches (`docs/architecture.md`,
   `docs/command-api.md`, `docs/command-signatures.md`) + the research
   file the story cites, if any.
   Never a bare story file.
2. **Plan briefly** (writing-plans skill when the story is
   non-trivial). Such plans are disposable how-documents; they never
   carry product decisions.
3. **TDD loop, inside-out** (test-driven-development skill, Detroit
   school):
   1. Pure function in the library crate, with unit and property tests.
   2. The command that exposes it, tested through
      `dispatch(method, params)`.
   3. Where the story says so, a black-box test over the socket or
      through `pathlamp run`.
   4. Only then the key binding or widget, tested with `keys.feed` and
      `view.render` on the virtual client, or a snapshot.
   The refactor step is part of the loop, not a luxury.
   Each red step is committed on its own, subject `red: …`: the new
   tests and at most stubs so it compiles. The green step and the
   refactor follow in later commits (P40).
   **Rules that are another program's** (git's ignore files, a parser's
   blocks, a terminal's widths) are compared with that program on
   random input from the first red commit on, not after a review.
   **One agent, one step at a time (P129).** The implementer writes one
   failing test, takes it green and refactors before the next. After
   each green it commits a `refactor:` or says in its report why there
   was nothing to refactor. The acceptance criteria are tested at the
   public boundary (the command through dispatch, the rendered screen
   or bytes, the property tests the story names). Risky stories split
   roles; see below.
4. **Verify** (verification-before-completion skill): the orchestrator
   runs `cargo xtask ci --affected main..<branch>` itself — subagent
   claims are not evidence — and `cargo xtask red main..<branch>`,
   which checks out each `red:` commit and requires it to compile and
   fail. `cargo check --workspace --all-targets` proves that the commit
   compiles; then the plain programs and only the chosen test programs
   are built (what shares a name with one comes along and is not run).
   A doc test of the choice that does not compile refuses the commit.
   It runs only the test programs that the commit's files belong to: an integration test for its own
   root file or directory, the unit and doc tests for a file under
   `src/`, and all the tests of the package for any other file of it,
   except that markdown and `proptest-regressions/` outside `src/` and
   `tests/` choose nothing. Where another file of the package chooses, a
   file that the commit adds chooses nothing if it is a helper or
   fixture under `tests/` (no target, in no test's directory, no
   regressions file) or a snapshot under `src/`. A missing or passing
   red commit sends the story back. A run that was killed leaves its checkout in `target/xtask-red`, and
   cargo can take the builds made from it for those of the worktree.
   Before `cargo xtask` commands nothing is needed: `red` clears the
   leftovers, and so do `ci`, its steps that build, and `stress`
   (while the run is alive they stop). Before a plain `cargo test`,
   run `git worktree remove --force target/xtask-red`.
   `--affected` runs fmt, clippy, the docs check and every other ci
   step as usual, but only the tests (and doc tests) of the crates the
   range changes and the workspace crates that depend on them,
   transitively; it prints which crates run and why. It runs
   everything when the range changes any file outside `crates/` except
   `plan/`, `HANDOFF.md` and `CLAUDE.md` (tests read `docs/`,
   `examples/`, `README.md`, `fixtures/` and more, and a new test may
   read a new file; a range of those three alone runs no tests), or a
   crate that more than half of the other workspace crates depend on
   (today `pathlamp-text` and `pathlamp-model`). A file moved counts at
   both its old and its new path.
   The full suite (`cargo xtask ci`) runs on `main` before every
   push, and in GitHub's daily run; a story branch gets it only when
   `--affected` says everything. The daily run skips its check jobs when
   an earlier run of the same commit has passed (every job a publish
   needs, so not `macos-arm64`), and then runs only `cargo deny check`,
   whose answer can change without a commit. A run on a tag, on a pull
   request or by hand (`gh workflow run ci`) is always full. Agents run the tests of the crates they touch (`cargo test -p <crate>`, and the
   `pathlamp` binary's tests when they change a command), fmt and
   clippy; they do not run `cargo xtask ci`. A story sent back is
   verified again.
   **A story branch may be tested on GitHub** (P141), best in the evening,
   when the developer's machine is turned off: `git push origin
   <branch>:refs/heads/test/<story>`, then `gh workflow run ci --ref
   test/<story>`, and `git push origin --delete test/<story>` when the
   run has been read. Some 2.5 hours; at most three at once, since few
   Macs are given to one account. It finds what fails on other systems; a time
   limit missed on a slow runner is looked at, and the suite here
   decides before the merge. **Never a branch with a security fix that
   is not released**: whoever reads the branch reads the fault.
   So look first at `git log origin/main..<branch>`: when it lists commits
   that came in with `main`, `main` is pushed before the branch is.
   **Stress** (`cargo xtask stress`: the timing-sensitive tests, ten
   times, pinned to one CPU) runs once a week on `main`, in the
   daytime, and for a story that adds or changes threads, the main
   loop's scheduling or timeouts. A fast machine wins every race; the
   hosted runners do not, and phase 1's lost-resize bug was found
   there first. Measured 2026-12-15: about 24 runs of 2.5 hours found
   five flaky tests and no product bug, so it is not run per story by
   default.
5. **Review**: code-review pass on the diff before merge. Once a day,
   an opus review of the day's merges as a whole; its findings become
   bug stories. Reviews are the cheapest source of product bugs
   (twenty, 2026-10 to 2026-12).
6. **DoD checklist** (`CLAUDE.md`), tick the story checkbox, merge the
   worktree, commit.

Milestone end: run `cargo mutants` on the milestone's changed files
and read the surviving mutants (a survivor in new code is a missing
test, fixed before the tick); run the demo from the milestone header
(scripted as a snapshot or PTY test where possible), show Andreas,
tick the milestone in the track README. Mutants and demo results go to
the milestone's `notes.md`.

**Split roles** (P129): only a story that touches sanitising, layout's
source mapping or the main loop is done by two agents. The first
writes only the acceptance `red:` commits, a batch if it likes: they
are the specification. The orchestrator runs `cargo xtask red` on
them. The second implements on the same branch, takes them green one
at a time and may not change them (the orchestrator checks with
`git diff <last red>..HEAD -- '*/tests/*'` and the writer's test
modules); it may add `red:` unit tests of its own for internals.
Between 2026-12-16 and 2026-12-29 every story with behaviour was split
(P100), so many story files say "Split roles (P100)". In a story not
yet started that line holds only if the story is risky as above. A
story whose acceptance tests are already written goes on as it began.

## Pacing

The orchestrator does not stop between stories to wait for Andreas.
After a report it goes on with the next story in the queue, and stops
only for a decision that is his (a contract, behaviour he sees, an
open question in a story). Measured 2026-12-15: waiting for a
"continue" took 2.5 of 9 hours.

## Test levels

| Level | Tool | Used for |
|---|---|---|
| Unit and property | `cargo test`, `proptest` | Pure crates |
| Command | In-process `dispatch` | Every command; the main body of tests |
| Black box | The real binary: `pathlamp run`, or `serve --headless` with `ctl` | Framing, discovery, exit codes, events, jobs |
| Script | `examples/scripts/*.sh` with expected output | Proof that bash is a first-class client |
| Screen | `view.render` on the virtual client; ratatui `TestBackend`; `insta` snapshots | Layout and widgets |
| Terminal | The PTY harness (`pathlamp-ptytest`) | Lifecycle, suspend, resize, queries, escape output |
| Multiplexer | `cargo xtask mux-smoke`: the ignored tests of `crates/pathlamp/tests/mux_smoke.rs` in real tmux and zellij sessions, at pinned versions; the CI job `multiplexer-smoke` | The primary chain |

Test commands, not keys. A key binding gets one test that it maps to
the right command; the behaviour is tested on the command.

Determinism rules for screen and terminal tests: fixed size, explicit
environment (`TERM`, `COLORTERM`, `LANG=C.UTF-8`, `TZ=UTC`, `HOME` in a
temp directory), `--no-query`, wait for a screen predicate and never
sleep, no wall-clock content in the UI.

Whatever runs the program or its tests outside the harness (a probe of
a review, a random walk, a measurement, `cargo test` by hand) runs with
no `ZELLIJ*`, `TMUX*` or `KITTY_*` variable, or in a tmux server of its
own (`tmux -L`): the key `S` sends to the panes these name, and what
arrives in a pane is taken for the words of the person at it. Its home
is a directory of its own, set before anything else runs and with the
script stopping at the first error (`set -eu`); a setting for git goes
in a file named by `GIT_CONFIG_GLOBAL`, never through
`git config --global`.

Budgets: a test that times something asserts a bound loose enough for
a debug build on a loaded machine, and runs in `cargo xtask ci`. The
test step there runs the test executables several at a time (a quarter
of the CPUs it may use), and then the timing tests one at a time, after
the rest: a test file whose name ends in `_budget` is one, and other
timing tests are listed by name in `xtask/src/runner.rs`. A new timing
test is named or listed so. What a test compares, the short run and the
long one or the work and its reference, is measured in turns, the
fastest of each counting, with `test-support/in_turns.rs`; where the
work is all on the test's thread, in that thread's time on the CPU
(`test-support/thread_time.rs`, Linux; wall time elsewhere), since under
a steady load a long run is never as undisturbed as a short one. A bound
in milliseconds with less than a second to spare takes the fastest of
some runs too. The runner passes those tests `--show-output`,
so what a passing one prints (its measurements) is in the CI log. `cargo xtask bench` runs those tests on their own and
prints what they measured: the search budget
(`crates/pathlamp-core/tests/search_budget.rs`), then the start-up
budget (`crates/pathlamp/tests/startup_budget.rs`) on a release build,
where its bound is 200 ms (`PATHLAMP_BENCH_FIRST_FRAME_MS`), with the
conditions it ran under, and the turn that weaves found links into a
50 000-line document (`crates/pathlamp-tui/tests/implicit_links_budget.rs`)
on a release build, where its bound is one frame, 16 ms
(`PATHLAMP_BENCH_WEAVE_MS`). The targets are measured, not asserted.
`cargo xtask gen-large --kind markdown|rust --bytes 102400` writes the
start-up budget's files for a look by hand.

## Rules

* **8 points is a hard story ceiling.** If a story proves larger during
  execution: stop, split it, update the plan.
* **Contracts are orchestrator territory.** Subagents never extend the
  command API, the document model, the crate dependency table or the
  hard rules in `CLAUDE.md` to solve their story — fail loudly and
  report up.
* **Story order within a milestone is dependency order.** Do not
  parallelise stories that touch the same crate.
* **Commands live in `pathlamp-core/src/commands/<namespace>.rs`**, one
  file per namespace, owned by the track that owns the namespace. The
  registration list in `commands/mod.rs` is the only shared file; a
  one-line addition there is expected and is not a conflict.
* **Profiles are data.** A story that adds a command adds its default
  bindings to the shipped profile files in the same change, and the
  keymap lint must still pass.
* **⚠️ markers are human dependencies** (licence choice, hosting,
  accounts, acceptance on the real terminal chain). Read milestone
  headers for ⚠️ *before* starting the milestone and surface them to
  Andreas immediately.
* **Context budget**: track README + story + contract sections is
  almost always enough. Never load the whole plan into an execution
  session.
* **New dependencies** need a line in `THIRD-PARTY.md` and must pass
  `cargo deny check`. A dependency with a licence outside the allow-list
  is an escalation, not a judgement call.
* **Before executing a track planned long ago**, skim its stories
  against what has been built since; adjusting a stale story is cheaper
  than implementing it.

## Acceptance on the real chain

Automated tests cannot cover Andreas's everyday stack end to end:
kitty → Eternal Terminal → zellij → bash. Milestones that change
terminal behaviour carry a short manual checklist in their header. The
orchestrator prepares the build and the checklist; Andreas runs it.

## Escalation policy (architect / Fable)

Escalate when — and only when:

1. a story appears to require a **contract change**;
2. **systematic-debugging has run and two fix attempts** on the same
   bug have failed;
3. **security-sensitive design** is touched (sanitising, the socket,
   external commands, the web client);
4. a story needs **redesign**, not just mechanical splitting;
5. a dependency's **licence** is outside the allow-list.

The brief must be self-contained (the architect has no session
context): symptom or question, what was tried, files involved, the
constraint that makes it hard, and the decision being asked for. The
architect returns a decision with reasoning; the orchestrator executes
it.
