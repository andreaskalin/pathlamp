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

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The interface: `codeless_index::SymbolSource`
    (`crates/codeless-index/src/source.rs`), `id()` and
    `symbols(language, text) -> Option<Vec<SymbolSpan>>`, and
    `located(path, text, spans)` which makes `Symbol`s of the spans
    with the file's `TextStore` (`offset_to_pos`), at level 1 and with
    no extent. `ScopeSource::with_rules` shows the shape of a source:
    an id of its own version and a hash of its inputs
    (`crate::hash`, FNV-1a, `lib.rs`), loading its heavy part on first
    use (`OnceLock`). The crate's `Cargo.toml` has no `[features]`.
  * `SymbolSpan` is `codeless_highlight::SymbolSpan`
    (`crates/codeless-highlight/src/lib.rs`), re-exported by the index
    crate: `name`, `kind`, `role` and the `range` of the name in the
    text. It has no extent, and it belongs to the scope tier's crate,
    so this story does not grow it: the trait returns a type of the
    index crate, `Found { name, kind, role, range, extent:
    Option<Range<usize>> }`, which `ScopeSource` fills from a
    `SymbolSpan` with no extent, and `located` gives every symbol its
    `level` from the extents: a definition whose extent lies strictly
    inside another definition's is one deeper. Written once, in
    `located`, for every source that knows extents.
  * The vocabulary: `codeless_model::SymbolKind` (`class`, `function`,
    `method`, `interface`, `module`, `type`, `macro`, `constant`,
    `variable`, `section`) and `SymbolRole`; `Symbol` has `extent` and
    `level` already (`crates/codeless-model/src/lib.rs`), and so has
    the cache's `StoredSymbol` (`cache.rs`): nothing in the model or
    the cache format changes for this story.
  * Fixtures: `fixtures/code/symbols.{rs,py,ts,js,go,c,cpp,java,sh,toml,jl,cs}`,
    each with a header naming its definitions; the tests of the scope
    tier read them with a `fixture(name)` helper
    (`crates/codeless-highlight/tests/symbols.rs`). The language ids
    are `codeless_source::detect_language`'s
    (`crates/codeless-source/src/detect.rs`): `shell` for `.sh`, `.bash`
    and `.zsh`, `cpp`, `csharp`, `julia`, `typescript` for `.ts` **and
    `.tsx`**, `javascript` for `.js` and `.jsx`.
  * Licences: `deny.toml` has `[graph] all-features = true`, so one
    `cargo deny check` covers the feature on and off, and its
    allow-list has MIT. The third-party check
    (`xtask/src/licences.rs::check_third_party`) reads
    `cargo metadata --locked` and compares the non-member packages
    with the rows of `THIRD-PARTY.md`, both ways. Without
    `--all-features` an optional dependency is not in that metadata,
    so the grammar rows would be "listed but not a dependency": the
    check gains `--all-features`, and then requires every crate the
    feature pulls in (`cc`, `tree-sitter`, `tree-sitter-language`,
    `tree-sitter-tags`, the ten grammars, and whatever they bring,
    which the check's own message will name).
* **What the story got wrong or left open.**
  * `queries/bash/tags.scm` is `queries/shell/tags.scm`: the language
    id is `shell`, and query-overrides looks the user's file up by
    language id. The registry maps `shell` to the bash grammar (a zsh
    file is parsed as bash; tree-sitter recovers from errors, and the
    tags it still finds are kept).
  * TSX is question 1 of the milestone: with the default, the trait's
    `symbols` takes the file's path beside the language, `ScopeSource`
    ignores it, and the registry picks `LANGUAGE_TSX` for a path
    ending in `.tsx`; `.jsx` needs nothing (the JavaScript grammar
    parses JSX).
  * "A fixture manifest naming a GPL-only grammar fails `cargo deny`"
    cannot be tested without a network (a fixture workspace needs a
    lock file and the crates); it is dropped. The allow-list is the
    policy; the proof that the ten are MIT is the third-party check
    with `--all-features`, whose rows carry the licence.
  * The release-size report is question 2 (default: `cargo xtask
    size`, a task of its own, not part of `ci`).
  * The level is not the source's to compute (the first version said
    "`level` from the nesting of extents" inside the source); it is
    `located`'s, see above, so the property test over it is one test
    for every source.
  * `tree-sitter-tags` 0.27: `TagsConfiguration::new(language,
    tags_query, locals_query)` (the locals query may be empty),
    `TagsContext::generate_tags(&config, bytes, None)` yields `Tag`s
    with `range` (the extent), `name_range`, `is_definition` and a
    `syntax_type_id` that `config.syntax_type_name(id)` turns into the
    `X` of `@definition.X` or `@reference.X`. The implementer verifies
    these names against the crate's documentation first; a capture
    name outside the vocabulary in a shipped query fails the
    registry's test, in a user's query it is an error value
    (query-overrides).
  * Hostile input: a property test per grammar over arbitrary text
    (`proptest` strings, including the 20 000-line fixture with bytes
    flipped) asserts no panic and every range inside the text. The
    research asked for "a fuzz run over the bash scanner"; this is the
    bounded version of it.
* **Files touched:** `Cargo.toml` (workspace dependencies: `tree-sitter`,
  `tree-sitter-tags`, `tree-sitter-language`, the ten grammar crates),
  `crates/codeless-index/Cargo.toml` (`[features] tree-sitter = [...]`,
  the optional dependencies), `crates/codeless-core/Cargo.toml` and
  `crates/codeless/Cargo.toml` (`tree-sitter = ["codeless-index/tree-sitter"]`,
  forwarded through core), `crates/codeless-index/src/lib.rs`,
  `source.rs` (`Found`, `located` with levels, the path parameter),
  `tree_sitter/mod.rs` (the source), `tree_sitter/registry.rs` (the
  ten languages, their `LanguageFn`s and query texts),
  `queries/shell/tags.scm`, `queries/toml/tags.scm` (new),
  `tests/tree_sitter.rs`, `tests/source.rs` (levels), `xtask/src/licences.rs`
  (`--all-features`), `THIRD-PARTY.md`. `cfg(feature = "tree-sitter")`
  appears in `codeless-index` only.
* **Split roles:** none (no sanitising, no source mapping, no main
  loop). The orchestrator reads the C-facing surface (the parser
  calls, the byte ranges taken from tags) before merging.
* **Points 5 → 6**: the trait's new type and the levels in `located`,
  the path parameter, the hostile-input tests and the third-party
  check are new to the story.
* **Model:** opus.

## Acceptance criteria

- [ ] `cargo build` (default) produces a binary whose `cargo metadata`
      dependency graph has no `cc`, `tree-sitter` or `tree-sitter-*`
      crate; `cargo build --features tree-sitter` links the ten
      grammars, and `cargo test --features tree-sitter` passes.
- [ ] With the feature, `TreeSitterSource::symbols` on the Rust,
      Python, TypeScript, JavaScript, Go, C, C++, Java, shell and TOML
      fixtures of `scope-symbols` returns the definitions each fixture's
      header lists, with `extent` set, `method` for methods, and (after
      `located`) a `level` of 2 for a method inside a class or `impl`;
      for `julia` and `csharp` it returns `None`; a `.tsx` path is
      parsed with the TSX grammar (question 1).
- [ ] Every shipped query compiles under `tree-sitter-tags` and uses
      only the vocabulary's kinds (one test over the registry); the
      own shell and TOML queries have a fixture each.
- [ ] `THIRD-PARTY.md` lists the ten grammar crates, `tree-sitter`,
      `tree-sitter-tags`, `tree-sitter-language`, `cc` and every other
      crate the feature brings, with their licences; the third-party
      check reads `cargo metadata --all-features` and passes; `cargo
      deny check` passes (its graph already has every feature on).
- [ ] `cargo xtask size` (question 2) prints the release binary's size
      with and without the feature, numeric, and "As built" records
      both.
- [ ] Property test: for any fixture text, every symbol the source
      returns has `location` inside `extent`, `extent` inside the
      text, and a `level` equal to one plus the number of definitions
      whose extent strictly contains its; and for any text at all, in
      every covered language, the source returns without panicking and
      every range is inside the text.

## Execution notes

* **Crates:** codeless-index (the feature, the registry, the source,
  `queries/shell/tags.scm`, `queries/toml/tags.scm`), codeless-core and
  codeless (feature forwarding), xtask (the third-party check with
  `--all-features`, the size task), `THIRD-PARTY.md`.
* **Commands:** none (the source is chosen by `tree-sitter-symbols`).
* **Depends on:** code/milestone-2 symbol-index.
* **Model:** opus.
