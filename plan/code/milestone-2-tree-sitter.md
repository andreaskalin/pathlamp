# Milestone 2 — Tree-sitter tier

Goal: outline, go to definition and find references for a curated set
of bundled languages, with nothing installed and no external index.
This is Tier 1: name-based navigation with no scope, import or type
resolution, so several candidates are the normal answer, ranked and
shown rather than guessed at. It is also the first tier good enough to
turn identifiers in prose into working links.

Phase: 5
Depends on: code/milestone-1, search/milestone-3.

Demo:
```
codeless run doc.outline path=src/main.rs | jq -r '.headings[].text'
codeless ctl sym.definition name=dispatch --wait | jq -r '.candidates[] | "\(.location.path):\(.location.pos.line)"'
```

⚠️ Andreas decides the language set and the binary size budget
(decision D6). Proposed set: Rust, Python, TypeScript, JavaScript, Go,
C, C++, Java, C#, Julia, Bash, TOML.

## Design notes (apply to all stories)

* Two query kinds per grammar: `tags.scm` for definitions and
  references, `locals.scm` for scoping within one file
  (`docs/research/code-intelligence.md`, section 2). `tags.scm` uses
  `@definition.{class,function,method,interface,module}`,
  `@reference.{call,class,implementation}`, `@name` and `@doc`
  captures.
* Not every grammar ships a `tags.scm`; coverage per grammar is
  unverified in the research. Checking coverage for each language in
  the proposed set is part of `grammar-set`; where a grammar lacks one,
  a `tags.scm` is written for it or the language is dropped from the
  set.
* Every grammar and every query file carries its own licence. They are
  audited and recorded individually; a grammar under GPL is not
  included, matching the track's "GPL tools are run, never linked"
  stance. (arborium, one of the surveyed alternatives, ships an
  opt-in GPL-3.0 grammar for nginx — the kind of inclusion this
  project does not make, even as an opt-in feature.)
* Grammars are generated C, statically linked by the build. The hard
  rule "no C dependencies" in `CLAUDE.md` concerns system libraries
  that break a static build, not generated C compiled in by Cargo
  itself; this exception is deliberate and is recorded as decision D7.
  The static musl build must still pass with the grammars linked in —
  this is the proof that the exception holds, not just a claim about
  it.
* The symbol index is built as a background job (per
  `docs/architecture.md`, Process model: no command blocks the main
  loop), updated incrementally when files change (via `codeless-fs`
  watching), and cached in the XDG cache directory so a reopened
  project does not re-scan from nothing.
* Candidate ranking, applied wherever a name is looked up: same file
  first, then same directory, then files the current file imports (by
  name match, since there is no import resolution at this tier), then
  everything else.
* Four commands, reserved in the `sym` namespace by the contracts:
  `sym.outline`, `sym.definition`, `sym.references`, `sym.search`.
  `sym.outline` is registered as the outline provider for document
  kind `source`; `doc.outline` (the existing, kind-agnostic command)
  dispatches to it for source documents exactly as it already does to
  markdown's heading blocks for markdown documents, so a script or the
  table-of-contents pane calls one command regardless of what it has
  open — this is why the milestone's own demo above calls `doc.outline`
  and not `sym.outline` directly.

## Stories

* [ ] [The grammar set](milestone-2-tree-sitter/grammar-set.md) — 5 pts
* [ ] [Outline of source files](milestone-2-tree-sitter/code-outline.md) — 5 pts
* [ ] [Project symbol index](milestone-2-tree-sitter/symbol-index.md) — 8 pts
* [ ] [Go to definition](milestone-2-tree-sitter/goto-definition.md) — 5 pts
* [ ] [Find references](milestone-2-tree-sitter/find-references.md) — 5 pts
* [ ] [Symbols in prose](milestone-2-tree-sitter/symbols-in-prose.md) — 3 pts

Total: 31 pts
