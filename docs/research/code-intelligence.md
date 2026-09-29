# Research: code intelligence, highlighting, search, blame, licenses

*Investigated 2026-09-27 by a research subagent. Versions and licenses
come from the crates.io API and GitHub API/raw files fetched that day
unless marked. **CNV** = could not verify in that session.*

## Conclusion: proposed tiering

- **Tier 0 (no index, v1):** comrak outline, syntect + two-face,
  in-document regex search, path/link detection verified against the
  filesystem, `ignore` + grep crates for project search, fuzzy file
  picker.
- **Tier 1 (bundled tree-sitter):** curated static grammars with
  `tags.scm` and `locals.scm` for outline and name-based
  definition/reference pickers. Optional in-memory or cached index.
- **Tier 2 (external index, read-only, auto-detected):** existing `tags`
  file, then `.codegraph/codegraph.db` (schema-version gated, or via CLI
  `--json`), then `index.scip`.
- **Tier 3 (LSP):** opt-in, `$PATH` discovery, asynchronous upgrade of
  Tier 0-2 answers, optional warm daemon, no auto-download.

## 1. Syntax highlighting

| Option | Version | License | Languages | Notes |
|---|---|---|---|---|
| syntect | 5.3.0 (2025-09-27) | MIT | ~61 default syntaxes | Regex-based Sublime grammars. `default-fancy` feature is pure Rust (no Oniguruma C dep), which helps static musl builds. |
| two-face | 0.5.2+bat-0.26.1 (2026-08-07) | MIT OR Apache-2.0 | 140 listed in README (61 overlap syntect defaults) | bat's curated set. README: about 0.6 MiB binary increase over syntect (961 KiB vs 360 KiB syntax dump). Repo moved to Codeberg. A few syntaxes are excluded under fancy-regex. Embedded syntaxes carry their own licenses; an `acknowledgement` module exposes them. |
| tree-sitter + tree-sitter-highlight | 0.27.0 (2026-08-30) | MIT | per-grammar crates | Grammars are generated C, statically linkable. You must supply `highlights.scm` / `injections.scm` yourself. |
| inkjet | 0.11.1 (2024-09) | MIT OR Apache-2.0 | ~70 (CNV) | GitHub repo is **archived**. Crate is 24.5 MB of source. Avoid. |
| syntastica | 0.6.1 (2025-06) | MPL-2.0 | CNV | Low adoption (about 2.4k recent downloads). The complete parser collection needs git and network at build time. |
| tree-house (Helix) | 0.4.0 (2026-05-31); bindings 0.3.2 | MPL-2.0 | none bundled | Helix's highlighter since 25.07, with correct injection handling. README warns of breaking changes and WIP docs. |
| arborium | 2.18.2 (2026-08-28) | MIT OR Apache-2.0 | README ~70 default; author's article says 96 | Exists (bearcove). Static grammar crates behind feature flags, ANSI output. One GPL-3.0 grammar (nginx) is opt-in via `gpl-grammars`. |
| Helix runtime grammars | Helix 25.07.1 (2025-07-18) is still the latest release | MPL-2.0 | 342 languages / 303 grammars in master `languages.toml` | `hx --grammar fetch/build` needs git and a C compiler at runtime, which conflicts with zero-config on a fresh ssh host. |

Facts on usage and size:

- **bat** (v0.26.1, MIT/Apache-2.0) uses syntect 5.3.0 only, with a
  precompiled `syntaxes.bin` embedded in the binary. No tree-sitter.
- **markless** (v0.9.29, MIT) uses `syntect` 5 with `default-fancy`,
  comrak and ratatui 0.30, and highlights lazily. It pins comrak 0.31;
  current comrak is 0.55.0 (BSD-2-Clause).
- The only hard size figure found for bundled tree-sitter: arborium's
  author reports rustdoc growing from 22 MB to 171 MB with all 96
  grammars compiled in. Per-grammar sizes are CNV.
- syntect startup and large-file benchmarks: CNV. By design it parses
  line by line with carried state, so jumping to line N needs state from
  the file start. The usual mitigation is caching parse state every N
  lines, off the UI thread.

**Recommendation for v1:** syntect + two-face with the fancy-regex
feature set. It is permissive, pure Rust, adds well under 2 MB, and
matches what bat and markless do. Put a `Highlighter` trait in front of
it. Add tree-sitter in Tier 1 for structure (outline, tags) with a small
curated grammar set of about 10-15 languages, and only move highlighting
to tree-sitter per language if quality justifies the size. Avoid runtime
grammar fetching.

## 2. Tree-sitter for navigation

- `tags.scm` uses `@definition.{class,function,method,interface,module}`,
  `@reference.{call,class,implementation}`, `@name` and `@doc`. The
  `tree-sitter-tags` crate is 0.27.0, MIT.
- Accuracy (assessment, not a measured figure):
  - File outline / symbols: good.
  - Go-to-definition: name-based only, with no scope, import or type
    resolution, so expect multiple candidates and present a picker.
  - Find references: essentially name matching on call sites.
  - `locals.scm` gives correct in-file local scoping only.
- Not every grammar ships `tags.scm`; coverage per grammar is CNV.
- **stack-graphs**: `github/stack-graphs` is **archived** (last push
  2025-09-09). Last releases were stack-graphs 0.14.1 and
  tree-sitter-stack-graphs 0.10.0 (2024-12-13). Do not build on it.
- **ast-grep**: `ast-grep-core` 0.45.3 (2026-08-31), MIT, actively
  maintained and usable as a library. It is a structural search tool,
  not a symbol resolver; consider it for a later "structural search"
  feature.
- `tree-sitter-md` 0.5.3 (MIT) exists, but comrak or pulldown-cmark
  0.13.4 (MIT) already give headings with source positions.

## 3. ctags / etags

- universal-ctags v6.2.1 (2025-10-25), **GPL-2.0**. Running it as a
  subprocess and reading its output creates no licence obligation on
  codeless. Do not link or bundle it.
- Its Markdown parser emits chapter, section, subsection, subsubsection,
  two deeper levels, footnote and hashtag kinds, and runs guest parsers
  on fenced code blocks and front matter (verified in
  `parsers/markdown.c`).
- The `ctags` on Andreas's machine is **GNU Emacs 29.3 etags-ctags**,
  which rejects `--fields` and `--output-format=json`. Feature-detect
  Universal Ctags rather than trust the binary name.
- Formats: the extended `tags` format (tab-separated, sorted,
  binary-searchable), Emacs `TAGS`, and u-ctags JSON lines (requires a
  build with libjansson).
- Rust reader crates: none established. Searches found only generators
  and wrappers (rusty-tags 3.11.0, ptags 0.3.5, treetags 0.18.0, riptags
  0.1.0). Write a reader; it is roughly 200 lines. `libreadtags`' header
  declares public domain.
- Pros: huge language coverage, a standard artifact many repos already
  have, zero coupling. Cons: definitions only, no references, staleness,
  often not installed.

**Recommendation:** read an existing `tags` file if present; optionally
offer to run u-ctags. Never require it.

## 4. codegraph and other external indexes

- Identified project: **colbymchenry/codegraph**, MIT, latest v1.6.0
  (2026-08-26), npm `@colbymchenry/codegraph`. A TypeScript/Node
  application with a native Rust parsing kernel; bundles its own Node
  runtime.
- Index: `.codegraph/codegraph.db`, SQLite in WAL mode with FTS5.
- Schema, verified from the locally installed 0.7.4 and upstream main:
  - Tables `nodes`, `edges`, `files`, `unresolved_refs`,
    `project_metadata`, `schema_versions`, and FTS table `nodes_fts`.
  - `nodes` carries kind, name, qualified_name, file_path, start/end
    line and column, signature and docstring. `edges` carries source,
    target, kind, line, col.
- **Schema stability is poor.** Installed 0.7.4 has
  `CURRENT_SCHEMA_VERSION = 4`; upstream main has 9, with new columns
  and a new `name_segment_vocab` table. There is a `schema_versions`
  table to check.
- CLI: `codegraph query|callers|callees|impact|files --json`, plus
  `node`, `explore` and `status`.
- A third-party viewer can read the SQLite file directly, read-only.
  Open issues: gate on `MAX(version)` from `schema_versions`, tolerate
  unknown columns, and bundling SQLite via rusqlite 0.40.2 (MIT) adds
  about 1 MB (estimate). The safer contract is shelling out to the
  `--json` CLI, at the cost of Node startup latency (CNV).

Alternatives:

- **SCIP**: repo moved to `scip-code/scip`; Sourcegraph announced
  community governance in March 2026 (from a search summary). CLI
  v0.10.0; Rust crate `scip` 0.10.0, Apache-2.0. Protobuf index.
  Indexers exist for Java/Scala/Kotlin, TypeScript, C/C++, Ruby, Python,
  C#, Dart, PHP, and `rust-analyzer scip .` for Rust. The best precise,
  offline option, but indexes are large single files that would need
  converting to an own lookup structure.
- **LSIF**: superseded by SCIP; skip.
- **Kythe**: v0.0.76 (2026-07-16), Apache-2.0; heavy, skip.
- **GNU Global**: 6.6.14 (2024-12, from a search summary); GPL (version
  CNV). Subprocess only.
- **cscope**: BSD; version CNV.

## 5. LSP client

- Types:
  - `lsp-types` 0.97.0, MIT, no release since 2024-06 and effectively
    unmaintained.
  - `ls-types` 0.0.6 (tower-lsp-community fork, MIT).
  - `gen-lsp-types` 0.11.0 (MIT), generated from the official metamodel.
- Frameworks:
  - `async-lsp` 0.2.4 (2026-04-24), MIT OR Apache-2.0, supports clients
    as well as servers.
  - `lsp-client` 0.1.0 and `async-lsp-client` 0.2.3 are tiny and
    low-adoption.
  - `tower-lsp` 0.20.0 is server-side and stale; `tower-lsp-server`
    0.23.0 is the maintained fork.
  - `helix-lsp` is **not published**: crates.io holds a 0.0.0
    placeholder, and the in-repo crate depends on helix-core.
- Requests for a read-only navigator: initialize, didOpen,
  documentSymbol, workspace/symbol, definition, declaration,
  typeDefinition, implementation, references, hover, callHierarchy,
  typeHierarchy, semanticTokens, documentHighlight, foldingRange,
  documentLink. From knowledge of the spec (not re-fetched): a read-only
  client still has to send `initialized`, `didOpen` with full text,
  `didClose`, `shutdown` and `exit`, and answer server-initiated
  `workspace/configuration`, `client/registerCapability` and
  `window/workDoneProgress/create`. `$/progress` is the way to show
  "indexing" state.
- Helix `languages.toml` (MPL-2.0) defines about 221 server entries plus
  per-language `roots` and `file-types`. Copying the file, or a derived
  one, keeps that file under MPL-2.0 with source availability. That is
  compatible with an MIT/Apache project, but the simplest route is to
  write an own smaller table of 20-30 servers.
- Latency: servers such as rust-analyzer take seconds to minutes to
  index. LSP must be asynchronous and optional, with Tier 0-2 answers
  shown immediately and upgraded when the server responds.
- Daemon: feasible. Prior art is **lspmux** (formerly ra-multiplex, on
  Codeberg), which shares one server across clients. codegraph also runs
  a shared background daemon. Design it as opt-in with an idle timeout
  and a per-user socket.
- Auto-download (Zed style): Zed drew criticism for downloading binaries
  without consent and later added a worktree-trust mechanism (HN thread
  and Zed blog, from search summaries). For a pager used on remote
  hosts: no auto-download; discover on `$PATH` only and print install
  hints.

## 6. Path and symbol detection in prose

Prior art:

- kitty `hints --type linenum`: default `path:line`, custom regex with
  named groups `path` and `line`.
- VS Code `terminalLinkParsing.ts`: many suffix forms such as
  `file:1:2`, `file:line 1, column 2` and `foo:339:12-341.789`. Links
  are verified against the filesystem, and verification can be disabled
  for slow remotes.
- vim `gf`/`gF`, Emacs `ffap`, tmux-fingers and tmux-thumbs (not
  re-verified).

Approach:

1. Candidate regexes for path with optional `:line[:col]`, `#L10`,
   `(10,5)`, and `line N`.
2. Strip surrounding punctuation, brackets and backticks.
3. Resolve relative to the document directory, the repo root, and then
   by basename or suffix match against the `ignore`-walked file list.
4. Mark as a link only if verified. For backticked identifiers, verify
   against the symbol index (Tier 1/2) and show a picker on ambiguity.

For markdown, take candidates from the comrak AST (inline code and text
nodes) rather than raw text. `linkify` 0.11.0 (MIT OR Apache-2.0) covers
URLs.

## 7. Search

- ripgrep 15.2.0. Library crates: `grep` 0.4.1, `grep-searcher` 0.1.17,
  `grep-regex` 0.1.14, `ignore` 0.4.33, all Unlicense OR MIT.
- Use the library. Andreas's machine has `rg`, but fresh remotes often
  do not. Optionally shell out if `rg` is found.
- `grep-searcher` has built-in binary detection (NUL-byte heuristic);
  `ignore` handles `.gitignore`, `.ignore` and hidden files with a
  parallel walker.
- Fuzzy matching:
  - `nucleo` 0.5.0 / `nucleo-matcher` 0.3.1: **MPL-2.0**, last release
    2024, repo still active.
  - `fuzzy-matcher` 0.3.7: MIT, unchanged since 2020.
  - `skim` 5.7.2: MIT, but it is a full application.
  - `frizbee` 0.13.0: MIT, active; a permissive alternative.
- In-document search: run `regex` over the source text and map to
  rendered lines; search the visible window first, then the rest in the
  background; smartcase; cache match offsets.

## 8. Git blame

- `gix` 0.88.0 / `gix-blame` 0.18.0 (2026-09-25), MIT OR Apache-2.0,
  monthly releases. The changelog shows rename following added in 0.3.0
  (2025-07), plus `BlameRanges` and `since`.
- `crate-status.md` still lists as missing: rename tracking, streaming,
  progress, interruptibility, worktree changes, ignore-revs and shallow
  history, and says performance is not competitive without further
  work. **The changelog and status file conflict on renames.** A search
  summary quoted "up to 30% slower than git" (CNV).
- `git2` 0.21.0 (libgit2-sys 0.18.8+1.9.7): libgit2 is GPL-2.0 with a
  linking exception (verified in COPYING), so linking is fine. It adds a
  C dependency.
- **Recommendation:** shell out to `git blame --incremental` first. It
  is streaming, feature-complete, and honours `.git-blame-ignore-revs`.
  If git is absent, blame is simply unavailable. Revisit gix later.

## 9. License compatibility (codeless as MIT OR Apache-2.0)

| Dependency | License | Handling |
|---|---|---|
| syntect, tree-sitter, ast-grep, ratatui, pulldown-cmark, grep/ignore, gix, async-lsp, rusqlite, frizbee | MIT / Apache-2.0 / Unlicense | No issue |
| comrak | BSD-2-Clause | Attribution |
| scip crate (+ protobuf, BSD-3-Clause) | Apache-2.0 | No issue |
| two-face and bat syntaxes | MIT/Apache-2.0 plus per-syntax licenses | Ship an `--acknowledgements` output |
| tree-house, syntastica, nucleo, Helix `languages.toml` and queries | **MPL-2.0** | Linking is allowed. File-level copyleft: publish source of those files and any changes to them. Needs a deliberate allow-list decision. |
| tree-sitter grammars | Mostly MIT; arborium has one GPL-3.0 (nginx), opt-in | Audit each grammar and query set; keep the GPL feature off |
| libgit2 | GPL-2.0 with linking exception | OK. crates.io metadata says MIT OR Apache-2.0, so cargo-deny will not flag it. |
| universal-ctags (GPL-2.0), GNU Global, git | GPL | Subprocess only; never bundle |
| Language servers | Various | Never redistribute; `$PATH` discovery only |

Enforce with `cargo-deny` 0.20.2: an `allow` list of MIT, Apache-2.0,
BSD-2/3-Clause, Unlicense, ISC, Zlib and Unicode, with MPL-2.0 added
only as explicit per-crate exceptions.

## Sources

- https://crates.io/crates/syntect
- https://crates.io/crates/two-face and
  https://codeberg.org/CosmicHarper/two-face
- https://github.com/sharkdp/bat
- https://github.com/jvanderberg/markless
- https://github.com/helix-editor/tree-house
- https://github.com/helix-editor/helix/blob/master/languages.toml
- https://github.com/bearcove/arborium and
  https://fasterthanli.me/articles/introducing-arborium
- https://github.com/RubixDev/syntastica
- https://github.com/Colonial-Dev/inkjet
- https://tree-sitter.github.io/tree-sitter/4-code-navigation.html
- https://github.com/github/stack-graphs
- https://github.com/ast-grep/ast-grep
- https://github.com/universal-ctags/ctags and
  https://github.com/universal-ctags/libreadtags
- https://github.com/colbymchenry/codegraph
- https://github.com/scip-code/scip and
  https://sourcegraph.com/blog/the-future-of-scip
- https://github.com/kythe/kythe
- https://github.com/tower-lsp-community/ls-types
- https://crates.io/crates/async-lsp
- https://codeberg.org/p2502/lspmux
- https://zed.dev/blog/secure-by-default and
  https://news.ycombinator.com/item?id=40902826
- https://sw.kovidgoyal.net/kitty/kittens/hints/
- https://code.visualstudio.com/docs/terminal/basics
- https://github.com/BurntSushi/ripgrep
- https://github.com/helix-editor/nucleo
- https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md and
  https://github.com/GitoxideLabs/gitoxide/blob/main/gix-blame/CHANGELOG.md
- https://github.com/libgit2/libgit2/blob/main/COPYING

Local files inspected read-only for the codegraph schema: the installed
`@colbymchenry/codegraph` package's `dist/db/schema.sql` and
`dist/db/migrations.js`.
