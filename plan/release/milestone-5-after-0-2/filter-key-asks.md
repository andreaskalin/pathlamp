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
  the prompt open, as in `/`. An empty line closes it and changes nothing. (Changed 2026-12-30 by empty-filter-line-shows-the-whole-file: as in less.)
* The less profile has no key that opens an entry of the list it gives: less-follows-links.
* `crates/pathlamp-keymap/tests/less.rs` has the wrong command in its table: a test that a key is
  bound does not say that the key works. Are there others, in any profile, that need a parameter
  they do not give?
* As `less` does: the pattern is a regular expression, as `/` takes since P110.

## Acceptance criteria

- [x] `&` in the less profile opens the filter prompt, and Enter shows the lines that match.
- [x] A test over every binding of every shipped profile: the command has the parameters it
      requires, or the test names the reason.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui (test). **Split roles** (P100).
* **Points:** 2 (1 before the new prompt). **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-26)

* `prompt.open kind=lines` (`&` before its line, a history of its own). On accept it runs
  `search.filter_lines` with `mode=regex`, `case=smart` and `word=false`, all given, since the
  command takes what is left out from a search in progress. A line over 1024 bytes is text, as in
  `/`. Escape gives back the view, as in `:`.
* With the directory pane focused its listing is the current document, so the focus goes to the
  document first. The pattern is judged before that (`filter_fault` in pathlamp-core, the code of
  the command itself): a refusal changes nothing but the status line.
* The test over every binding of every shipped profile (`crates/pathlamp/tests/shipped_bindings.rs`)
  found no other fault. Its list of aliases is prompt-open-says-its-words.
* Neither vi nor emacs has a key for this; `:prompt.open kind=lines` works there.
* The filter runs on the main loop, as before: requests-never-hold-the-viewer.

**Verified** 2026-12-26 by the orchestrator: `xtask red` 8 of 8, `ci --affected` passed. The opus
review before the merge compared 1,555 random sequences with the same done from `:`, and found that
a refused pattern moved the focus and dropped the forward history: mended before the merge.
