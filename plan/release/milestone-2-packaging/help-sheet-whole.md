# The key sheet shows every group

As a reader
I want the help's key sheet to list all its groups
so that no key is missing from it because the sheet grew.

## Refinement

* **Found 2026-12-05** by mark-keys: the vi marks keys (P87) take the
  vi sheet to 55 entries, past its budget of 53 (P74, 48 before P56),
  so the last group, Session (`:`, suspend, quit, help), left the
  sheet.
* **Decided by Andreas, 2026-12-05 (P88): no budget.** The budget was
  there to make the sheet fit an unusually small screen, which does
  not matter in practice. The sheet shows every group, whatever its
  length; a sheet longer than the screen scrolls, as any document.
* What goes: `BUDGET`, `Sheet::cut`, `MORE_BELOW` and the code that
  keeps only user rows past the budget, in
  `crates/codeless-core/src/help/sheet.rs`; the tests of the budget
  (in `crates/codeless-core/tests/help_sheet.rs`, `help.rs`, and the
  `53 + 7` count in `crates/codeless/tests/run.rs`) are replaced by
  the criterion below. `docs/configuration.md` (the sentence "With
  more than 53 entries ...") and the description in
  `commands/help.rs`, if it names the budget, say there is none;
  `docs/commands.md` is regenerated.
* The paging key from the sheet to the reference (`All keys`) stays.
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] A sheet with more than 53 entries (and one with 100) keeps every
      block with all its rows, in order; no line says more keys are
      below.
- [ ] `help.open` in the vi profile, with the marks keys of mark-keys
      bound in the test's own configuration, still lists Session.
- [ ] No code, constant or text refers to the budget any more.

## Execution notes

* **Files:** `crates/codeless-core/src/help/sheet.rs`,
  `commands/help.rs`, their tests, `crates/codeless/tests/run.rs`,
  `docs/configuration.md`, `docs/commands.md` (generated).
* **Blocks:** mark-keys, which merges `main` after this.
