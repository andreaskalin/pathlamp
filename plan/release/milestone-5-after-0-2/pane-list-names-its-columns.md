# The list of panes says what its columns are

As a reader who sends code to an agent
I want to see what each part of a row in the list of panes is
so that I need not guess which row is the agent's.

## Refinement

* **Found 2026-12-30** by Andreas in the demos (section 5, `S` in zellij): the list is "not entirely intuitive"; one has to guess that a row is the id, the command, the directory and the pane's name.
* **Settled:** a heading row above the rows of `prompt.open kind=panes`, dim, with the columns lined up below it: `pane`, `command`, `directory`, `title`. It is no row to select or click, does not scroll away, is not matched by what is typed, and is not counted.
* Shown only with rows to name: not while the panes are being listed, nor when there are none. In a list too low for a heading and two rows it goes first; in a narrow one it is cut as the rows are.
* To look at first: how wide the columns are made (names come from other programs: long ones must not push the rest away), and wide characters in a directory's name.
* **Not here:** matching the title too, and what `S` sends of a wrapped line, are questions to Andreas.

## Acceptance criteria

- [x] The heading stands above the columns it names, at 80 and at 40 columns, in every built-in theme and with `NO_COLOR`.
- [x] Up, down, enter and a click never take it; what is picked is as before, after typing too.
- [x] The other finders (files, headings) look as before.

## Execution notes

* **Crates:** pathlamp-tui. One implementer, test-first, and a fresh reviewer.
* **Points:** 1. **Model:** sonnet.

## Verification

* 2026-12-31. Red `08cea7c14`, and after the first review `b69fbb96b`, `a872563a2`, `d330eacc6`.
* The review found that cuts made panes look alike and that one long row hid every title. Columns are whole where they fit now, titles keep 12 columns, a script run by `node` or `python` is shown by the end of its own path, and commands that would look alike show where they part.
* The same review found an older fault: the document's selection showed through the list, so that every row looked chosen. The rows of a prompt are reset before they are drawn (red `cbd2667c7`).
* Limit: panes that part in several places can still look alike on a narrow screen. The id tells them apart. Below about 60 columns the title has no room.
