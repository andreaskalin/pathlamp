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

- [ ] Ask `sym.callers` with a codegraph stub that answers late,
      follow a line of the first list, let the job end, go back: the
      list shown is the later answer's (red before the fix).
- [ ] An answer to a question asked in another project, or asked
      again since, replaces nothing.

## Execution notes

* **Files:** `crates/codeless-core/src/commands/open.rs`,
  `commands/sym.rs` (`upgraded`); tests in
  `crates/codeless-core/tests/sym_later.rs`.
* **Depends on:** callers-list-stable.
