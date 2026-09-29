# Motions

As a keyboard user
I want to move through the document by line, page, paragraph, heading
and position
so that I can read a long file the way I read it in less or markless.

## Refinement

* `view.scroll` moves the viewport by a signed count of lines, a half
  page, or a page (`unit: line|half_page|page`), matching less's
  Space/b and d/u and ctrl-f/ctrl-b (`research/web-and-navigator-ux.md`,
  B3 and B4).
* `view.goto` jumps to top, bottom, a percent or an absolute line
  (`target: top|bottom|percent|line`), matching less's `g`/`G`/`N%`
  and vi's `g g`/`G`.
* Paragraph motion (`{`/`}` in the vi profile, `alt-{`/`alt-}` in
  emacs) moves by block in the document model, via `view.goto
  target=block direction=next|prev` — not by blank-line-delimited
  text. The owner notes that in Helix `{`/`}` do not jump a paragraph
  (`prompt.md`); this motion works where Helix's does not.
* Heading motion (`] ]`/`[ [` vi, `alt-n`/`alt-p` emacs) walks
  `doc.outline`'s heading list in document order, via `view.goto
  target=heading direction=next|prev`.
* All motions are layer-3 `view.*` commands, tested on the virtual
  client with `keys.feed`, never as raw key handlers
  (`docs/architecture.md`, "Inside-out"; `CLAUDE.md` DoD item 4).
* Motions clamp at the document's ends rather than erroring: scrolling
  past the end is a no-op, matching less and vi rather than raising an
  error code.
* Percent and line-goto operate on the document's total line count as
  `codeless-text` reports it, so `view.goto target=percent value=50`
  lands consistently regardless of the current wrap width.

## Acceptance criteria

- [ ] `dispatch("view.scroll", {unit:"line", count:5})` moves the
      viewport down 5 lines, observed via `view.info`'s reported top
      line.
- [ ] `dispatch("view.scroll", {unit:"page"})` and
      `{unit:"half_page"}` move by the viewport height and half of it
      respectively.
- [ ] `dispatch("view.goto", {target:"top"})`,
      `{target:"bottom"}` and `{target:"percent", value:50}` land at
      line 1, the last line, and the midpoint line of a fixed fixture
      file.
- [ ] `keys.feed keys="}"` in the vi profile moves to the start of the
      next block on a fixture with adjacent paragraphs, matching block
      boundaries rather than blank lines.
- [ ] `keys.feed keys="] ]"` moves to the next heading in `doc.outline`
      order; at the last heading it is a no-op.
- [ ] Scrolling past the top or the bottom of the document leaves the
      viewport at the boundary rather than returning an error.
- [ ] `codeless run keys.feed keys="g g"` in a fresh document session
      dispatches its bound command and the document scrolls accordingly
      (moved here from keys/milestone-1 `feed`, whose view commands did
      not exist yet).

## Execution notes

* **Crates:** codeless-core (view.* handlers), codeless-tui (key
  bindings), codeless-keymap.
* **Commands:** view.scroll, view.goto.
* **Depends on:** document-view; keys/milestone-1.
* **Model:** sonnet.
