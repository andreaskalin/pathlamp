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

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-5-tree-sitter/notes.md).

## Stories

* [x] [The grammar feature](milestone-5-tree-sitter/grammar-feature.md) — 6 pts
* [x] [CI with grammars](milestone-5-tree-sitter/ci-with-grammars.md) — 3 pts
* [x] [Tree-sitter symbols](milestone-5-tree-sitter/tree-sitter-symbols.md) — 5 pts
* [x] [Queries of your own](milestone-5-tree-sitter/query-overrides.md) — 3 pts
* [x] [Closing the mutants gaps](milestone-5-tree-sitter/mutants-gaps.md) — 2 pts (from the milestone's mutants run, 2026-10-30)

Total: 19 pts
