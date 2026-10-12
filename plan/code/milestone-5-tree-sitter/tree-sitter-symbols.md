# Tree-sitter symbols

As a reader with a release binary
I want the outline, the index, definitions and references of a Rust,
Python, TypeScript, JavaScript, Go, C, C++, Java, Bash or TOML file to
come from its grammar
so that methods nest under their class in the contents pane, C++ and
TypeScript outlines are clean, and `g d` is the same key it was.

## Refinement

* **The chooser.** `codeless-index` exposes one `SymbolSource` to
  core: with the feature, a `Sources` that asks the tree-sitter
  registry first and falls back to the scope source for a language it
  lacks; without it, the scope source alone. Its `id` combines both,
  so the cache (`symbol-index`) is rebuilt when a binary with the
  feature first opens a project indexed without it, and the other way
  round.
* **The outline job.** `source-outline` extracts in the highlighting
  job's pass. With tree-sitter chosen for the document's language, the
  worker parses the whole text with the grammar before the first
  chunk and keeps the result; the scope extraction of that document
  is skipped (its symbols would be discarded). The symbols reach the
  store and `sym.upgraded` exactly as before. Where the outline lands
  before the highlighting finishes is not promised: the job's result
  carries it, as it does for scopes; if a 20 000-line file's outline
  waiting for its colours proves to hurt, a progress event carrying
  symbols is the next step (backlog).
* **`sym.outline path=`** for a file not open uses the chooser too;
  `source` says `tree-sitter`. `sym.index` extracts every file with
  the chooser, so a project's index mixes sources per language; the
  cache holds `source` per file.
* **Nesting on screen.** The contents pane already indents by `level`
  and folds a heading's descendants, so methods inside a class fold
  under it with `h`/`l` and `left`/`right`, with no change to
  `toc.rs`. `view.goto target=heading` steps every entry, nested or
  not, as it steps every heading. Stability: a markdown document's
  pane is unchanged; without the feature, every screen of milestone 2
  is unchanged.
* **Terminal walkthrough** before the demo, with the feature: a Python
  file with two classes; `t` shows the classes with their methods
  indented; `h` on a class folds them; `] ]` still steps method by
  method. Then the same file in a default build: the flat list of
  milestone 2.
* Measured in "As built": the highlighting job's total on the
  20 000-line Rust fixture with tree-sitter chosen, against scopes;
  `sym.index` of this repository cold, with and without the feature.
* Out of scope: an upgrade from scopes to tree-sitter within one
  session (one source per language; none), highlighting, `locals.scm`.

## Acceptance criteria

- [ ] With the feature, `codeless run sym.outline path=fixture.py`
      (two classes with methods) returns `source: "tree-sitter"`,
      methods at `level` 2 with `extent`, the classes at 1; `codeless
      run doc.outline` gives the same as headings with those levels;
      `path=fixture.jl` returns `source: "scopes"` and the same result
      as without the feature.
- [ ] Without the feature, every test of milestone 2 passes untouched,
      and `sym.outline` of every fixture says `source: "scopes"`.
- [ ] The C++ fixture of `scope-symbols` with tree-sitter gives methods
      defined outside their class (`Foo::bar`) as `method`; the
      TypeScript fixture with ten annotations gives four definitions,
      and a fixture with a generic class and three interface
      references gives one `class`, no `type` reference counted as a
      definition.
- [ ] In a session with the feature, `doc.open` of the Python fixture
      then `sym.upgraded` once: the store has the nested symbols;
      `sym.index --wait` on the fixture project reports a cache whose
      files carry `source` per language, and a cache written without
      the feature is rebuilt by a binary with it.
- [ ] On the virtual client with the feature, the contents pane of the
      Python fixture indents the methods by one level under their
      class; `toc.collapse` on a class hides them; `view.goto
      target=heading direction=next` from a class lands on its first
      method.
- [ ] Property test: for any fixture text in a covered language, the
      chooser's symbols equal the tree-sitter source's, and for any
      text in an uncovered one the scope source's.

## Execution notes

* **Crates:** codeless-index (the chooser), codeless-core
  (`highlight.rs`: the parse before the chunks; `commands/sym.rs`).
* **Commands:** none new (`sym.outline`, `sym.index`, `sym.search`,
  `sym.definition`, `sym.references`: `source` says `tree-sitter`).
* **Depends on:** grammar-feature.
* **Model:** sonnet.
