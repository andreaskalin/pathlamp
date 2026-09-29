# Code track

Source code as a first-class kind of document, and navigation in it:
outline, go to definition, find references, callers and callees. This
track owns `codeless-source` (source and plain text into the document
model, language detection), `codeless-index` (the tree-sitter symbol
index, external index providers, ranking, the provider interface) and
`codeless-lsp` (a read-only language server client). It also owns the
`sym` and `lsp` command namespaces reserved for it by
`docs/command-api.md`.

The track is built in tiers, so the tool is useful the moment it opens
a file on a fresh remote machine with nothing installed, and gets
better as more is available: no index, then bundled tree-sitter
grammars, then an index already in the project, then a language server
on the path. A lower tier answers at once; a higher tier upgrades the
answer when it responds. The reader is never blocked on an index or a
server.

This track exists on its own because code navigation is a large,
self-contained problem with its own dependency chain (grammars, index
formats, the LSP protocol) and its own licence risks, separate from
markdown rendering and from the terminal UI. It sits after markdown and
the first slice of the TUI are in place, because source viewing reuses
the highlighter markdown built and the wide-content layout the TUI
built, and it sits ahead of nothing else: no other track depends on
`sym` or `lsp`.

Execution order: milestone 1 is phase 4. Milestones 2 and 3 are phase
5. Milestone 4 is phase 6.

Design stances:

* **A source file is a document of lines, not a fenced code block.**
  markless wraps a source file in a markdown fence
  (`` format!("```{language}\n{content}\n```") ``), so a line that
  starts with a fence would end the block early, and there are no line
  numbers or source-range mapping at all
  (`docs/research/markless.md`, section 3). codeless models a source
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
* **Name-based navigation gives a picker.** Without a language server,
  tree-sitter's `tags.scm` gives go-to-definition with "no scope,
  import or type resolution", so multiple candidates are the normal
  case, not an error (`docs/research/code-intelligence.md`, section
  2). codeless ranks and returns them rather than guessing.
* **Nothing is downloaded.** Language servers are discovered on
  `$PATH` only. Zed was criticised for downloading binaries without
  consent and later added a worktree-trust mechanism
  (`docs/research/code-intelligence.md`, section 5). codeless is
  routinely used on remote hosts reached over ssh, where an
  unannounced download is worse than an inconvenience.
* **External indexes are read, never required.** A `tags` file or a
  `.codegraph/` directory upgrades the answer when present, but every
  feature this track builds works without one, on the tree-sitter tier
  alone.
* **GPL tools are run, never linked.** universal-ctags is GPL-2.0 and
  GNU Global's licence is unverified in the research
  (`docs/research/code-intelligence.md`, sections 3 and 4). Running
  them as subprocesses and reading their output creates no licence
  obligation on codeless; linking their code would.
* **A curated grammar set.** Compiling in every available tree-sitter
  grammar is expensive: arborium's author reports rustdoc growing from
  22 MB to 171 MB with all 96 grammars compiled in
  (`docs/research/code-intelligence.md`, section 1). codeless links a
  curated set of about twelve languages statically instead of chasing
  coverage.
* **Our own table of language servers.** Helix's `languages.toml` is
  MPL-2.0, which is file-level copyleft; using it, or a file derived
  from it, would put that obligation on a file of ours
  (`docs/architecture.md`, Stack; `docs/research/code-intelligence.md`,
  section 9). A smaller table of our own, in the tens rather than the
  hundreds of entries, avoids the question entirely.

## Milestones

* [ ] **Milestone 1 — Source viewing** ([milestone-1-source-viewing.md](milestone-1-source-viewing.md)) — 20 pts
  Source files as documents: highlighted, with line numbers, sane
  tabs, and long lines handled, on Tier 0/1 alone.
  Demo: `codeless src/main.rs:120:5` opens the file at that line,
  highlighted, with tabs expanded per `.editorconfig`.
* [ ] **Milestone 2 — Tree-sitter tier** ([milestone-2-tree-sitter.md](milestone-2-tree-sitter.md)) — 31 pts
  Outline, go to definition and find references for a curated set of
  bundled languages, with nothing installed and no external index.
  Demo: `codeless ctl sym.definition name=dispatch --wait` returns
  ranked candidates from the bundled grammars alone.
* [ ] **Milestone 3 — External indexes** ([milestone-3-external-indexes.md](milestone-3-external-indexes.md)) — 21 pts
  A provider interface that merges the tree-sitter tier with an
  index the project already has: `tags` or `.codegraph/`.
  Demo: in a project with a `.codegraph/` directory,
  `codeless ctl sym.callers name=dispatch --wait` lists real callers.
* [ ] **Milestone 4 — Language servers** ([milestone-4-language-servers.md](milestone-4-language-servers.md)) — 34 pts
  A read-only LSP client that upgrades navigation answers in place
  once a server on `$PATH` has indexed, and adds hover.
  Demo: go to definition in a Rust project shows the name-based
  answer at once, then the precise one once rust-analyzer responds.

Total: 106 pts across 4 milestones.
