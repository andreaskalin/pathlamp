# `&` asks for the pattern to filter on

As a reader who is used to `less`
I want `&` to ask for a pattern and show the lines that match it
so that I can filter a file without writing a command.

## Refinement

* **Found 2026-12-26** by the implementer of empty-entry-opens; 0.2.0 has it. In the less profile
  `&` is bound to `search.filter_lines`, whose `pattern` is required, so the key only gives the
  message "missing field `pattern`". `prompt.open kind=filter` is no answer: it filters the list of
  the focused pane, and fails with the document focused.
* **Settled by the orchestrator:** a kind of its own, `prompt.open kind=lines`, with `&` before its
  line; on accept `search.filter_lines` with `mode=regex`, also with a pane focused. An error keeps
  the prompt open, as in `/`. An empty line closes it and changes nothing.
* **Also settled:** the less profile had no key that opens an entry of a list of results (known
  since goto-definition in code 2, never decided). `enter` does it in the context `results`, as it
  enters an entry in that profile's directory pane; `j` and `e` still scroll. A link in a document
  has no key there either: a question for Andreas.
* `crates/pathlamp-keymap/tests/less.rs` has the wrong command in its table: a test that a key is
  bound does not say that the key works. Are there others, in any profile, that need a parameter
  they do not give?
* As `less` does: the pattern is a regular expression, as `/` takes since P110.

## Acceptance criteria

- [ ] `&` in the less profile opens the filter prompt, and Enter shows the lines that match.
- [ ] In the less profile `enter` in a list of results opens the entry at the cursor.
- [ ] A test over every binding of every shipped profile: the command has the parameters it
      requires, or the test names the reason.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui (test). **Split roles** (P100).
* **Points:** 2 (1 before the new prompt). **Model:** sonnet (writer), opus (implementer).
