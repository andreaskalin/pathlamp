# `&` with an empty line shows the whole file again

As a reader who has shown only the lines that match
I want `&` and enter to give the whole file back
so that it is as in less.

## Refinement

* **Found 2026-12-30** by Andreas in the demos, and seen in a release build. `man less`: "If pattern is empty … any filtering is turned off, and all lines are displayed." Today the empty line closes the prompt and changes nothing; filter-key-asks settled that, wrongly, and the test
  `enter_on_an_empty_line_closes_the_prompt_and_leaves_the_document` (`crates/pathlamp-tui/tests/less_filter_key.rs`) holds it.
* **Settled:** on a list that `&` made, an empty line goes to the file that was filtered, also when several `&` were made on top of each other (each searches the list before it, as in less). On any other document it closes the prompt and changes nothing.
* **Where in the file:** at the line the cursor of the list is on, as less keeps its place; `left` (less; `ctrl-o` in vi) goes back to the list. Every line of the list knows its place in the file; a line of a list of a list must lead to the file as well: to look at first.
* To look at first: where the list keeps what was filtered (the target of its lines, or the name `results:filter_lines:PATH`), for a file, for `-`, and for one that was closed or reloaded meanwhile. A change of `docs/command-signatures.md` is the orchestrator's.
* filter-key-in-vi gets the same with the prompt.

## Acceptance criteria

- [ ] `&err`, enter, `j`, `&`, enter: the whole file, with the line that was the current one in the list on the screen; the same after two and three filters, for a file and for standard input.
- [ ] With no filter: the prompt closes and nothing changes, the history of places included.
- [ ] Escape in the prompt does what it does today.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. One implementer, test-first, and a fresh reviewer.
* **Points:** 2. **Model:** sonnet.
