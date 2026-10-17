# Milestone 2 — Code navigation

Goal: the outline of a source file in the contents pane and under
`] ]`, then go to definition, find references and a project-wide
symbol search, for every language the bundled highlighter knows, with
nothing installed, no external index and no C in the build. This is
tier 1 on its scope source: symbols come from the highlighter's scopes
through a rule file per language, so a language costs a few lines of
data, and a user adds one without rebuilding. Name-based navigation
has no scope, import or type resolution, so several candidates are the
normal answer, ranked and opened as a list rather than guessed at.

Replanned 2026-10-12 (P50, D6, D7) after
`docs/research/tree-sitter-consequences.md`: the milestone was "the
tree-sitter tier". Tree-sitter is now milestone 5, a cargo feature
that improves what this milestone builds, per language.

Phase: 5
Depends on: code/milestone-1. Stories 1 to 11 need nothing from the
nav track; story 12 needs nav/milestone-4's path-detection,
line-suffixes and basename-resolution, story 13 its detection-budget.

Demo:
```
codeless run doc.outline path=crates/codeless-core/src/commands/doc.rs | jq -r '.headings[] | "\(.kind) \(.text)"'
codeless crates/codeless-core/src/commands/doc.rs    # t shows the functions; ] ] steps through them
codeless ctl sym.index --wait | jq .symbols
codeless ctl sym.definition name=dispatch | jq -r '.candidates[] | "\(.location.path):\(.location.pos.line)"'
```

## Design notes (apply to all stories)

* **One type, one vocabulary.** Every source produces
  `codeless_model::Symbol` (`docs/architecture.md`, Symbols): `name`,
  `kind` from the closed list `module class interface type function
  method constant variable macro section`, `role` `definition` or
  `reference`, `location` at the name, `extent?`, `level`. The scope
  tier gives `level` 1 and no `extent`; nesting arrives with
  tree-sitter (milestone 5) and changes nothing here.
* **The scope tier lives in `codeless-highlight`**, because raw
  syntect scopes never leave that crate (crate table). The extraction
  is driven by a TOML rule file per language in
  `crates/codeless-highlight/rules/<language>.toml`, embedded with
  `include_str!` as the key profiles are, parsed in the pure crate.
  The file name is the language id as `codeless_source::detect_language`
  returns it (`rust`, `shell`, `cpp`, `csharp`). The format is fixed in
  `scope-symbols`; a user's file in `<config>/rules/<language>.toml`
  replaces the shipped one wholly (`user-rules`).
* **The cost is paid once.** An open `source` document's symbols are
  extracted in the highlighting job's pass (`crates/codeless-core/src/
  highlight.rs`), never by a second parse; the worker hands them to
  the main loop, which stores them when it collects the job (the
  job's result carries only their number: a list of thousands in
  `job.finished` cost the main thread more than a frame), and
  `sym.upgraded` says so. Until then `doc.outline` and `sym.outline`
  answer `complete: false` and nothing. `sym.outline path=` on a file
  that is not open extracts in the calling thread, as `doc.parse`
  parses: what `codeless run` wants, and not what the viewer does.
  Measured by the research: 20 to 230 ms per real file for the scope
  extraction, the same parse the highlighter already pays.
* **A symbol is the heading of code.** `doc.outline` on a `source`
  document returns the definitions in the heading shape (`level`,
  `slug`, `text`, `location`, plus `kind`), so the contents pane and
  `view.goto target=heading` work for code without a new command or
  a new key. `sym.outline` returns the `Symbol`s. Scripts and the pane
  call one command whatever is open: the demo calls `doc.outline`.
* **Several candidates are a `results` document**, as nav 4 does for
  a bare file name with several matches: `sym.definition` with one
  candidate jumps to it; with several it opens the ranked list as the
  current document (a jump), and `enter` on an entry follows it.
  `sym.references` is always such a list. No picker widget.
* **Ranking**, wherever a name is looked up: same file first, then
  same directory, then everything else; within a rank by path, then
  position. There is no import resolution at this tier, so the old
  "files the current file imports" rank is dropped.
* **The index is a job and a cache.** `sym.index` walks the project
  with the ignore rules (`codeless_fs::walk`, added here and shared
  with search 2 whichever lands first), extracts every file with a
  rule file, and caches the result under the cache directory, keyed by
  root, invalidated per file by mtime and size and wholly by a change
  of the rules or the extractor. A reopened project answers from the
  cache. The index is never started unasked: `sym.index` starts it,
  and `sym.definition` and `sym.references` start it the first time
  they need it in a session, answering from what they have meanwhile.
* **Keys**, proposed for Andreas (P50): vi `g d` (`sym.definition`)
  and `g r` (`sym.references`), the identifier at the session cursor,
  exact in the cursor mode; emacs `D` and `R` with `alt-.` and `alt-,`
  as aliases; less `t` and `T`, less's own tag keys, left unbound
  until now. Labels in `profiles/labels.toml`, group `links`. Nothing
  else is new: the contents pane keeps `t` and `T`, the motion keeps
  `] ]` and `[ [`, a list is picked with `enter`.
* **Out of scope**: nesting and extents (milestone 5), identifiers in
  code and in comments as links, the enclosing symbol in the
  breadcrumbs, the index following the file watcher, user-supplied
  `.sublime-syntax` files (backlog, each with its reason).

## Stories

* [x] [Every bundled syntax highlights](milestone-2-code-navigation/highlighted-languages.md) — 3 pts
* [x] [Symbols from scopes](milestone-2-code-navigation/scope-symbols.md) — 5 pts
* [x] [Outline of a source file](milestone-2-code-navigation/source-outline.md) — 5 pts
* [x] [The contents pane for code](milestone-2-code-navigation/contents-pane-for-code.md) — 3 pts
* [x] [Rules that look at the neighbours of a name](milestone-2-code-navigation/rule-neighbours.md) — 3 pts (found 2026-10-12)
* [x] [An outline without colour](milestone-2-code-navigation/outline-without-colour.md) — 3 pts (found 2026-10-12)
* [x] [Rule files of your own](milestone-2-code-navigation/user-rules.md) — 3 pts
* [x] [Project symbol index](milestone-2-code-navigation/symbol-index.md) — 8 pts
* [x] [Go to definition](milestone-2-code-navigation/goto-definition.md) — 5 pts
* [x] [Find references](milestone-2-code-navigation/find-references.md) — 3 pts
* [x] [Ask again when the index is there](milestone-2-code-navigation/reask-after-indexing.md) — 3 pts (P56, 2026-10-14)
* [x] [Symbols in prose](milestone-2-code-navigation/symbols-in-prose.md) — 3 pts
* [x] [Symbol links when the index is there](milestone-2-code-navigation/symbol-links-after-indexing.md) — 2 pts (split from symbols-in-prose, 2026-10-14)

Total: 49 pts

## Demo (2026-10-17)

Run by Andreas on the real chain: the four commands (83 691 symbols
for this repository; the first index took a while), `t` and `] ]`.
Milestone ticked. Found: `g d` outside the cursor mode answers 1002
`sym.no_identifier` and the viewer shows nothing; in a fresh viewer the
first `g d` in the cursor mode flashed a "not found" message and then
showed a list, where the second went straight to the one candidate.
