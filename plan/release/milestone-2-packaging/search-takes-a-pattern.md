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
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* Red: `search_pattern.rs` and `search_pattern_unfinished.rs`
  (pathlamp-tui). Already right: `search_pattern_guards.rs` and
  `paste_pattern_budget.rs`; `+/PATTERN` is in `open_at.rs` (pathlamp).
  No existing test is expected to change.
* `less` 668 on `foo(`: nothing while typing (with `--incsearch` the
  highlights go, the view stays); Enter says `Invalid pattern (press
  RETURN)` and ends the prompt. vim 9.1: `(` is text, `foo\(` is its
  unfinished one: the view goes back to the start while typing, Enter says
  `E54` and ends the prompt. The tests follow the story instead: the
  prompt stays open.
* Trap, met in a trial: the refusal must not be made with `text.search` on
  the current path, which cannot read the help document; `help.rs` and
  `pane_close_place_cases.rs` then fail.
* **For a decision, not tested:** what a pasted pattern costs has no bound.
  In a release build, on a document of 350 KiB, 65,520 bytes of
  `a.b c+ (d) [e] f? g|h ^ $ ` repeated ran for more than 200 s by
  `search.start mode=regex` (stopped); 16,640 bytes of it took 18 ms. The
  plain search of today answers in under 1 ms, so a paste at `/` would
  newly reach this. Pasted prose, READMEs and source files took 200 ms at
  most.

## Settled by the orchestrator after the tests (2026-12-24)

* **A line of more than 1 KiB at `/` or `?` is searched for as text**: it is a
  paste. A pasted pattern had no bound (64 KiB of special characters: more than
  200 s in a release build). The user guide says it. `search.start mode=regex` by
  command does what it is told.
* **A `{` that begins no repetition is text**, as in vim; `less` 668 calls it an
  invalid pattern (tried). In source code it is typed often: `fn main() {`
  and `{x}` are searched as typed; `a{2}`, `a{2,}`, `\p{L}` and `\x{41}` are what
  they are. For every `mode=regex`.
* **A match stays within its line**, as in `less` (tried: `foo[^z]bar` and `foo\s`
  do not reach the next line) and vim, unless the pattern names
  a line feed itself (`\n`, or a line feed in it, or `(?s)` with a dot): `[^x]`,
  `\s`, `\W` and the like do not match the end of the line. For every `mode=regex`
  in a document; the tree search does so already or is made to.
* Enter on a pattern that is not valid leaves the prompt open with the line as
  typed, unlike `less` and vim, which end it: the reader can correct it.
* **Points:** 5 (3 before this).
