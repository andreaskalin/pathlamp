# Symbols from the server

As a reader
I want a file's outline and project-wide symbol search to become
precise once a language server is available
so that the table of contents for code and the `dispatch`-style name
search both improve without a new command to learn.

## Refinement

* `textDocument/documentSymbol` registers this client as a Tier 3
  `Provider` behind the existing `sym.outline` command
  (`plan/code/milestone-2-code-navigation/source-outline.md`), the same
  upgrade-in-place mechanism `lsp-navigation` uses. `doc.outline`,
  which already dispatches to `sym.outline` for source documents,
  needs no change — the upgrade is invisible above the `sym` layer.
* `workspace/symbol` registers as a Tier 3 provider behind
  `sym.search` (`plan/code/milestone-2-code-navigation/symbol-index.md`),
  giving project-wide name search the server's own resolution, which
  typically covers symbols tier 1 never saw, such as
  ones from dependencies the server indexed.
* Server-reported symbol kinds (LSP's `SymbolKind` enum) map onto the
  one `kind` vocabulary of `codeless_model::Symbol`
  (`docs/architecture.md`, Symbols), so a caller sees one vocabulary
  regardless of which tier answered — this story defines that mapping.
* Both requests can be answered before indexing is fully complete; a
  server still reports on `$/progress` while warming up
  (`progress-and-upgrade` surfaces that), this story just wires the
  two requests.
* Out of scope: `documentSymbol`'s hierarchical response shape —
  matching `sym.outline`'s flat, source-ordered list keeps the two
  tiers shaped identically; a nested response is flattened first.

## Acceptance criteria

- [ ] Against a fixture server answering `textDocument/documentSymbol`
      with three symbols (one nested inside another), `sym.outline`
      on that file returns all three, flattened, in source order.
- [ ] `doc.outline` on the same file returns the identical entries
      `sym.outline` does, with no change needed to `doc.outline`
      itself (regression check against `code-outline`'s existing
      test).
- [ ] Against a fixture server answering `workspace/symbol` with a
      name defined only in a dependency (not in any project file the
      tree-sitter index scanned), `sym.search` for that name returns
      it.
- [ ] A server-reported `SymbolKind` value (e.g. `Class`) maps to the
      same `kind` string a tree-sitter `tags.scm` `@definition.class`
      capture already produces for a class.
- [ ] With no language server available, `sym.outline` and
      `sym.search` behave exactly as milestone 2/3 left them
      (regression test).

## Execution notes

* **Crates:** codeless-lsp, codeless-index.
* **Commands:** sym.outline, sym.search (existing, upgraded via a new
  Tier 3 provider).
* **Depends on:** lsp-lifecycle, lsp-navigation.
* **Model:** sonnet.
