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
* To decide when it starts: whether the default of `search.start` changes or only
  the prompt's; whether the `mode` preset of `prompt.open` gives plain search a
  key; the project search prompt; the pane's find and filter stay plain.

## Acceptance criteria

- [ ] `/` and `?` search for a regular expression, in every key profile, and `n`,
      `N` and an empty line go on with it.
- [ ] A pattern that is not valid while it is typed, and at Enter, as above.
- [ ] Plain search is reachable by command, and the user guide and the
      descriptions are true.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
