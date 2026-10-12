# Queries of your own

As a reader with a release binary
I want to replace a bundled `tags.scm` from my configuration
directory
so that a query that misses a construct, or one that is broken as
shipped, is mine to fix without a rebuild, as a rule file is.

## Refinement

* `<config>/queries/<language>/tags.scm` replaces the bundled query of
  that language wholly; the path is the one Helix and nvim-treesitter
  users know, so a query written for the same grammar version drops
  in. It is read by `codeless-core`'s configuration loading
  (`config_files.rs`, beside the rule files of `user-rules`) and
  handed to `codeless-index` as text; the registry compiles it at
  start and after `config.reload`.
* A query for a language the feature has no grammar for is ignored
  with a message (file and reason, as configuration errors are
  reported); so is one that does not compile, or that captures a kind
  outside the vocabulary; the bundled query stays in effect.
  codeless never fails to start over a query.
* `sym.rules language?` (`user-rules`) also reports the query in
  effect when the binary has the feature and a grammar for the
  language: `query` (its text) and `query_source` (`builtin` or the
  user file's path). Without the feature the two fields are absent.
  `docs/command-signatures.md` says so.
* `docs/configuration.md` gains a paragraph under the rule files: the
  path, that it needs a binary built with `tree-sitter`, that a
  query is for the grammar version the binary has (`sym.rules` prints
  it in `query_source`'s builtin case as `builtin (tree-sitter-rust
  0.24.2)`), and that the licence of a query a user installs is the
  user's business.
* Out of scope: user grammars (a rebuild, by design), `locals.scm`,
  merging a user query with the bundled one.

## Acceptance criteria

- [ ] With `queries/rust/tags.scm` in a temporary configuration
      directory that captures only `function_item` as
      `@definition.function`, `codeless run sym.outline
      path=fixture.rs` (feature on) lists the functions and no struct;
      without the file, all of them.
- [ ] A user query that does not compile, and one capturing
      `@definition.widget`, are each reported with the file's path and
      the reason in the start-up message of a headless session and in
      `config.sources`' failures; the bundled query stays in effect;
      the session starts.
- [ ] `codeless run sym.rules language=rust` (feature on) returns
      `query` and `query_source: "builtin (tree-sitter-rust <version>)"`;
      with the user file, its path; without the feature, neither
      field.
- [ ] In a session, after the user query is written and
      `config.reload` called, the open Rust fixture's outline reflects
      it once its new highlighting job finishes.
- [ ] A query file for `julia` (no grammar) is reported as ignored and
      changes nothing.

## Execution notes

* **Crates:** codeless-core (`config_files.rs`, `commands/sym.rs`),
  codeless-index (compiling a given query text; reporting errors as
  values, never panicking).
* **Commands:** sym.rules (gains `query`, `query_source` with the
  feature); config.reload.
* **Depends on:** tree-sitter-symbols.
* **Model:** sonnet.
