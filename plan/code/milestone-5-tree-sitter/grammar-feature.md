# The grammar feature

As a maintainer
I want ten tree-sitter grammars and their tags queries compiled in
behind a cargo feature, licence-audited, with the default build still
free of C
so that the release binaries navigate C++ and TypeScript better than
scopes can, and whoever builds without a C toolchain never sees an
error.

## Refinement

* **Rewritten 2026-10-12 (P50, D6, D7).** The first version linked
  twelve grammars into every build and measured afterwards; the
  research has measured (`docs/research/tree-sitter-consequences.md`).
* **The feature** is `tree-sitter` on `codeless-index`, forwarded by
  `codeless-core` and the `codeless` binary (`codeless/tree-sitter`),
  off by default. With it off, `cargo tree` of the default build has
  no `cc`, no `tree-sitter` and no grammar crate: a check in `cargo
  xtask ci` reads `cargo metadata` for the default features and fails
  if any of those appears (the proof that the hard rule holds; see
  `ci-with-grammars`). `cfg(feature = "tree-sitter")` appears in
  `codeless-index` only; core and the binary see a `SymbolSource` that
  exists or not.
* **The languages** (D6): Rust, Python, TypeScript (with TSX),
  JavaScript, Go, C, C++, Java, Bash, TOML, through the crates the
  research listed (`tree-sitter-rust` 0.24, `-python` 0.25,
  `-typescript` 0.23, `-javascript` 0.25, `-go` 0.25, `-c` 0.24,
  `-cpp` 0.23, `-java` 0.23, `-bash` 0.25, `-toml-ng` 0.7), against
  `tree-sitter` and `tree-sitter-tags` 0.27, all MIT. Julia and C#
  stay on the scope tier (12 MB, no usable query). The registry maps
  a language id (`codeless_source::detect_language`'s) to its
  `LanguageFn` and its query text; `tsx` is `typescript`'s second
  grammar, chosen by extension.
* **Queries.** `tags.scm` from the grammar crate for the eight that
  ship one (the crate's `TAGS_QUERY` constant; MIT with the grammar);
  written for this project for Bash (function definitions, calls) and
  TOML (tables as `section`, keys as `variable`), MIT, ours. Never
  Helix's (MPL-2.0, D2); aerial.nvim's (MIT) may be read for the
  shapes, with attribution in `THIRD-PARTY.md` if a line is taken.
  Each query is compiled once at start (`tree-sitter-tags`'
  `TagsConfiguration`); a query the crate rejects fails a test, as
  C#'s did.
* **The source.** `TreeSitterSource: SymbolSource` (the interface of
  `symbol-index`): parse, run the tags configuration, and map each
  tag: `@definition.X` to the vocabulary (`class`, `function`,
  `method`, `interface`, `module`, `type`, `macro`, `constant`,
  `variable`; any other `X` fails a test for a shipped query, and is
  an error for a user's, `query-overrides`), `@reference.*` to
  `reference`, `name_range` to `location`, `range` to `extent`,
  `level` from the nesting of extents (a definition whose extent lies
  inside another's is one deeper). `docs` are dropped. The `id` is the
  grammar crate's version plus the query's hash.
* **Licences and size.** Every grammar crate and both own queries in
  `THIRD-PARTY.md`; `cargo deny check` passes with the feature on and
  off. `cargo xtask ci` prints the release binary's size with and
  without the feature, and "As built" records them (the research:
  about 10 MB for these ten; the binary was 14.4 MB).
* Out of scope: choosing the source per language in the outline and
  the index (`tree-sitter-symbols`), the musl job
  (`ci-with-grammars`), user queries (`query-overrides`), highlighting
  with tree-sitter (backlog), `locals.scm`.

## Acceptance criteria

- [ ] `cargo build` (default) produces a binary whose `cargo metadata`
      dependency graph has no `cc`, `tree-sitter` or `tree-sitter-*`
      crate; `cargo build --features tree-sitter` links the ten
      grammars, and `cargo test --features tree-sitter` passes.
- [ ] With the feature, `TreeSitterSource::symbols` on the Rust,
      Python, TypeScript, JavaScript, Go, C, C++, Java, shell and TOML
      fixtures of `scope-symbols` returns the definitions each fixture's
      header lists, with `extent` set, `method` for methods, and a
      `level` of 2 for a method inside a class or `impl`; for `julia`
      and `csharp` it returns `None`.
- [ ] Every shipped query compiles under `tree-sitter-tags` and uses
      only the vocabulary's kinds (one test over the registry); the
      own Bash and TOML queries have a fixture each.
- [ ] `THIRD-PARTY.md` lists the ten grammar crates, `tree-sitter`,
      `tree-sitter-tags` and `tree-sitter-language` with their
      licences, and `cargo deny check` passes with and without the
      feature; a fixture manifest naming a GPL-only grammar fails it.
- [ ] `cargo xtask ci` reports the release binary's size with and
      without the feature, numeric, in its output.
- [ ] Property test: for any fixture text, every symbol the source
      returns has `location` inside `extent`, `extent` inside the
      text, and a `level` equal to one plus the number of definitions
      whose extent strictly contains its.

## Execution notes

* **Crates:** codeless-index (the feature, the registry, the source,
  `queries/bash/tags.scm`, `queries/toml/tags.scm`), codeless-core and
  codeless (feature forwarding), xtask (the no-C check, the size
  report), `THIRD-PARTY.md`, `deny.toml`.
* **Commands:** none (the source is chosen by `tree-sitter-symbols`).
* **Depends on:** code/milestone-2 symbol-index.
* **Model:** opus.
