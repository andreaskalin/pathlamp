# Answers that arrive later

As a reader
I want the name-based answer at once and the better one when an
external tool has given it
so that I am never kept waiting for a program codeless had to start,
and still get its answer in the same list without asking twice.

## Refinement

* Split from provider-interface on 2026-10-28: the merge of answers
  that are there is one mechanism, an answer that comes after the
  command has returned is another, with the jobs framework and the
  viewer in it.
* A provider that has to start a program (codegraph; a language
  server in milestone 4) answers `Later` in a session with a main
  loop: the command returns at once with what the lower tiers have,
  `complete: false`, and the job's handle in the result (`job`,
  `state: "running"`, question 2 of the milestone), so `job.wait`,
  `codeless ctl --wait` and the tui's re-ask work with no new
  command. Under `codeless run`, which has no loop, the provider runs
  in the calling thread with its timeout and the answer is complete.
* When the job ends `done`, its completion hook (`Jobs::when_done`,
  on the main thread) merges the provider's answer with what was
  answered before, exactly as provider-interface merges answers that
  were there at once, and publishes `sym.upgraded` with `command`,
  `query` and the full `result` as the command would return it now.
  The job's own result is that same result, so `--wait` prints it.
* In the viewer, the re-ask after `sym.index`
  (`crates/codeless-tui/src/indexing.rs`) is generalised: an answer
  that names a job is noted, and when that job's `sym.finished`
  arrives the command is asked again, which replaces the results
  document; the message names the source (`codegraph: 2 callers`).
  A single candidate that was followed is never followed again.
* A second query while the job runs cancels it; a job whose provider
  fails (the program is missing, exits non-zero, times out, prints
  what is not JSON) ends with no answer and no error to the reader:
  the lower tier's answer stands, and the reason goes to the job's
  result as `failed` text for `job.status`.
* Out of scope: the providers themselves (tags answers at once;
  codegraph is the first `Later` provider), a progress event during a
  provider's run.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The jobs framework (`crates/codeless-core/src/jobs/mod.rs`):
    `Jobs::spawn(command, work)` returns a `Handle { job, state }`,
    `when_done(number, hook)` runs a hook on the main thread when the
    job is collected (used by the highlighting job to store symbols
    and publish `sym.upgraded`, and by `sym.index` to install the
    index), `cancel`, `has_loop` (true in a session with a main loop,
    false under `codeless run`), and `handle_job(result)` which needs
    `job` and `state` in a result. The framework publishes
    `sym.finished` for a job whose command is `sym.*`.
  * The precedent for "answer now, better later":
    `sym.definition`'s `ensure_index` (the first call starts
    `sym.index`, answers from the open documents, `complete: false`),
    and the tui's `indexing.rs` (`Asked`, `note`, `due`, `keys_ran`,
    `reask`), which re-asks `sym.definition` or `sym.references`
    after `sym.finished` and shows `indexed: N definitions`. The
    generalisation: `Asked` records the job named in the answer (not
    only the last `sym.index` job), and `reask` runs for
    `sym.callers` and `sym.callees` too.
  * `sym.upgraded`'s shape (`docs/command-signatures.md`: `command`,
    `query`, `result`) and its one publisher so far, the highlighting
    job's hook in `highlight.rs`.
* **What the story needs decided:** question 2 (the result as a job
  handle) and question 11 (the viewer's re-ask) of the milestone.
* **Files touched:** `crates/codeless-core/src/commands/sym.rs` (the
  `Later` path: the job, the handle in the result, the hook that
  merges and publishes), `commands/providers.rs` (a provider's run as
  work for a job; the synchronous run under `codeless run`),
  `tests/sym_later.rs` (new: a double that answers `Later` through a
  job with a hold, as `Session::hold_highlighting` holds the
  highlighting job); `crates/codeless-tui/src/indexing.rs` (the job
  from the answer, the message), `tests/sym_reask.rs` or the existing
  re-ask tests (a case for a tier 2 job); `crates/codeless/tests/ctl.rs`
  (`--wait` on such a result).
* **Split roles:** none by the triggers; jobs and threads: the
  orchestrator runs `cargo xtask stress` before merging.
* **Points:** 3.
* **Model:** opus.

## Adjusted (2026-11-15)

Re-checked against the code after ext 1 (job follow-ups) and code 5.
The 2026-10-28 section holds except:

* **Stale.**
  * "Its completion hook (`Jobs::when_done`) merges and publishes":
    a `Done` hook gets no registry and cannot change the job's
    result. Since ext 1 there is `Jobs::after(number, FollowUp)`
    (`crates/codeless-core/src/jobs/mod.rs`): the follow-up runs on
    the main thread with the registry and the worker's result, and
    what it returns is the result the job finishes with; it is
    dropped for a cancelled job and not run for a failed one. So:
    the worker returns the provider's hints, the follow-up merges,
    locates, builds the command's result, publishes `sym.upgraded`
    and returns that result. `job.wait` and `--wait` (`handle_job`
    in `crates/codeless/src/ctl.rs` and `main.rs`) need no change.
  * The follow-up needs the command's answer without the jump:
    `definition_of` and `references` in `commands/sym.rs` are split
    into computing the result and applying it (the jump, the
    results document made current). No behaviour changes.
  * The re-ask must not start a second program. The slot keeps the
    finished answer of the last tier 2 job per root; the same query
    asked again takes it, once, and starts nothing; any other query
    for the root drops it.
  * A provider that fails ends its job `done`, not `error`: the tui
    shows a failed job's message
    (`crates/codeless-tui/src/indexing.rs`), and the story wants no
    error to the reader. The job's result is the answer as it
    stands with `failed: "<reason>"` beside it.
  * Two jobs can run for one answer: `sym.index` (the first call
    for a root) and the tier 2 job. The result's `job` names the
    tier 2 job; `complete` is false while either runs; the tui
    asks again after each. `awaited_job` (`indexing.rs`) finds the
    index job from `job.list` today and keeps doing so.
  * `noted_answer` and `say` in `indexing.rs` know only
    `sym.definition` and `sym.references`, and say `indexed: N …`;
    for a tier 2 job the message names the `source` of the new
    result.
  * Nothing at tier 1 while the tier 2 job runs: question 13 of the
    milestone's notes.
* **Files touched now:** `crates/codeless-core/src/commands/sym.rs`,
  `commands/providers/mod.rs`, `tests/sym_later.rs` (new);
  `crates/codeless-tui/src/indexing.rs`, `tests/reask_later.rs`
  (new, beside `reask_after_indexing.rs` and `reask_not_found.rs`);
  `crates/codeless/tests/ctl.rs`. `jobs/mod.rs`, `runtime.rs` and
  the tui's event loop are not edited: if one must be, stop and
  report.
* **Criteria:** the first and third are reworded, one is added.
* **Split roles:** none by the triggers (the main loop's code is not
  touched; a follow-up is the mechanism user commands already use).
  `cargo xtask stress` before merging.
* **Points 3 → 5:** the split of answer and jump, the kept answer
  and the two-job rule are new. **Model:** opus.

## As built (2026-12-06)

* **`codeless-index`, `provider.rs`:** `Provider::later(query) ->
  Result<Vec<Hint>, String>`, a provided method (default: finds
  nothing): the run that `Answer::Later` announces, blocking, with the
  provider's own time limit; an error is the reason for `failed`.
* **Core, `commands/providers/mod.rs`:** `Providers::ask(query, now)`
  gives each provider's `Said` (`Found` or `Later`); with `now` (no
  main loop) a `Later` provider runs in the calling thread and a
  failure finds nothing. The slot keeps the finished answer of the
  last later job per root (`keep`, `take`: once, any other query for
  the root drops it) and the running later job with its root and
  query. `run_later` is the worker's run; reasons are
  `<provider>: <reason>`, joined with `; `.
* **Core, `commands/sym.rs`:** `symbols_named` takes the registry
  (so a job follow-up can call it) and `Later::Take` (a command) or
  `Later::Ran(hints)` (the follow-up). `definition_of` is split into
  `definitions` (compute) and `follow` (the jump). `start_later`
  spawns a `sym.definition` job, so `sym.finished` is published; the
  follow-up (`Jobs::after`) keeps the answer, recomputes, publishes
  `sym.upgraded` (`command`, `query: {name}`, `result`) and returns
  the result; when every provider failed, nothing is kept or
  published and the result is the answer as it stands with `failed`.
  The result carries `job` and `state` while the job runs, `complete`
  false. **Added beyond the criteria:** the same query while its later
  job runs gets that job's handle and starts nothing (otherwise the
  viewer's re-ask after `sym.index` would restart the program);
  another query cancels it. Question 13 as (a): 1001 `sym.not_found`
  with `job` beside `complete` in its data. Only `sym.definition`
  starts a later job; `sym.references` and `sym.search` take or drop
  the kept answer but start nothing.
* **Tui, `indexing.rs`:** `Asked` waits for a list of jobs (the index
  job from `job.list`, and the job the answer names) and records
  `followed`. A later job done gives `Due::Upgrade` (ask again; the
  message is `<source>: N definitions` / `N references`), or
  `Due::Tell` when the answer's one candidate was jumped to (no
  re-ask, no jump), or nothing when its result has `failed`. After a
  re-ask the noted answer's place moves with the reader, so the other
  job's end asks again.
* **Tests:** `crates/codeless-core/tests/sym_later.rs` (criteria 1 to
  4, the kept answer, cancel, same-query attach),
  `crates/codeless-tui/tests/reask_later.rs` (criterion 5);
  `codeless-tui` gained dev-dependencies on `codeless-index` and
  `codeless-model` for the double.
* **Not done: criterion 6** (`codeless ctl ... --wait` against a served
  session with the double). `crates/codeless/tests/ctl.rs` runs the
  real binary, which has no way to take a test double; a served
  session gets a later provider only with codegraph-provider (a stub
  `codegraph` on `PATH`). `--wait` itself needs nothing new
  (`handle_job` sees `job` and `state`). Proposed: move the criterion
  to codegraph-provider, whose own criterion already covers it.
* **Left open:** the tui's `not indexed yet: there may be more
  definitions` (`front_end.rs`, `FOLLOWED_UNINDEXED`) is also shown
  for a followed answer that waits only for a later job; the words
  are then wrong about the index. `docs/command-signatures.md`'s
  `sym.definition` row does not yet name `job`, `state` and
  `complete`, nor `job` in 1001's data: a contract text for the
  orchestrator.

## Acceptance criteria

- [ ] A test double provider at tier 2 that answers `Later` and
      completes through a held job: in a session with a loop,
      `sym.definition name=<n>` returns tier 1's candidates,
      `complete: false`, `job` and `state: "running"`; `job.wait` on
      it returns the full result with the double's candidates and
      `source` naming the double; `sym.upgraded` was published once
      with `command: "sym.definition"`, the query and that result.
      Asking the same query again gives that answer and the double
      is not asked a second time.
- [ ] Under `codeless run` (no loop) the same double answers in the
      calling thread: the result is complete, has no `job`, and
      names the double in `source`.
- [ ] A double whose job fails (an error result, or a timeout) leaves
      the tier 1 answer as it is: no `sym.upgraded`, no error to the
      reader, the job `done`, and the reason as `failed` in
      `job.status`'s result.
- [ ] With no index of the root and a double that answers later, the
      first `sym.definition` starts both jobs, names the double's in
      `job`, and is `complete: false` until both have finished; a
      name tier 1 does not have is answered as question 13 decides.
- [ ] On the virtual client, `g d` on a name the double answers later
      for shows tier 1's list, then, when the job finishes, the
      replaced list and a status message naming the double and the
      count; a single tier 1 candidate that was jumped to is not
      jumped from again.
- [ ] ~~`codeless ctl sym.definition name=<n> --wait` against a served
      session with the double prints the upgraded result.~~ Moved
      2026-12-06 to codegraph-provider: the binary cannot load a test
      double; the first real later provider (a stub `codegraph` on
      `PATH`) is that story's, and `--wait` needs no change.

## Execution notes

* **Crates:** codeless-core (`commands/sym.rs`, `commands/providers.rs`),
  codeless-tui (`indexing.rs`).
* **Commands:** none new (`sym.definition`, `sym.references`,
  `sym.search`, and later `sym.callers`, `sym.callees`, may carry
  `job` and `state`).
* **Depends on:** provider-interface.
* **Model:** opus.
