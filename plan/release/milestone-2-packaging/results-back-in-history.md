# A callers list reached back in history is the latest answer

As a reader who followed a line out of a callers list before its
later answer came
I want going back to show the list the later answer gave
so that the list I return to is the one `sym.callers` now gives.

## Refinement

* **Found 2026-12-11** by the review of callers-list-stable: a later
  answer replaces the results document only while it is current
  (`Open::replace_derived`, `crates/codeless-core/src/commands/open.rs`).
  Follow a link out of the files' list before codegraph's job ends,
  then go back: `results:sym.callers:<name>` still shows the files'
  list, while the job's result and the next ask show codegraph's.
* **The fix:** a later answer also replaces a matching results
  document that is open but not current (in the open documents and
  in history), guarded by the token callers-list-stable records for
  the question (the root and the ask it answers), so an answer to
  another project's question is never put in its place.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] Ask `sym.callers` with a codegraph stub that answers late,
      follow a line of the first list, let the job end, go back: the
      list shown is the later answer's (red before the fix).
- [x] An answer to a question asked in another project, or asked
      again since, replaces nothing.

## Execution notes

* **Files:** `crates/codeless-core/src/commands/open.rs`,
  `commands/sym.rs` (`upgraded`); tests in
  `crates/codeless-core/tests/sym_later.rs`.
* **Depends on:** callers-list-stable.

## As built (2026-12-11)

* **Fix.** `Providers::show`/`shows` keep the token (later job number
  and `from`) per `results` document path, not for the last question
  only; a question that waits for no job (or another project's, which
  has the same path) removes or overwrites it. `upgraded` replaces the
  list when the token of its path matches, and
  `Open::replace_derived` now replaces any open document of that path:
  the current one as before (location kept), one left behind just
  swapped in place, so `nav.back` shows it. Cost: one map lookup and
  the replace, no file read.
* **Tests** (`crates/codeless-core/tests/sym_calls.rs`, `asked_again`):
  `a_list_reached_back_in_history_is_the_later_answer_s` (red before
  the fix, both builds), `an_answer_to_another_question_replaces_no_list_left_behind`
  (a guard: it passes before the fix too, since nothing was replaced;
  it fails if the token were dropped).
* **Left as it was:** a token stays until its path is asked again; the
  map is as small as the names asked about.
