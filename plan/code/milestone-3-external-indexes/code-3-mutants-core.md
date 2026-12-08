# code 3's surviving mutants: core and the tui

As a maintainer
I want a test for each mutant that survived code 3's milestone-end run
in `codeless-core` and `codeless-tui`
so that the provider merge, the later answers and the re-ask are pinned.

## Refinement

* The run of 2026-12-08 on `main` d7cb883b (`notes.md`, "Mutants,
  2026-12-08"): `codeless-core` 211 found, 152 caught, 14 missed, 45
  unviable; `codeless-tui` 27 found, 23 caught, 3 missed. The missed
  are listed at the end of this file.
* What they say, read before writing tests:
  * `providers/mod.rs`: `Providers::finished` (the running job is
    forgotten only when it is the one noted), `located`'s path checks
    and its `stale` comparison at its edge (`>` against `>=`: a file
    changed at exactly the index time is not stale), the column sum.
  * `sym.rs`: `tier_one_answers`, `ask_providers`'s `more > 0`,
    `command_of`'s and `upgraded`'s callers and callees arms (a
    `sym.upgraded` for `sym.callers` and `sym.callees`).
  * `providers/codegraph.rs`: `answer` says `Later` only for a name
    that is an identifier; the provider's `later` is not shown to
    answer.
  * `sym/calls.rs` lines 191 and 242.
  * The tui's `indexing.rs`: `Indexing::ended` with a later job that
    failed, `noted_answer` for an error other than `sym.not_found`,
    `reask`'s comparison.
* Tests only; a real bug gets a `red:` commit and a fix here, said in
  "As built". Re-run `cargo mutants` on the touched functions
  (`--package codeless-core --features tree-sitter`, skipping
  `without_a_path_or_document_the_root_is_that_of_the_working_directory`;
  `--package codeless-tui`), under the mutants lock.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [x] A test for each missed mutant below, or a reason in "As built"
      that it is equivalent; `cargo mutants` scoped to the touched
      functions finds none missed.

## Execution notes

* **Files:** tests in `crates/codeless-core/tests/` (`sym_providers.rs`,
  `sym_later.rs`, `sym_calls.rs`, `sym_stale.rs`) and
  `crates/codeless-tui/tests/reask_later.rs`; source only for a real bug.
* **Depends on:** nothing. Runs beside code-3-mutants-index.

## The missed mutants

* `crates/codeless-core/src/commands/providers/mod.rs:135:9: replace Providers::finished with ()`
* `crates/codeless-core/src/commands/providers/mod.rs:138:51: replace == with != in Providers::finished`
* `crates/codeless-core/src/commands/providers/mod.rs:226:39: replace || with && in located`
* `crates/codeless-core/src/commands/providers/mod.rs:238:46: replace > with >= in located`
* `crates/codeless-core/src/commands/providers/mod.rs:249:51: replace + with * in located`
* `crates/codeless-core/src/commands/sym.rs:416:62: replace == with != in tier_one_answers`
* `crates/codeless-core/src/commands/sym.rs:571:17: replace > with >= in ask_providers`
* `crates/codeless-core/src/commands/sym.rs:1065:9: delete match arm Query::Callees(_) in command_of`
* `crates/codeless-core/src/commands/sym.rs:1073:37: replace || with && in upgraded`
* `crates/codeless-core/src/commands/sym.rs:1080:17: delete match arm Query::Callers(_) in upgraded`
* `crates/codeless-core/src/commands/providers/codegraph.rs:78:20: replace match guard self.args(query, name).is_some() with true in <impl Provider for Codegraph>::answer`
* `crates/codeless-core/src/commands/providers/codegraph.rs:87:9: replace <impl Provider for Codegraph>::later -> Result<Vec<Hint>, String> with Ok(vec![])`
* `crates/codeless-core/src/commands/sym/calls.rs:191:28: replace && with || in answer`
* `crates/codeless-core/src/commands/sym/calls.rs:242:8: delete ! in calls`
* `crates/codeless-tui/src/indexing.rs:122:29: replace match guard later && result.get("failed").is_some() with false in Indexing::ended`
* `crates/codeless-tui/src/indexing.rs:264:23: replace match guard error.kind() == "sym.not_found" with true in noted_answer`
* `crates/codeless-tui/src/indexing.rs:333:53: replace == with != in reask`

## As built (2026-12-08)

* Tests only, no bug found (no red commit; `cargo xtask red
  --allow-none`). 13 survivors are caught by new tests in
  `crates/codeless-core/tests/` (`sym_providers.rs`, `sym_stale.rs`,
  `sym_later.rs`, `sym_codegraph.rs`, `sym_calls.rs`) and
  `crates/codeless-tui/tests/reask_later.rs`; the scoped re-runs miss
  only the four below.
* Equivalent:
  * `Providers::finished` (`providers/mod.rs:135`, `138`): its only
    reader is `running()`, whose one call site also requires the job
    to be running; a cancelled job's follow-up never runs, so
    `finished` is never called with another number.
  * `sym.rs:571` (`more > 0` as `>= 0`): it only inserts a 0 into
    `unlisted`, which is summed.
  * `providers/codegraph.rs:87` (`Codegraph::later`): nothing calls
    it; `Codegraph` overrides `later_counted`, the trait's only caller,
    and is private to the crate.
  * The tui's `indexing.rs:264` (`noted_answer`'s guard): only
    `sym.not_found` carries `complete` and `name`; any other error
    already returns `None` through `error.data("complete")?`.
* Verified by the orchestrator: ci, clippy (both feature sets), red
  (none, allowed).
