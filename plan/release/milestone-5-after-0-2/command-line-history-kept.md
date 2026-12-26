# A command that opens another prompt is in the history of `:`

As a reader who uses the command prompt
I want Up after `:` to give the last command I ran
so that I can repeat it.

## Refinement

* **Found 2026-12-26** by send-picks-the-pane; older. `:view.info`, then `:prompt.open kind=files` and
  Escape; `:` and Up gives `view.info`. The line `prompt.open kind=files` is missing.
* `prompt.accept` in `crates/pathlamp-tui/src/prompt.rs` puts the line in the history of the prompt that
  is open **after** the command ran, which is the one it opened: there Up gives a command line.

## Acceptance criteria

- [ ] A line run at `:` is the newest in the history of `:` whatever prompt it opened (`files`,
      `headings`, `search`, `lines`, `project`, `panes`), and is not in the history of that prompt.
- [ ] A line that is refused is treated as now.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After send-picks-the-pane.
* **Points:** 1. **Model:** sonnet, both.
