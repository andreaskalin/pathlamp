# Enter opens the result on the cursor line

As a reader
I want `enter` in a results list to open the entry I am on
so that I do not have to select a link with `tab` first.

## Refinement

Decided by Andreas on 2026-10-25 (P72 in `docs/decisions.md`), from
search 2's demo: he scrolled to a match in `results:search.tree`,
pressed `enter`, and nothing happened.

* Today `enter` is `view.follow`, which follows only a link focused
  with `view.goto target=link` (`tab`, `F`); with none it answers
  1002 `view.no_link`, and the viewer shows nothing. A directory
  document already falls back to the entry under the cursor
  (`crates/codeless-tui/src/link.rs`, `enter_entry`).
* New: in a `results` document, `view.follow` with no focused link
  follows the first link on the cursor line (`cursor_source_line`).
  A focused link still wins. A cursor line with no link (a file
  heading line, the cap notice) is 1002 as today.
* The cursor line of a `results` document is drawn with the
  `cursor.line` overlay, as a directory's is, so the reader sees what
  `enter` opens. Check how a directory document draws it and reuse
  that; do not add a theme class.
* Applies to every `results` document: `search.tree`, `results:args`
  (several files on the command line), `sym.references`,
  `sym.definition` with several candidates, `nav.follow` with several
  matches (P57), `search.filter_lines`.
* `view.follow`'s description and its row in
  `docs/command-signatures.md` ("error 1002 if no link is focused")
  say the results fallback; the orchestrator edits the row.
* less-arguments' test `following_an_entry_of_the_list_opens_that_file`
  uses `tab tab enter` today; this story adds the `j enter` form the
  less-arguments story first asked for.

## Acceptance criteria

- [ ] In `results:search.tree` over `codeless ctl` (headless session):
      with no focused link, `view.goto target=line value=N` on a match
      line, then `view.follow`, opens that match's file at its line
      (`doc.info` path, `view.info` cursor); `nav.back` returns to the
      list.
- [ ] A focused link wins over the cursor line.
- [ ] On a results line with no link, `view.follow` is 1002
      `view.no_link`; in a document that is neither a directory nor
      a results document, behaviour is unchanged.
- [ ] In the harness, `codeless a.md b.md`, `H` (back to the list),
      `j`, `enter` opens `b.md`.
- [ ] The cursor line of a results document is drawn with the
      `cursor.line` overlay (screen test).

## Execution notes

* **Crates:** codeless-tui (`link.rs`, the drawing of the cursor line).
* **Commands:** none new; `view.follow` gains the results fallback
  (one signature cell, by the orchestrator).
* **Depends on:** none; release 1's less-arguments for the harness
  criterion (merged first).
* **Split roles:** none.
* **Model:** sonnet.
* **Points:** 2.
