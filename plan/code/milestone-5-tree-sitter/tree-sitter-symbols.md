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

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The two slots that hold a symbol source today, each built from
    the rules: `Highlights` (`crates/codeless-core/src/highlight.rs`:
    `highlighter: OnceLock<SyntectHighlighter>` loaded by `load(&rules)`,
    `rules: Arc<RuleSet>`, `set_rules`) and `Indexing`
    (`crates/codeless-core/src/index.rs`: `loader()` builds a
    `ScopeSource` from the rules on first use, `set_rules`,
    `set_source` for tests, `found_by(source, threshold)` is the id an
    index is valid for). The chooser replaces `ScopeSource` in both:
    `codeless_index::Sources::new(rules)` (with the feature: the
    tree-sitter registry first, the scope source for the rest;
    without: the scope source alone, the same type), with
    `which(language) -> Option<SourceName>` for the `source` field,
    `id()` combining both ids, and the trait's `symbols` delegating.
    Its heavy parts stay lazy (`OnceLock`), as both are now.
  * The job: `Highlights::plan` makes the work and the `Done` hook;
    `run` highlights chunk by chunk (`highlight_chunks`) and takes
    each chunk's scope symbols (`Chunk::symbols`), sorts them, and
    `Outline::complete(&symbols, source)` goes into `sym.upgraded`
    (`"command": "sym.outline"`). `Highlights::extract(document,
    threshold)` is the same pass for a file not open (`sym.outline
    path=`). `symbol_source(document, rules)` picks `Source::Scopes`
    or `Source::None` from the rules; it becomes a question to the
    chooser. The index worker (`index.rs::Plan::extract`) already
    calls `self.source.symbols(language, &unguarded(&document))` and
    `located`: it needs no change but the per-file source name.
  * `Source` (`crates/codeless-core/src/symbols.rs`) is `Scopes | None`
    under `rename_all = "snake_case"`; the contract's name is
    `tree-sitter`, so the new variant carries
    `#[serde(rename = "tree-sitter")]`. `Outline::pending(source)`
    already says which source an open document will have.
  * The cache (`crates/codeless-index/src/cache.rs`): `VERSION` 1,
    one `source` id in the header, `StoredFile { mtime, size,
    symbols }`. `FileEntry` (`index.rs`) has `stamp` and `symbols`.
  * The pane: `crates/codeless-tui/src/toc.rs` indents two columns per
    level and hides an entry's descendants (`hidden_below`) on
    `toc.collapse`; `view.goto target=heading` steps every outline
    entry. `crates/codeless-tui/tests/toc_code.rs` (the `viewing()`
    helper over `fixtures/code/symbols.rs`, `definitions()` waiting
    for `complete`) is the test to copy for the Python fixture.
    Nothing in the tui changes.
  * `session.rs::set_symbol_source` (a test seam that counts files
    read) keeps working: `Indexing::set_source` takes any
    `Arc<dyn SymbolSource>`.
* **What the story got wrong or left open.**
  * "The scope extraction of that document is skipped": it is not. The
    chunks still run through the highlighter with the rules (the pass
    costs under 3%, measured in scope-symbols), and with tree-sitter
    chosen `run` and `extract` drop the chunks' symbols and take the
    tree-sitter source's, from one parse of the whole text before the
    first chunk. Skipping would need a highlighter without rules per
    language.
  * "The cache holds `source` per file": the cache has one `source`
    id, the chooser's combined id, which already rebuilds a cache
    made without the feature (`cached: 0`) and the other way round.
    Per file, `FileEntry` gains the name of the source that read it
    (`scopes` or `tree-sitter`), stored by the cache as `VERSION` 2
    (a `VERSION` 1 file is no cache, as today), because code 3's
    `source` on `sym.definition` and `sym.references` reports which
    source each candidate came from. `sym.index`'s result does not
    change.
  * The C++ criterion ("`Foo::bar` as `method`") depends on what
    `tree-sitter-cpp`'s `tags.scm` captures for an out-of-class
    definition; the implementer checks the query first and writes the
    fixture header to what it gives, naming the capture in "As
    built". The TypeScript counts are those of the fixture's header.
  * `sym.outline path=` and the open document agree by construction:
    both call the chooser once per text.
  * Measured in "As built", as the story asks, plus the parse time of
    the 20 000-line Rust fixture alone.
* **Files touched:** `crates/codeless-index/src/lib.rs`, `sources.rs`
  (new: the chooser), `index.rs` (`FileEntry.source`), `cache.rs`
  (`VERSION` 2, the name per file), `tests/cache.rs`, `tests/sources.rs`
  (new, the property test); `crates/codeless-core/src/highlight.rs`
  (the chooser in `Highlights`, the parse before the chunks in `run`
  and `extract`, `symbol_source` asking the chooser), `symbols.rs`
  (`Source::TreeSitter`), `index.rs` (`Indexing` over the chooser),
  `commands/config.rs` (`apply_rules`, `renew_rules` build the chooser),
  `tests/sym_outline.rs`, `tests/sym_index.rs` (feature-gated cases);
  `crates/codeless/tests/run_outline.rs`;
  `crates/codeless-tui/tests/toc_code.rs` (the Python case, feature
  on); `fixtures/code/nested.py` (new: two classes with methods).
* **Split roles:** none by the triggers. The highlighting job's worker
  changes: the orchestrator runs `cargo xtask stress` before merging.
* **Rust `impl` blocks (P80, Andreas 2026-10-30).** grammar-feature
  made each `impl` block a `class` named after its type, so the outline
  shows the type once per block. The block is labelled by what it is:
  `impl Point`, `impl Display for Point` (trait and type as written,
  generics included); its methods stay under it at level 2; an `impl`
  block is not a definition of its type, so `sym.definition` (and the
  index's definitions) of `Point` give the `struct` alone. Check what
  `sym.search` and `sym.definition` match on (name or label) before
  choosing where the label lives; a contract change goes to the
  orchestrator.
* **Points:** 5, unchanged.
* **Model:** opus (the job, the index, the cache and the store at
  once).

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
      defined outside their class (`Foo::bar`) the kind the crate's
      query captures them as, recorded in the fixture's header; the
      TypeScript fixture gives the definitions its header lists, and a
      fixture with a generic class and three interface references
      gives one `class`, no `type` reference counted as a definition.
- [ ] In a session with the feature, `doc.open` of the Python fixture
      then `sym.upgraded` once: the store has the nested symbols;
      `sym.index --wait` on the fixture project leaves a cache
      (`VERSION` 2) whose files each name the source that read them,
      and a cache written without the feature is rebuilt by a binary
      with it (`cached: 0`), and the other way round.
- [ ] On the virtual client with the feature, the contents pane of the
      Python fixture indents the methods by one level under their
      class; `toc.collapse` on a class hides them; `view.goto
      target=heading direction=next` from a class lands on its first
      method.
- [ ] With the feature, `sym.outline` of a Rust file with `struct
      Point`, `impl Point` and `impl Display for Point` lists `Point`,
      `impl Point` and `impl Display for Point` at level 1, each
      block's methods at level 2 under it; `sym.definition` of `Point`
      in an indexed project gives the `struct` only (P80).
- [ ] Property test: for any fixture text in a covered language, the
      chooser's symbols equal the tree-sitter source's, and for any
      text in an uncovered one the scope source's; and without the
      feature, the chooser's equal the scope source's for every text.

## Execution notes

* **Crates:** codeless-index (the chooser, the cache's second
  version), codeless-core (`highlight.rs`: the parse before the
  chunks; `symbols.rs`, `index.rs`, `commands/config.rs`).
* **Commands:** none new (`sym.outline`, `sym.index`, `sym.search`,
  `sym.definition`, `sym.references`: `source` says `tree-sitter`).
* **Depends on:** grammar-feature.
* **Model:** opus.
