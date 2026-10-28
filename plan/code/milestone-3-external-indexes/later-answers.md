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

## Acceptance criteria

- [ ] A test double provider at tier 2 that answers `Later` and
      completes through a held job: in a session with a loop,
      `sym.definition name=<n>` returns tier 1's candidates,
      `complete: false`, `job` and `state: "running"`; `job.wait` on
      it returns the full result with the double's candidates and
      `source` naming the double; `sym.upgraded` was published once
      with `command: "sym.definition"`, the query and that result.
- [ ] Under `codeless run` (no loop) the same double answers in the
      calling thread: the result is complete, has no `job`, and
      names the double in `source`.
- [ ] A double whose job fails (an error result, or a timeout) leaves
      the tier 1 answer as it is: no `sym.upgraded`, no error to the
      reader, and the reason in `job.status`'s result.
- [ ] On the virtual client, `g d` on a name the double answers later
      for shows tier 1's list, then, when the job finishes, the
      replaced list and a status message naming the double and the
      count; a single tier 1 candidate that was jumped to is not
      jumped from again.
- [ ] `codeless ctl sym.definition name=<n> --wait` against a served
      session with the double prints the upgraded result.

## Execution notes

* **Crates:** codeless-core (`commands/sym.rs`, `commands/providers.rs`),
  codeless-tui (`indexing.rs`).
* **Commands:** none new (`sym.definition`, `sym.references`,
  `sym.search`, and later `sym.callers`, `sym.callees`, may carry
  `job` and `state`).
* **Depends on:** provider-interface.
* **Model:** opus.
