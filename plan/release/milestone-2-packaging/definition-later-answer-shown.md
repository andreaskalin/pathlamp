# A later definitions answer is the list the session shows

As a reader asking where something is defined
I want the list shown to be the answer `sym.definition` gives, also
when a later answer comes
so that `complete:true` and the list I read agree.

## Refinement

* **Found 2026-12-11** by the review of callers-list-stable, which
  fixed this for `sym.callers` and `sym.callees`: `sym.definition`
  makes `results:sym.definition:<name>` current (`commands/sym.rs`),
  but `upgraded`'s other arm never replaces it, so a later codegraph
  (or other provider) answer can differ from what the session shows,
  the same class as callers-list-stable's second criterion.
* **Read first:** whether `sym.references` and `sym.outline` have the
  same gap; fix them here if the same change covers them, otherwise
  file a story each.
* **The fix:** as callers-list-stable did: the later answer replaces
  the results document it was asked from, with the same guard.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] With a provider that answers late, `sym.definition --wait`
      gives a result whose list equals `doc.text` of its results
      document (red before the fix).
- [x] While the index is being built the answer is `complete:false`
      with `waiting_for`, never `complete:true` with "yet (indexing)".

## Execution notes

* **Files:** `crates/codeless-core/src/commands/sym.rs`; tests in
  `crates/codeless-core/tests/sym_later.rs`.
* **Depends on:** callers-list-stable.

## As built (2026-12-11)

* **Fix** (`commands/sym.rs`). `follow` now notes, with
  `Providers::show`, the later job a `results:sym.definition:<name>`
  list it made waits for (and clears it when the question jumped, found
  nothing, or had no document to jump from); `upgraded`'s definition arm
  builds the list of the later answer (`definitions_document`, the one
  `follow` makes) and, when `Providers::shows` matches the job and the
  asking place, replaces it with `Open::replace_derived`, the current
  document or one left behind in history. Same mechanism as callers,
  nothing new in `providers/mod.rs` or `open.rs`. Cost in `upgraded`:
  one map lookup and the replace; the candidates were already read.
* **Left as it was.** A later answer with no candidate replaces nothing
  (a list exists only when tier 1 had candidates, and an empty provider
  answer leaves tier 1). A question that jumped (one candidate) gets no
  list from its later answer, and no jump: only the job's result.
* **Tests** (`crates/codeless-core/tests/sym_later.rs`, `list_shown`):
  `a_later_answer_is_the_list_the_session_shows` (criterion 1, red
  before), `an_answer_before_the_index_is_not_complete_and_its_list_is_shown`
  (criterion 2: `complete:false`, `waiting_for:["index"]`, list equals
  the answer, no "indexing" line; red before, the list was stale),
  `a_question_that_jumped_gets_no_list_from_the_later_answer` (a guard,
  passes before too).
* **`sym.references` and `sym.outline`: no gap.** Neither starts a
  later job (`references` only takes a kept answer, `Later::Take`, and
  never calls `start_later`; `sym.outline` asks no provider), so there
  is no later answer to disagree with their list. Nothing filed.
