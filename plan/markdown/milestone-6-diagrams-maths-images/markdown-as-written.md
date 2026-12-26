# Markdown can be seen as it is written

As a reader of markdown
I want one key that shows the file as it is written, and back
so that I can see where a link goes, how a table is typed, and the source of a diagram or a formula.

## Refinement

* Wanted by Andreas on 2026-10-11 and again 2026-12-26: rendered markdown
  is close to its source, headings keep their `#`, but links, tables,
  diagrams and formulas differ.
* **`=`**, the key that does this for JSON and XML: `view.format` gets the
  kind `markdown`. `enabled` true is the rendered view, and the default;
  false is the file's text, one source line to a line, with line numbers
  where they are on and markdown's syntax colours. The formatted data
  options do not apply.
* One rule for every document: `=` goes between as shown and as written.
  Diagrams and formulas need no key of their own.
* The place is kept both ways, as for JSON. It stays the same document:
  history, marks, search and selection go on, and `t` and link commands
  work in both.
* **Contract (the orchestrator, before dispatch):** `view.format` with
  the kind `markdown`.

## Acceptance criteria

- [ ] `view.format` on a markdown document shows its source, and again the
      rendered view; the result has `kind` `markdown`.
- [ ] In the source view every character of the file is on the screen in
      its place: link targets, table pipes, fences (property test).
- [ ] The line at the top and the cursor's place are kept both ways, also
      from inside a table, a wrapped paragraph and a drawn diagram.
- [ ] Search, `y`, `n`, `t`, back and forward, and a reload work in the
      source view, and the choice outlives the reload.
- [ ] `=` is in the help for markdown, and on a kind that has only one view
      it says so.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-layout, pathlamp-tui.
* **Depends on:** nothing; mermaid-diagrams for the criterion on diagrams.
* **Commands:** `view.format`.
* **Split roles** (P100).
* **Model:** opus.
