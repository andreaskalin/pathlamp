# Milestone 4 — Language servers

Goal: precise navigation when a language server is installed, without
ever waiting for one. This is Tier 3: the most accurate answers this
track can give, layered on top of everything milestones 2 and 3 built,
never a replacement for it — a reader with nothing but the bundled
grammars still gets an immediate answer, and a language server only
ever improves on it in place.

Phase: 7 (0.5: Andreas, 2026-12-26, P118; 0.4 before that, P116)
Depends on: code/milestone-3.

Demo: in a Rust project with rust-analyzer on the path, go to
definition (`pathlamp ctl sym.definition name=dispatch --wait`) shows
the name-based Tier 1/2 answer at once and replaces it with the
precise one, upgraded in place, once rust-analyzer has indexed.

## Design notes (apply to all stories)

* A read-only client still has real protocol obligations: `initialize`,
  `initialized`, `didOpen` with the full text, `didClose`, `shutdown`,
  `exit`; and it must answer the server's own requests
  `workspace/configuration`, `client/registerCapability` and
  `window/workDoneProgress/create`. This list comes from knowledge of
  the LSP specification and was not re-fetched during research;
  checking it against the current specification is part of
  `lsp-lifecycle`.
* `$/progress` notifications are how a server reports indexing state;
  servers such as rust-analyzer take seconds to minutes to fully index
  a project (`docs/research/code-intelligence.md`, section 5), which
  is exactly why nothing in this milestone waits for one before
  answering.
* Types: `lsp-types` has had no release since 2024-06 and is
  effectively unmaintained; `gen-lsp-types` is generated from the
  official metamodel and stays current with it; `async-lsp` supports
  writing a client, not just a server. The transport story chooses
  between these and records why, rather than this document deciding
  for it.
* The LSP client runs on its own thread (`docs/architecture.md`,
  Process model: "No async runtime in v1 … Revisit when the LSP client
  arrives; it can own a runtime inside its own thread without changing
  this model"). If that thread needs an async runtime to drive
  `async-lsp` or similar, the runtime is confined to that thread; the
  rest of pathlamp stays on synchronous threads and channels.
* A table of our own, roughly 25 servers: language, program name,
  arguments, root markers, install hint. Not Helix's `languages.toml`
  (MPL-2.0, file-level copyleft) and not a derivative of it.
* A persistent daemon that keeps servers warm between invocations
  (prior art: lspmux) is in the backlog, not this milestone.

## Stories

* [ ] [Transport and process](milestone-4-language-servers/lsp-transport.md) — 5 pts
* [ ] [Lifecycle of a read-only client](milestone-4-language-servers/lsp-lifecycle.md) — 5 pts
* [ ] [Server table and discovery](milestone-4-language-servers/server-table.md) — 3 pts
* [ ] [Definition, references and relatives](milestone-4-language-servers/lsp-navigation.md) — 8 pts
* [ ] [Symbols from the server](milestone-4-language-servers/lsp-symbols.md) — 5 pts
* [ ] [Hover](milestone-4-language-servers/lsp-hover.md) — 3 pts
* [ ] [Progress and upgraded answers](milestone-4-language-servers/progress-and-upgrade.md) — 5 pts
* [ ] [Reading an Emacs `TAGS` file](milestone-4-language-servers/emacs-tags.md) — 3 pts (Andreas, 2026-12-25, P116)

Total: 37 pts
