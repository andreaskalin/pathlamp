# Code track

Source code as a first-class kind of document, and navigation in it:
outline, go to definition, find references, callers and callees. This
track owns `pathlamp-source` (source and plain text into the document
model, language detection), `pathlamp-index` (the symbol index and
its cache, the symbol sources, ranking, the provider interface,
external index providers) and `pathlamp-lsp` (a read-only language
server client). It also owns the `sym` and `lsp` command namespaces
reserved for it by `docs/command-api.md`, and the scope tier's rule
files in `pathlamp-highlight`.

The track is built in tiers, so the tool is useful the moment it opens
a file on a fresh remote machine with nothing installed, and gets
better as more is available: no index, then the files themselves
(symbols from the highlighter's scopes always, and from tree-sitter
grammars where the binary has them), then an index already in the
project, then a language server on the path. A lower tier answers at
once; a higher tier upgrades the answer when it responds. The reader
is never blocked on an index or a server.

This track exists on its own because code navigation is a large,
self-contained problem with its own dependency chain (grammars, index
formats, the LSP protocol) and its own licence risks, separate from
markdown rendering and from the terminal UI. It sits after markdown and
the first slice of the TUI are in place, because source viewing reuses
the highlighter markdown built and the wide-content layout the TUI
built, and it sits ahead of nothing else: no other track depends on
`sym` or `lsp`.

Execution order: milestone 1 is phase 4. Milestones 2, 5 and 3 are
phase 5, in that order. Milestone 4 is phase 7 (0.5).

Design stances:

* **A source file is a document of lines, not a fenced code block.**
  markless wraps a source file in a markdown fence
  (`` format!("```{language}\n{content}\n```") ``), so a line that
  starts with a fence would end the block early, and there are no line
  numbers or source-range mapping at all
  (`docs/research/markless.md`, section 3). pathlamp models a source
  file the way it models everything else: `line` blocks with `token`
  spans, each carrying its source range, so line numbers, highlighting
  and precise navigation all fall out of the same document model used
  for markdown.
* **Answers at once, better answers later.** A lower tier answers
  immediately; a higher tier upgrades the answer when it responds. The
  reader never waits for a language server to index, which research
  confirms can take "seconds to minutes"
  (`docs/research/code-intelligence.md`, section 5). This is why the
  provider interface (milestone 3) is designed around merging tiers
  and upgrading in place, before the LSP tier (milestone 4) exists to
  need it.
* **Scopes first, tree-sitter as a feature** (Andreas, 2026-10-12;
  D6, D7, P50; `docs/research/tree-sitter-consequences.md`). The
  highlighter's scopes already give an outline as good as tree-sitter's
  tags for Rust, Go, Python, C and JavaScript, in pure Rust, for every
  syntax two-face bundles. So tier 1's first source is the scopes,
  driven by a rule file per language, and tree-sitter is a cargo
  feature, on in release binaries, that wins per language where it
  has a working query and adds nesting and extents. "Negative
  consequences are what is important, not some no C dependencies
  dogma": the consequence that mattered was a build error for whoever
  lacks a C toolchain, and the feature removes it. No one ever gets a
  build error.
* **A language is a rule file, not code.** Adding a language to the
  scope tier is a few lines of TOML naming which scopes are
  definitions, of which kind, and which to ignore; a user drops one
  into the configuration directory without rebuilding, and a query
  for tree-sitter the same way. Hard-coded support is the exception
  (a grammar needs a rebuild), never the rule.
* **Name-based navigation gives a picker.** Without a language server,
  tree-sitter's `tags.scm` and the scopes alike give go-to-definition
  with "no scope, import or type resolution", so multiple candidates
  are the normal case, not an error
  (`docs/research/code-intelligence.md`, section 2). pathlamp ranks
  them and opens them as a `results` document rather than guessing.
* **Nothing is downloaded.** Language servers are discovered on
  `$PATH` only. Zed was criticised for downloading binaries without
  consent and later added a worktree-trust mechanism
  (`docs/research/code-intelligence.md`, section 5). pathlamp is
  routinely used on remote hosts reached over ssh, where an
  unannounced download is worse than an inconvenience.
* **External indexes are read, never required.** A `tags` file or a
  `.codegraph/` directory upgrades the answer when present, but every
  feature this track builds works without one, on the scope tier
  alone.
* **GPL tools are run, never linked.** universal-ctags is GPL-2.0 and
  GNU Global's licence is unverified in the research
  (`docs/research/code-intelligence.md`, sections 3 and 4). Running
  them as subprocesses and reading their output creates no licence
  obligation on pathlamp; linking their code would.
* **Ten grammars, measured.** The research measured the twelve
  proposed grammars at 22.6 MB of binary, Julia and C# being 12 MB of
  it with no usable query, while their scope outlines were fine. The
  feature covers the other ten (about 10 MB); the two stay on the
  scope tier, a default to revisit. Queries come from the grammar
  crates (MIT) or are written here; never Helix's (MPL-2.0, D2).
* **Our own table of language servers.** Helix's `languages.toml` is
  MPL-2.0, which is file-level copyleft; using it, or a file derived
  from it, would put that obligation on a file of ours
  (`docs/architecture.md`, Stack; `docs/research/code-intelligence.md`,
  section 9). A smaller table of our own, in the tens rather than the
  hundreds of entries, avoids the question entirely.

## Milestones

* [x] **Milestone 1 — Source viewing** ([milestone-1-source-viewing.md](milestone-1-source-viewing.md)) — 27 pts
  Source files as documents: highlighted, with line numbers, sane
  tabs, and long lines handled, on Tier 0/1 alone.
  Demo: `pathlamp src/main.rs:120:5` opens the file at that line,
  highlighted, with tabs expanded per `.editorconfig`.
* [x] **Milestone 2 — Code navigation** ([milestone-2-code-navigation.md](milestone-2-code-navigation.md)) — 49 pts
  Outline, go to definition, find references and a project index
  from the highlighter's scopes, for every bundled language, by rule
  files; the contents pane and `] ]` for code.
  Demo: `t` on a Rust file lists its functions; `pathlamp ctl
  sym.definition name=dispatch` returns ranked candidates with
  nothing installed.
* [ ] **Milestone 3 — External indexes** ([milestone-3-external-indexes.md](milestone-3-external-indexes.md)) — 34 pts
  A provider interface that merges tier 1 with an index the project
  already has: `tags` or `.codegraph/`.
  Demo: in a project with a `.codegraph/` directory,
  `pathlamp ctl sym.callers name=dispatch --wait` lists real callers.
* [ ] **Milestone 4 — Language servers** ([milestone-4-language-servers.md](milestone-4-language-servers.md)) — 37 pts
  A read-only LSP client that upgrades navigation answers in place
  once a server on `$PATH` has indexed, and adds hover.
  Demo: go to definition in a Rust project shows the name-based
  answer at once, then the precise one once rust-analyzer responds.
* [x] **Milestone 5 — Tree-sitter** ([milestone-5-tree-sitter.md](milestone-5-tree-sitter.md)) — 19 pts
  Ten grammars and their queries behind the cargo feature
  `tree-sitter`, on in release binaries, winning per language: nesting
  in the contents pane, clean C++ and TypeScript, user queries.
  Demo: `cargo build --release --features tree-sitter`; the contents
  pane of a Python file indents methods under their class; `cargo
  build --release` needs no C compiler.
* [ ] **Milestone 6 — Formatted data** ([milestone-6-formatted-data.md](milestone-6-formatted-data.md)) — 51 pts
  JSON and XML written on one line, shown indented as a view of the
  same text, mapped back to the file; copy gives the original.
  Demo: `pathlamp response.json` (one line) opens indented; a selection
  copies the original text.

Total: 217 pts across 6 milestones.
