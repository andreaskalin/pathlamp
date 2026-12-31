# Line numbers in markdown

As a reader who works with an agent
I want the source line numbers beside a markdown document
so that I can say `README.md:42`.

## Refinement

From the backlog, as it stood 2026-12-26:

* **Line numbers in markdown**: `view.line_numbers` (`#`, `- N`) draws
  a gutter in a markdown document too, with the source line number on
  the first row of each line from the file (a reflowed paragraph shows
  the line it starts at), so a reader can say `README.md:42` to an
  agent. Today `#` says `view.line_numbers: on` in markdown and shows
  nothing (by design since 2026-10-07, `docs/configuration.md`, "Line
  numbers"). Decided by Andreas, 2026-12-16 (option 3 of three; the
  others: say that markdown has none, or flip the code-block numbers);
  waits until 0.2 and 0.3 are done: no features before them. About 3
  to 5 points; the layout's source mapping is there.
* **Line numbers in markdown.** Wanted by Andreas (2026-10-17, nav 4's
  demo; "I want, but not now"). `#` (`view.line_numbers`) draws a
  gutter for source and text files only; in a markdown file it does
  nothing, silently, although the status line shows the source line.
  Rendered markdown has no one row per source line (wrapped paragraphs,
  tables, markup that renders nothing), so the gutter would show the
  source line on the first row that line starts, and blank otherwise.
  At least `#` should say why it does nothing until then.

## Acceptance criteria

- [ ] With `view.line_numbers` on, the first row of each source line shown
      in a markdown document has its number.
- [ ] Rows that continue a line have an empty gutter; tables and code
      blocks have right numbers (property test against the position map).
- [ ] `docs/configuration.md` says how it works.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui.
* **Depends on:** nothing.
* **Split roles** (P100).
* **Model:** sonnet.

## Adjusted (2026-12-31, against the code)

* **Part of the wish is there.** `=` shows markdown as it is written, and `#` (less: `- N`) then numbers it. **Seen.** In rendered markdown `#` does nothing and says nothing (**seen**): the gutter is only for a source document (`self.numbered && self.source`, view.rs:1068).
* **The hard part is solved for the change marks.** `marks.rs:295` (`begins`) says which source lines begin on a row, and `Lines::starting_on` (`line_source.rs:325`) says it for table rows. The number of a row is the first of those lines. `gutter::numbered` compares only the start lines, which is wrong for joined text.
* **The criterion "the first row of each source line" cannot hold:** with joined lines one row shows several (**seen**: lines 3, 4 and 5 on one row). New rule: a row has the number of the first source line that begins on it, or nothing.
* Footnotes are moved to the end (**seen**), so the numbers need not rise.
* `view.code_line_numbers` counts inside a code block from 1 (**seen**). With both on there are two numbers. They are different things; keep both.
* The gutter makes the text narrower, as in a source file.

Acceptance criteria (replace):

- [ ] With `view.line_numbers` on, a row of a rendered markdown document has the number of the first source line that begins on it. A row on which none begins has an empty gutter.
- [ ] So have the blank rows the layout puts between blocks, frames, the rule under a table's header, and the further rows of a picture or a diagram.
- [ ] Property: each number shown is of a line that has text on that row by the position map; no number is shown twice.
- [ ] A row with a change mark has the number of a line that begins there.
- [ ] `#` and `- N` switch it in a rendered document and keep the place. The width follows the number of lines, not of rows.
- [ ] `docs/configuration.md` says it, also for joined lines.

* **Suspected:** a blank row between blocks may carry a source range that would give it a number. Check first.
* **Who sees a change:** someone with `view.line_numbers = true` in the configuration gets numbers in markdown too. less `-N` numbers everything, so this is right, but it belongs in the changelog.
* **Crates:** pathlamp-tui only (not layout). **Split roles:** no: the map is read, not changed. **Points:** 3 (was 5). **Model:** sonnet; opus reviews (a change to the view).
