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

- [ ] With a provider that answers late, `sym.definition --wait`
      gives a result whose list equals `doc.text` of its results
      document (red before the fix).
- [ ] While the index is being built the answer is `complete:false`
      with `waiting_for`, never `complete:true` with "yet (indexing)".

## Execution notes

* **Files:** `crates/codeless-core/src/commands/sym.rs`; tests in
  `crates/codeless-core/tests/sym_later.rs`.
* **Depends on:** callers-list-stable.
