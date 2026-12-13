# Definition, references and relatives

As a reader
I want definition and references to become precise once a language
server is available, and to reach declaration, type definition and
implementation, which no lower tier can offer
so that navigation with a working server is as good as an IDE's,
while a project without one still gets Tier 1/2 answers where possible.

## Refinement

* `textDocument/definition` and `textDocument/references` register
  this client as a Tier 3 `Provider` (from `provider-interface`,
  `plan/code/milestone-3-external-indexes/provider-interface.md`)
  behind the existing `sym.definition` and `sym.references` commands.
  No new command for these two: a script written against Tier 1/2
  already gets the upgrade for free once a server on `$PATH` answers.
* `textDocument/declaration`, `textDocument/typeDefinition` and
  `textDocument/implementation` have no Tier 0-2 equivalent — neither
  `tags.scm`, a `tags` file, nor codegraph's schema distinguishes a
  declaration from a definition, or resolves a value's type. These
  three are LSP-only, so this story adds three `sym` commands:
  `sym.declaration`, `sym.type_definition`, `sym.implementation`,
  following the naming `sym.definition`/`sym.references` already set.
  Without a language server they return error 1004 (unavailable).
* All five requests take a location (document and cursor position),
  not a bare name — unlike Tier 0-2's name search, LSP resolves scope
  and type, so it needs to know exactly where the reader is.
* A server with no answer for one of the three LSP-only requests
  returns error code 1004 (unavailable), not a confusing empty
  success.
* `sym.definition`/`sym.references` results already carry a `stale`
  flag from `staleness`; an LSP answer is never stale, since it is
  computed live against the open document's text.
* Out of scope: multi-root workspace resolution (one root per server,
  per `lsp-lifecycle`) and any UI for choosing among multiple
  `Location`s — those reuse `sym.definition`'s ranked `candidates`
  shape.

## Acceptance criteria

- [ ] Against a fixture server answering `textDocument/definition`
      with a fixed location, `sym.definition name=dispatch --wait`
      returns the LSP-supplied location, upgrading whatever Tier 1/2
      returned first.
- [ ] `sym.references` against the same fixture server merges in its
      references without losing Tier 1 ones the server's response
      omits (merge-by-tier, not full replacement — references are
      cumulative, unlike a single "best" definition).
- [ ] `sym.declaration`, `sym.type_definition` and `sym.implementation`,
      each against a fixture server answering the matching LSP
      request, return the fixture's location.
- [ ] One of the three LSP-only commands against a fixture server
      replying "not supported" returns error code 1004, not an empty
      success.
- [ ] With no language server available, `sym.definition` and
      `sym.references` behave exactly as milestone 3 left them
      (regression test), and the three LSP-only commands return
      error code 1004, since no tier below 3 can answer them.

## Execution notes

* **Crates:** pathlamp-lsp, pathlamp-index, pathlamp-core.
* **Commands:** sym.definition, sym.references (existing, upgraded via
  a new Tier 3 provider); sym.declaration, sym.type_definition,
  sym.implementation (new).
* **Depends on:** lsp-lifecycle, server-table, code/milestone-3.
* **Model:** sonnet.
