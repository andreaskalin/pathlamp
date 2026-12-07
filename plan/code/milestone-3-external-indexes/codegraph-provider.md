# Using codegraph

As a reader
I want codeless to use a `.codegraph/` index my project already has
so that a project someone already ran codegraph against gets richer
navigation, including callers and callees, without codeless needing to
understand its database.

## Refinement

* A Tier 2 `Provider` in `codeless-index` that detects a `.codegraph/`
  directory at the project root and shells out to the `codegraph`
  command line with `--json` — `query`, `callers`, `callees`, `node`,
  `files`, `status` (`docs/research/code-intelligence.md`, section 4)
  — never by opening `.codegraph/codegraph.db` directly.
* Deliberate, not a placeholder: reading the SQLite file would need a
  bundled C library (`rusqlite`), breaking the no-C-dependencies
  default build, and would bind this project to a schema that has
  already moved from version 4 (installed on Andreas's machine) to
  version 9 upstream. Going through the CLI makes codegraph's own tool
  responsible for its schema.
* codegraph bundles its own Node runtime, so each invocation's
  start-up cost is unverified in the research (CNV). Measuring it —
  enough invocations for a stable wall-clock figure — is part of this
  story, and decides whether later stories need a persistent
  subprocess or per-query spawning suffices.
* Detection is presence of `.codegraph/` plus a working `codegraph`
  binary on `$PATH`; absence of either means no answers registered,
  Tier 1 (and, if present, `tags-provider`) still works.
* `codegraph query --json` maps onto this provider's
  `sym.definition`/`sym.references`/`sym.search` answers; `callers`
  and `callees` are stored for `call-hierarchy` to expose.
* Out of scope: any write access to `.codegraph/` (codeless never
  triggers a scan or update).

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The installed command line (codegraph 0.7.4, checked 2026-10-28):
    `codegraph query <search> --json [--path <root>] [--limit N]
    [--kind K]`, `codegraph status --json [path]`, `codegraph files
    --json`. **No `callers`, `callees`, `node` or `impact`** (question 1
    of the milestone, ⚠️). `query` returns a JSON array of
    `{node: {id, kind, name, qualifiedName, filePath, language,
    startLine, endLine, startColumn, endColumn, docstring, signature,
    visibility, ..., updatedAt}, score}`; it is fuzzy (an exact name
    scores about 99), `filePath` is relative to the project, and
    `startLine`/`startColumn` are the node's start, not the name's,
    so the hint's column is unknown and `locate` finds the name on
    the line. Measured: 0.07 s wall per invocation on this
    repository, `status` and `query` alike. The story's timing
    criterion stays as a test that records the figure for the stub
    and the real binary when present, with no threshold.
  * `kind` to the vocabulary: `function` → `function`, `method` →
    `method`, `struct`, `enum`, `class` → `class`, `trait`,
    `interface` → `interface`, `type_alias` → `type`, `variable` →
    `variable`, `enum_member`, `constant` → `constant`, `module`,
    `namespace` → `module`; `file`, `import` and anything else are not
    symbols and are dropped. Written as a table in `codegraph.rs`
    with a test; a kind seen on another language's project joins it
    when seen.
  * Running the program: `codeless_platform::spawn::run` from ext 1
    (question 12): the argv is `["codegraph", "query", name, "--json",
    "--path", root, "--limit", "200"]`, no shell, stdin closed, stdout
    captured (1 MiB cap), a 5 s timeout then kill (question 8).
    `name` reaches the argv only when it is an identifier
    (`[A-Za-z0-9_]+`); anything else is no tier 2 answer. The program
    is looked up on `$PATH` only, never in the project.
  * Detection: `.codegraph/` in the project root (`project_root`, as
    `sym.index` roots) and `codegraph` found on `$PATH` (`which`-like
    search of `PATH` in `codeless-platform`, which `nav.external_command`
    does not have; a small function `spawn::find_program(name)`,
    portable through `std::env::split_paths`). Absence of either
    means no provider for that root and no child process ever.
  * The JSON parsing is pure, in `codeless-index/src/codegraph.rs`:
    `parse_query(text) -> Result<Vec<Hint>, String>` with
    `serde_json`, tolerant of unknown fields and of a node without a
    kind it knows (dropped); a parse error is the provider's "no
    answer" with the reason for `job.status`.
  * `Later`: in a session the run is a job (later-answers); under
    `codeless run` it runs in the calling thread.
* **What the story got wrong or left open.**
  * "`query`, `callers`, `callees`, `node`, `files`, `status`": only
    `query`, `status` and `files` exist on the command line. If
    question 1's upgrade gives `callers`/`callees`, this story adds
    their parsing and call-hierarchy exposes them; if not, this
    provider answers `None` to `Callers` and `Callees` and
    call-hierarchy's tier 2 criteria are dropped there.
  * "Measuring decides between a persistent subprocess and per-query
    spawning": decided by the measurement above, per query.
  * The research's `--json` on `files` and `status` is not needed by
    any `sym.*` command; `status` is read once per root for "As
    built" and for staleness's fallback only.
  * `updatedAt` per node (milliseconds since the epoch) is the index
    time staleness uses; the provider keeps it on each hint.
  * The stub for tests is a `#!/bin/sh` script written into a
    temporary directory put first on `PATH` for the child only
    (`crates/codeless/tests/clip_policy.rs` shows the pattern of a
    temporary `PATH`), printing fixed JSON, or garbage, or sleeping
    past the timeout, or exiting non-zero, by its arguments.
* **Files touched:** `crates/codeless-index/src/lib.rs`, `codegraph.rs`
  (new: `parse_query`, the kind table, the argv builder as a pure
  function), `tests/codegraph.rs` (new);
  `crates/codeless-platform/src/spawn.rs` (`find_program`; `run` if
  ext 1 has not landed, question 12); `crates/codeless-core/src/commands/providers.rs`
  (detection per root, the provider over `spawn::run`, the job),
  `tests/sym_codegraph.rs` (new: the stub scripts, through
  `dispatch` and a served session); `crates/codeless/tests/sym_definition.rs`
  (a `codeless run` case with the stub); `docs/configuration.md` (a
  section "codegraph": what is run, with which arguments, the
  timeout, that `.codegraph/` is never written, `source: "codegraph"`).
* **Split roles:** none by the triggers. A child process with the
  reader's authority: the orchestrator reviews the diff with the
  security notes of the milestone (argv fixed, the name an
  identifier, `$PATH` only, the caps, the timeout and the kill) and
  runs `cargo xtask stress` before merging.
* **Points:** 5, unchanged (the callers parsing left out balances
  `find_program`, the kind table and the stub scripts).
* **Model:** sonnet.

## Adjusted (2026-11-15)

Re-checked against the code after ext 1, and against the installed
codegraph, which is 1.6.2 (`codegraph --version`; 0.7.4 on
2026-10-28). The 2026-10-28 section holds except:

* **Stale.**
  * The command line has `callers`, `callees`, `impact`, `node` and
    `explore` now. Their parsing is call-hierarchy's, which has the
    commands to test it through; until then this provider answers
    `None` to `Callers` and `Callees`.
  * `query --json`, run on this repository today: the same array of
    `{node, score}`, each node also with `isExported`, `isAsync`,
    `isStatic`, `isAbstract`, `returnType`. A cut-off list adds a
    line on stderr (`Results truncated at N`), no match is `[]`,
    and a project with no index prints `✗ CodeGraph not initialized
    in <path>` on stdout; all three exit 0, so only the parse says
    whether there is an answer. `--limit 200` on `dispatch` gave
    183 nodes, 56 of that exact name, exact names first.
  * Timing: 0.15 to 0.25 s wall for `status` and `query` today
    (1.6.2, a database of 82 MB, the machine busy), not 0.07 s. The
    conclusion stands: per query, as a job, 5 s timeout.
  * Kinds in this repository's index now: also `class`, `constant`,
    `interface`, `namespace` (in the table already) and `field`,
    `property` (new: both → `variable`).
  * Running the program: `spawn::run(RunSpec)` and
    `spawn::resolve(program, home, path)` exist
    (`crates/codeless-platform/src/spawn.rs`, ext 1). There is no
    `find_program` to write and question 12's fallback is moot:
    **`codeless-platform` is not touched.** `resolve` with no home
    finds a bare name in the absolute directories of `PATH` only.
    The `RunSpec`: stdin `Closed`, both streams `Capture`, `limit`
    1 MiB, `own_group: true`, and an environment without the user
    commands' context (no `CODELESS_SOCKET`), plus what question 14
    decides.
  * The wait in slices, with the kill on cancel and on the timeout,
    is `start` in `crates/codeless-core/src/commands/user.rs`. Share
    that loop (a small function both call) instead of a second copy.
  * The stub pattern is `crates/codeless-core/tests/user_commands.rs`
    (`#![cfg(unix)]`, `program(name, body)` writing a `#!/bin/sh`
    file), not `clip_policy.rs`.
  * `updatedAt` is not kept here: `Hint` has no field for it until
    staleness adds `indexed_at`.
  * "`.codegraph/` is never written": by codeless. codegraph itself
    keeps a write-ahead log there and, under an agent, a daemon
    (`daemon.pid`, `daemon.sock`, `daemon.log`). The documentation
    says that codeless writes nothing there and starts no scan. See
    the ⚠️ in the milestone's notes.
  * On Windows npm installs `codegraph.cmd`, which `resolve` does not
    find (no `PATHEXT`): question 15.
* **Files touched now:** `crates/codeless-index/src/lib.rs`,
  `codegraph.rs` (new), `tests/codegraph.rs` (new);
  `crates/codeless-core/src/commands/providers/codegraph.rs` (new),
  `providers/mod.rs` (one line), `commands/user.rs` (the shared
  wait), `tests/sym_codegraph.rs` (new);
  `crates/codeless/tests/sym_definition.rs`; `docs/configuration.md`.
* **Criteria:** the first, fourth and sixth are corrected.
* **Split roles:** none; the orchestrator's review and
  `cargo xtask stress` as on 2026-10-28.
* **Points 5 → 4:** nothing to add to the platform; the callers'
  parsing is call-hierarchy's. **Model:** sonnet.

## Acceptance criteria

- [x] A fixture project with a `.codegraph/` directory and a stub
      `codegraph` script on `$PATH` that prints fixed `query --json`
      output answers `sym.definition name=<fixture name>` with that
      output's nodes located in their files, `source: "codegraph"`,
      the stub having been called with `query`, the name, `--json`,
      `--path`, the root, `--limit` and `200`, and nothing else, with
      no `CODELESS_SOCKET` in its environment (and what question 14
      decides); a `name` that is not an identifier never reaches the
      stub.
- [x] A project with `.codegraph/` present but no `codegraph` on
      `$PATH` answers from tier 1 with no error and no child process;
      a project with no `.codegraph/` directory the same, whatever is
      on `$PATH`.
- [x] In a served session the stub's answer comes as a job
      (later-answers): the result carries `job` and `state`,
      `job.wait` gives the located candidates, `sym.upgraded` is
      published; under `codeless run` the answer is complete at once.
- [x] A timing test runs the stub twenty times and prints the mean
      and the spread of one invocation; "As built" records it and the
      real binary's figure on this repository (0.07 s on 2026-10-28
      with 0.7.4; 0.15 to 0.25 s on 2026-11-15 with 1.6.2).
- [x] Output that is not JSON, JSON of another shape, a non-zero exit,
      and a stub that sleeps past the timeout each leave the tier 1
      answer in place without a panic or an error to the reader, the
      reason readable in `job.status`; the timed-out child is killed
      (no process of the stub remains).
- [x] The kind table maps every kind seen on this repository's index
      (`class`, `constant`, `enum`, `enum_member`, `field`,
      `function`, `interface`, `method`, `namespace`, `property`,
      `struct`, `trait`, `type_alias`, `variable`) to the vocabulary
      and drops `file` and
      `import`; a kind not in the table is dropped, not passed
      through.
- [x] `codeless ctl sym.definition name=<n> --wait` against a served
      session with the stub `codegraph` prints the upgraded result
      (moved here from later-answers on 2026-12-06).

## Execution notes

* **Crates:** codeless-index (`codegraph.rs`), codeless-core
  (`commands/providers/codegraph.rs`, `commands/user.rs`).
* **Commands:** none (registers as a provider behind existing `sym.*`
  commands; `sym.callers`/`sym.callees` are exposed by
  `call-hierarchy`, if question 1 gives them a source).
* **Depends on:** provider-interface, later-answers; ext/milestone-1
  user-commands for `spawn::run` (question 12).
* **Model:** sonnet.

## As built (2026-12-07)

* Answers `Definitions` of an identifier only (`Later`); `References`
  and `Search` are `None`, since `codegraph query` gives definitions.
* The child runs with the context variables removed and
  `DO_NOT_TRACK=1`, output capped at 1 MiB, 5 s, then its group is
  killed. `job.cancel` does not kill it (the provider interface has no
  cancel flag); it ends at the timeout at the latest.
* `commands/user.rs`: the wait loop is `wait_for(running, deadline,
  cancelled)`, shared by `await_program` and the provider.
* The `ctl --wait` case (criterion 7) and the binary-level case of
  criterion 2 were written after the implementation: no red commit.
* Tests use a stub `codegraph` only; the real one was not run, so the
  timing figure of 2026-11-15 (0.15 to 0.25 s, 1.6.2) stands.
* Verified by the orchestrator: ci, clippy (both feature sets), deny,
  red 2 of 2, stress 10 of 10.
