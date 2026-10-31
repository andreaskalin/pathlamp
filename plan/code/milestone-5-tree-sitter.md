# Milestone 5 — Tree-sitter

Goal: better symbols for the languages that matter most, as a cargo
feature: tree-sitter grammars and `tags.scm` queries compiled into the
release binaries, winning per language over the scope tier where they
have a working query, adding nesting and extents, and cleaning up what
scopes get wrong in C++ and TypeScript. The default build stays free
of C, so `cargo install` and a static musl build without `musl-gcc`
work exactly as before; no one ever gets a build error.

Decided 2026-10-12 (D6, D7, P50) after
`docs/research/tree-sitter-consequences.md`. The research measured
22.6 MB for twelve grammars, of which Julia and C# are 12 MB with no
usable query; so the feature covers ten and those two stay on the
scope tier, a default Andreas can revisit.

Phase: 5
Depends on: code/milestone-2.

Demo:
```
cargo build --release --features tree-sitter
target/release/codeless run sym.outline path=crates/codeless-core/src/commands/doc.rs | jq '.source, [.symbols[] | select(.level > 1)] | length'
cargo build --release                                # no C compiler needed
```
In the viewer, with the feature: the contents pane of a Python file
indents methods under their class.

Shown to Andreas on 2026-10-31 (`main` at b303327, release builds with
and without the feature): the contents pane of a Python file nests
methods under their classes, a nested class under its class; without
the feature it is flat. `sym.outline` of `commands/doc.rs` answers
`"tree-sitter"` and 10 nested symbols with the feature, `"scopes"`
and 0 without. Andreas noted the size (stripped: 24.6 MB with the
feature, 13.3 MB without) and wants it anyway; whether release builds
also ship a build without it is open. The pane shows no kind
(class, method), only the nesting.

## Design notes (apply to all stories)

* **The feature is `tree-sitter`**, on `codeless-index`, forwarded by
  `codeless-core` and the binary; off by default; on in the release
  binaries the project ships (release 2's packaging passes it). A
  user who builds from source chooses; one who installs a release
  builds nothing.
* **The grammars** are generated C, compiled by `cc` at build time and
  linked statically; no system library. They need a C compiler, which
  every host that links Rust has, except a musl target without
  `musl-gcc` (`musl-tools`), which is why the default build does not
  need them.
* **One source per language.** `codeless-index` holds the scope source
  and, with the feature, the tree-sitter source; a chooser gives
  tree-sitter the languages its registry has and the scopes the rest.
  There is no merge and no upgrade between the two: one answers. The
  tier stays tier 1 (`docs/architecture.md`), and `sym.*` results say
  which answered in `source`. Nothing above `codeless-index` changes
  when the feature is on, except the answers.
* **Kinds are the one vocabulary.** A `@definition.X` capture maps to
  it; a kind outside it is rejected. `name_range` is the location,
  `range` the extent, and `level` comes from the nesting of extents,
  so the contents pane indents methods under their class with the
  level it already draws by.
* **Queries are MIT or ours.** From the grammar crates where they ship
  one; written here for Bash and TOML; never Helix's (MPL-2.0, D2). A
  user overrides a query from the configuration directory, compiled
  at run time, so a broken shipped query (C#'s was) is repairable
  without a rebuild.
* **CI proves both halves**: the glibc job builds the default and a
  check asserts its dependency graph has no C; the musl job installs
  `musl-tools` and builds with the feature.
* Out of scope: highlighting with tree-sitter (backlog), `locals.scm`,
  grammars loaded at run time (`.so` or wasm: rejected by the
  research), Julia and C# grammars (revisit with Andreas), awk (no
  crate; a rule file covers it).

## Adjusted (2026-10-28, against the code)

Each story carries its own section. What applies to the milestone:

* **The code the milestone builds on.** `codeless-index`
  (`crates/codeless-index/src/`) has the `SymbolSource` trait
  (`source.rs`: `id()`, and `symbols(language, text)` returning
  `Option<Vec<SymbolSpan>>`), `ScopeSource` over a `RuleSet`,
  `located(path, text, spans)` (every symbol at level 1 with no
  extent), the `Index` (`index.rs`) and the `cache` (`cache.rs`,
  `VERSION` 1, one `source` id for the whole file; `StoredSymbol`
  already stores `extent` and `level`). `SymbolSpan` is
  `codeless-highlight`'s type (`src/lib.rs`: `name`, `kind`, `role`,
  `range` of the name) and has no extent, so a tree-sitter source
  cannot return it as it is. In `codeless-core`: `highlight.rs` is
  the highlighting job (`symbol_source(document, rules)` decides
  `Scopes` or `None` from the rules alone; `run` collects each
  chunk's scope symbols; `Highlights::extract` does the same for a
  file not open); `symbols.rs` has `Source { Scopes, None }` with
  `rename_all = "snake_case"`, `Outline` and `Definition` (with
  `extent`); `index.rs` has the `Indexing` slot (`set_rules`,
  `set_source`, `found_by`, the worker's `extract`); `commands/sym.rs`
  the five commands; `commands/config.rs::renew_rules` and
  `config_files.rs::load_rules` are the rule-file loading that
  query-overrides copies; `session.rs::set_symbol_source` is a test
  seam. The tui's `toc.rs` already indents by `level` and folds
  (`toc.collapse`, `toc.expand`); `crates/codeless-tui/tests/toc_code.rs`
  tests the pane on `fixtures/code/symbols.rs` with `viewing()`. The
  fixtures of scope-symbols are `fixtures/code/symbols.<ext>` (13
  languages), each with a header listing its definitions.
* **No cargo feature exists in the workspace** except
  `codeless-platform`'s `pty`. xtask (`xtask/src/main.rs`) has
  `--target` (`Options.target`, added by `cargo()`) and no
  `--features`; `CI_ORDER` is fmt, clippy, test, deny, third-party,
  publish-metadata, scripts. `.gitlab-ci.yml` runs `cargo xtask ci`
  on `rust:1` (glibc) and with `--target x86_64-unknown-linux-musl`;
  `cargo xtask ci-container` (`xtask/src/container.rs::parse_jobs`)
  parses that file and runs a job in a container. `deny.toml` has
  `all-features = true`, so one `cargo deny check` covers the feature
  on and off. The third-party check (`xtask/src/licences.rs`) runs
  `cargo metadata --locked` **without** `--all-features` and requires
  every package it lists to be in `THIRD-PARTY.md` and nothing else:
  with the grammar crates optional, it must pass `--all-features`, or
  the grammar rows in `THIRD-PARTY.md` would fail it.
* **Design notes, corrected.** (1) The trait's return type changes: a
  type of the index crate (`Found`: name, kind, role, the name's byte
  range, `extent: Option<Range<usize>>`), and `located` gives `level`
  from the nesting of extents for any source that has them, so the
  rule "one deeper inside another's extent" is written once. (2) The
  serialised name of the new `Source` variant must be `tree-sitter`
  (the contract), which needs `#[serde(rename = "tree-sitter")]`
  beside the `snake_case` rename. (3) Bash's language id is `shell`
  (`codeless-source/src/detect.rs`: `sh`, `bash`, `zsh`, `ksh`), so
  the own query lives at `queries/shell/tags.scm`, named by language
  id like the rule files and the user's `<config>/queries/<language>/`.
  (4) TSX: `detect_language` gives `typescript` for `.tsx` and the
  trait gets no path, so "chosen by extension" cannot be done today
  (question 1). (5) "The cache holds `source` per file" needs cache
  `VERSION` 2 and a `source` name on `FileEntry`; it is kept, because
  code 3's `source` field on `sym.definition` needs to know which
  source each candidate came from. (6) With tree-sitter chosen, the
  highlighting job still runs the scope pass (it costs under 3%,
  measured in scope-symbols) and discards its symbols; skipping it
  would need a highlighter per language. (7) Parsing untrusted files
  in C is a new attack surface (the research, section A): every
  grammar gets a property test over arbitrary text (no panic, every
  range inside the text), and the orchestrator reads the source's
  unsafe-free surface before merging.
* **Waves.** Wave 1: grammar-feature alone (the feature, the
  dependencies, the registry, the source, the two own queries, the
  trait's new type). Wave 2, in parallel worktrees: ci-with-grammars
  (`xtask/`, `.gitlab-ci.yml`) and tree-sitter-symbols
  (`codeless-index`, `codeless-core`, tui tests): disjoint files.
  Wave 3: query-overrides (needs the chooser and `sym.rules`).
* **Split roles:** none of the four by the guide's triggers (no
  sanitising, no layout source mapping, no main loop). The
  orchestrator runs `cargo xtask stress` before merging
  tree-sitter-symbols, which changes what the highlighting job's
  worker does.
* **Contracts.** Already in place: the crate table names the feature
  on `codeless-index`, the Stack table has the tree-sitter row, the
  tiers table and `command-signatures.md` say `source` is `scopes` or
  `tree-sitter`, and the `sym.rules` row has `query` and
  `query_source`. `CLAUDE.md`'s hard rule is unchanged (D7). The only
  possible contract edit is question 3 (a `grammar` field), the
  orchestrator's.
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) **TSX.** `.tsx` files are `typescript` to `detect_language`, and
  a symbol source is given the language and the text, not the path;
  the TSX grammar is TypeScript plus JSX and reads a plain `.ts` file
  wrongly only where it uses the old `<T>x` cast. Options: (a) the
  source gets the file's path too, and the registry picks the TSX
  grammar for `.tsx` (`ScopeSource` ignores the path); (b) always
  parse TypeScript with the TSX grammar; (c) a language id `tsx` in
  `codeless-source` and `codeless-highlight` [(a); blocks
  grammar-feature]. (2) **The binary-size report.** The story puts a
  release build into `cargo xtask ci`; that doubles CI's build time on
  runners that have already run out of disk. Options: a separate
  `cargo xtask size [--features tree-sitter]`, run by hand and recorded
  in "As built", or in `ci` as written [the separate task; blocks
  grammar-feature and ci-with-grammars]. (3) **How `sym.rules` names
  the grammar.** The story prints `query_source: "builtin
  (tree-sitter-rust 0.24.2)"`, a string a script would have to take
  apart, while `source` for rules is plain `builtin` or a path.
  Options: a third field `grammar` (`"tree-sitter-rust 0.24.2"`, one
  row of `docs/command-signatures.md`, the orchestrator's edit) with
  `query_source` plain, or the combined string as written [the
  `grammar` field; blocks query-overrides]. (4) **Query files in a
  build without the feature.** A reader who shares one configuration
  directory between a release binary and a `cargo install` build
  would see a message about every query file at every start of the
  default build. Options: the directory is not read at all without
  the feature, and `docs/configuration.md` says so; or one issue per
  file as for an unknown language [not read; blocks query-overrides].
* **Decided 2026-10-29 (P79):** all four as recommended. The `grammar`
  field of question 3 is in `docs/command-signatures.md`'s `sym.rules`
  row, edited by the orchestrator before dispatch.
* **Decided 2026-10-30 (P80):** Rust `impl` blocks are labelled
  `impl Point` / `impl Display for Point`, methods under them, and are
  not definitions of their type; a criterion of tree-sitter-symbols.
* **Points 15 → 17**: grammar-feature 5 → 6 (the trait's new type,
  levels from extents, the hostile-input tests, the third-party check
  with `--all-features`); ci-with-grammars 2 → 3 (`--features` through
  xtask, the no-C check with its test, the yml test, a container
  run); tree-sitter-symbols 5 and query-overrides 3 unchanged. Models:
  opus for grammar-feature and tree-sitter-symbols (cross-cutting:
  the job, the index, the cache, the store), sonnet for
  ci-with-grammars and query-overrides.

## Stories

* [x] [The grammar feature](milestone-5-tree-sitter/grammar-feature.md) — 6 pts
* [x] [CI with grammars](milestone-5-tree-sitter/ci-with-grammars.md) — 3 pts
* [x] [Tree-sitter symbols](milestone-5-tree-sitter/tree-sitter-symbols.md) — 5 pts
* [x] [Queries of your own](milestone-5-tree-sitter/query-overrides.md) — 3 pts
* [x] [Closing the mutants gaps](milestone-5-tree-sitter/mutants-gaps.md) — 2 pts (from the milestone's mutants run, 2026-10-30)

Total: 19 pts
