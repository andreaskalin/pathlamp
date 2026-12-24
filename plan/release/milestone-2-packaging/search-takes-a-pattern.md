# `/` and `?` take a regular expression, as in `less` and vim

As a reader used to `less` and vim
I want `/foo.*bar` to be a pattern
so that I can search as I do there.

## Refinement

* **Found 2026-12-24** by the review of search-repeats-as-less: the prompts
  start a search with `mode` `plain`, the default of `search.start`; no decision
  says so. In `less` 668 and vim 9.1 `/foo.bar` also finds `fooXbar`. Where
  Andreas has not said otherwise, `less` and vim behaviour is what he wants; he
  was told on 2026-12-24 that this is filed, and may still prefer plain text.
* The price: `foo(` must be typed `foo\(`, as in `less`. While a pattern is
  typed it is often not valid yet (`foo(`, `[a`): the last valid one stays shown,
  and Enter says what is wrong and leaves the prompt open.
* **Decided by Andreas, 2026-12-24 (P110): yes, a regular expression.** A literal
  search is in the backlog, with a key of its own.
* Settled by the orchestrator: only the two prompts change; `search.start` stays
  `plain` by default. The project search prompt keeps its `mode` preset, and the
  panes' find and filter stay as they are. A pattern with no special character
  is searched for as plain text, so that a long paste stays cheap
  (budgets-on-slow-macs). Smart case ignores escapes such as `\S`, as it does.

## Acceptance criteria

- [ ] `/` and `?` search for a regular expression, in every key profile, and `n`,
      `N` and an empty line go on with it.
- [ ] A pattern that is not valid while it is typed, and at Enter, as above.
- [ ] Plain search is reachable by command (`search.start mode=plain`), and the
      user guide, the key sheet and the descriptions are true.
- [ ] A paste of 64 KiB stays within the budget it has.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
