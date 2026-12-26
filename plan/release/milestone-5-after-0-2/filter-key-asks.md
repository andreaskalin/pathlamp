# `&` asks for the pattern to filter on

As a reader who is used to `less`
I want `&` to ask for a pattern and show the lines that match it
so that I can filter a file without writing a command.

## Refinement

* **Found 2026-12-26** by the implementer of empty-entry-opens; 0.2.0 has it. In the less profile
  `&` is bound to `search.filter_lines`, whose `pattern` is required, so the key only gives the
  message "missing field `pattern`". `prompt.open kind=filter` exists, with `&` before its line.
* `crates/pathlamp-keymap/tests/less.rs` has the wrong command in its table: a test that a key is
  bound does not say that the key works. Are there others, in any profile, that need a parameter
  they do not give?
* As `less` does: the pattern is a regular expression, as `/` takes since P110. What an empty
  pattern does in `less` (all the lines again) is to be looked at; going back is what it is here.

## Acceptance criteria

- [ ] `&` in the less profile opens the filter prompt, and Enter shows the lines that match.
- [ ] A test over every binding of every shipped profile: the command has the parameters it
      requires, or the test names the reason.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui (test). **Split roles** (P100).
* **Points:** 1. **Model:** sonnet (writer), sonnet (implementer).
