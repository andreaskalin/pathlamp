# The symbol commands' candidate lookup is on its own

As a maintainer
I want the lookup of candidates in `sym.rs` as a module of its own
so that language servers can be added as one more source.

## Refinement

* Part of the refactoring review of 2026-12-05. The language servers
  (code 4, in 0.5) add a source of answers here.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-core.
* **Depends on:** nothing.
* **Model:** sonnet.

## Adjusted (2026-12-31, against the code)

* **Read.** The interface the story asks for exists: `Provider`, `Hint`, `Query`, `Tier`, `merge` and `rank` in pathlamp-index, and `crates/pathlamp-core/src/commands/providers/`. `sym/calls.rs` and `sym/fill.rs` are already apart. What is left is to move code.
* `crates/pathlamp-core/src/commands/sym.rs` has 1,784 lines. The lookup: `Found` 397, `Later` 416, `Origins` 429, `open_documents` 455, `index_of` 475, `tier_one_answers` 487, `symbols_named` 510, `Heard` 597, `ask_providers` 616, `merged` 689, `checked` 868, `ensure_index` 888, `known` 904. Users: `search` 711, `definitions` 1022, `upgraded` 1220, `uses` 1340, `calls.rs`, `doc.rs` (1837, 1866, 1947), `nav.rs` 269.
* **Order with 0.5:** its story lsp-definition (go to a definition through a language server) changes `Named` (758) and the filters in `symbols_named`. Do this story **before** it, or let the 0.5 session do it as its first step. Two branches that move and change the same lines would be a hard merge.

Acceptance criteria (replace):

- [ ] The lookup is in `commands/sym/lookup.rs`; `sym.rs` holds the commands and their parameters.
- [ ] The commands, `doc.rs` and `nav.rs` reach it through a few `pub(crate)` functions; nothing else becomes public.
- [ ] No behaviour changes: the tests `crates/pathlamp-core/tests/sym_*.rs` pass without an edit.

* **Crates:** core. No red commit (`--allow-none`). **Split roles:** no. **Points:** 2 (was 3). **Model:** sonnet.
