# A results list's lines are not underlined

As a reader of a results list
I want its lines plain, not underlined from edge to edge
so that the list is quiet to read, as the directory pane is.

## Refinement

* **Andreas, 2026-12-10**, in the git 2 demo: in `results:git.status`
  every line is underlined in blue from edge to edge, the leading
  spaces of ` M lib.rs` included, because each line is a link (class
  `link`, `underline = "single"` in `crates/codeless-theme/themes/dark.toml`
  and `light.toml`). He chose: no underline in a results list. Links
  inside text (markdown, source) keep theirs.
* **The change, to choose after reading the code:** a `results`
  document's line links are drawn without the underline. Either a
  class of their own (for example `results.link`, no underline, the
  path keeping a colour) in both themes and the class list
  (`crates/codeless-theme/src/classes.rs`), or the tui leaving the
  underline off for a `results` document. Prefer the theme class: a
  user theme can then choose. Tier degradation as for any style
  (tui 12's look applies). A new class is a theme contract row
  (`docs/architecture.md`, the classes); the orchestrator writes it
  before dispatch.
* Applies to every `results` document: `git.status`, `sym.callers`,
  `sym.references`, the search lists, `user.changes`.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] `view.render` with styles of `results:git.status` (and of a
      `sym.references` list) shows no underline on any cell (red
      before the change); a markdown link in a document still has it.
- [ ] Enter on a line still follows it; a link checked as broken
      still looks broken.
- [ ] Both themes, and the 16-colour and no-colour tiers, are covered
      by the existing theme tests or new ones.

## Execution notes

* **Files:** `crates/codeless-theme/themes/dark.toml`, `light.toml`,
  `src/classes.rs`; the results documents' class in
  `crates/codeless-core` or the tui's paint; tests in
  `crates/codeless-tui/tests/` and `crates/codeless-theme`.
* **Depends on:** nothing.
