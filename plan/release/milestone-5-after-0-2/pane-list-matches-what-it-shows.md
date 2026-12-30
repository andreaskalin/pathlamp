# Typing in the list of panes matches all that a row shows

As a reader who picks the pane of an agent
I want what I type to match everything I see in the row
so that I can type the pane's name.

## Refinement

* **Decided** (Andreas, 2026-12-30, P131): "matcha allt som skrivs ut i listan. Det jag ser vill jag att sökningen ska matcha på." Until now the title was left out (send-picks-the-pane): the program in the pane sets it, so a pane can call itself `claude`.
* **Settled:** the id, the command, the directory as shown, the title and `paired`. Rows whose command matches come first, then those that match by id or directory, and those that match by title alone last, so a title cannot take the first place from an agent; within each group the finder's own order.
* That pairing is a pick, and that the pane's command is checked before a paste, stay as they are.
* What is cut off in a narrow list is matched still: it is the row's text, not the screen's.
* The row of `prompt.open` in `docs/command-signatures.md` says "never the title": the orchestrator changes it.

## Acceptance criteria

- [ ] Typing a part of the title leaves that pane's row; the same for id, command, directory and `paired`.
- [ ] A pane with the title `claude` and one that runs `claude`: typing `claude` puts the second first.
- [ ] A title with control or bidi characters is matched as it is shown.

## Execution notes

* **Crates:** pathlamp-tui. With pane-list-names-its-columns, by the same implementer. Test-first; a fresh reviewer for both.
* **Points:** 1. **Model:** sonnet.
