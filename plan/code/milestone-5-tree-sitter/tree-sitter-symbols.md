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

## As built (2026-10-30)

* **The chooser.** `codeless_index::Sources` (`sources.rs`):
  `new(rules)` and `shipped()`; with the feature the tree-sitter
  source answers for the languages of its registry and the scope tier
  for the rest, without it the scope tier alone. Its id is `<tree-sitter
  id>+<scopes id>` with the feature and the scope tier's id without, so
  a cache made by one build is `cached: 0` to the other. The trait gained
  a required `which(language) -> Option<SourceName>`: every source says
  what it is, and `Sources` delegates. `SourceName` is `Scopes |
  TreeSitter`, serialised `scopes` and `tree-sitter`; core's `Source`
  has `TreeSitter` (`#[serde(rename = "tree-sitter")]`) and converts from
  it.
* **The index and the cache.** `FileEntry.source: Option<SourceName>`
  (`None` for a file in no covered language); the cache is `VERSION` 2
  with `source` per file, left out when `None`; a `VERSION` 1 file is no
  cache. `Indexing` loads the chooser over the rules in effect; the
  test source of `sym_support` (`Instrumented`) now wraps `Sources`, so
  it agrees with a session in both builds.
* **The job.** `Highlights` holds an `Arc<Sources>` built with the
  rules and rebuilt when they change; `symbol_source(document, &Sources)`
  asks it (`doc.rs` and `sym.rs` call it with `sources()` in place of
  `rules()`). With tree-sitter chosen the chunks are highlighted as
  before and their symbols are not gathered; the whole text, with
  guarded lines blank as the index has it (`index::unguarded`), is
  parsed once **after the last chunk**, not before the first as the
  story said: the outline lands at the end of the job either way, and
  this way the viewport's colours do not wait for the parse. The job
  looks for cancellation after the parse. `extract` (`sym.outline
  path=`) with tree-sitter chosen parses only and highlights nothing.
* **Rust `impl` blocks (P80).** codeless's own pattern is `(impl_item
  type: (_) @name) @definition.impl`: a capture of our own that the
  source maps to `class`, whose name is the text from `impl` to the end
  of the type, each run of white space one space, and whose location is
  the `impl` keyword: `impl Point`, `impl Display for Point`,
  `impl<T: Clone> From<T> for Wrapper<T>` (the impl's own parameters
  are kept, as written). The label lives in `name`, because the index,
  `sym.search` and `sym.definition` match on `name` alone: `Point`
  finds the struct only, and `sym.search name=impl match=prefix` finds
  the blocks. No contract field. The trait's name stays a reference
  (the crate's `@reference.implementation`); the type's name in `impl
  Point` is not one (ours wins on that node, as in grammar-feature).
  Fixture `fixtures/code/impls.rs`. A user's query (query-overrides)
  may use `@definition.impl` too; that story should say so.
  After review: a comment between `impl` and the end of the type
  (`impl /* SAFETY */ Foo`, `impl<T> // note` on its own line) is left
  out of the label, `//` to the line's end and `/* */` nested, before
  the white space is collapsed. `unsafe impl Send for Foo` is labelled
  with its `unsafe` and located at it, since tree-sitter-rust's
  `impl_item` holds the keyword: `sym.search name=impl match=prefix`
  does not find unsafe impls. Accepted as the label "by what it is"
  (P80).
* **TypeScript.** The type alias `Pair` was missing (neither the
  crate's query nor JavaScript's has aliases); a pattern of our own
  (`type_alias_declaration` as `@definition.type`) is added to the
  TypeScript and TSX grammars, so the fixture gives exactly its
  header's four. `fixtures/code/generic.ts`: a generic class with three
  interface type annotations gives `class Store`, `method put`, `method
  size` and the three as references of kind `type`.
* **C++.** tree-sitter-cpp 0.23.4 captures an out-of-class
  `Point::scaled` as `@definition.method` (`function_declarator` with a
  `qualified_identifier` whose scope is a `namespace_identifier`), at
  level 1 since the query has no namespaces; the members inside the
  class are functions the source makes methods, at level 2. The
  fixture's header lists this under "With tree-sitter:". The query's
  extents are the declarator's (`scaled(double factor) const`), not the
  body's: a method's extent in C++ does not cover its body (backlog if
  it matters to a client).
* **The milestone 2 tests with the feature.** Without the feature
  every one runs and passes as before. With it, the tests that assert
  the scope tier's Rust outline or a Rust rule file's effect are
  `#[cfg_attr(feature = "tree-sitter", ignore = "…")]` with the reason
  (core: `outline_without_colour` 3, `source_outline` 8, `sym_index` 1,
  `sym_outline` 2, `user_rules` 11, `user_rules_stale` 1; binary:
  `outline_without_colour_stable` 1, `user_rules` 3, `run_outline` 2).
  Adapted to hold in both builds: `source_outline_props` (the expected
  `source` per fixture), the tui's `toc_code` (names without the fold
  glyph, the find text `al` in place of `ea`), `outline_without_colour`
  (11 or 12 by the `source`) and `user_rules_reload` (with tree-sitter a
  Rust rule file leaves the pane as it was, with the same two jobs). The
  tui crate has no feature, so its tests read the build from the
  outline's `source`: the Python pane test is red only through the core
  and binary tests, which test the same outline.
* **Terminal walkthrough**, headless on the virtual client
  (`toc_code::the_methods_of_a_python_class_are_indented_under_it_and_fold_with_it`):
  with the feature the methods of `nested.py` are indented two columns
  under their class, `toc.collapse` folds them (`▸ Reader`), `view.goto
  target=heading` from a class lands on its first method and `] ]`
  steps method by method; in the default build the list is flat. A
  walkthrough in a real terminal is left to the orchestrator.
* **Measured** (release, this machine, CPUs 0-7 and 10-31): the
  highlighting job on the Rust fixture repeated to 20 025 lines, three
  runs: 510-516 ms with scopes, 540-568 ms with tree-sitter chosen (the
  parse added after the chunks); the parse alone 26 ms (the scope pass
  over the same text 468-488 ms); `sym.outline path=` of that file cold
  0.49-0.51 s with scopes, 39-51 ms with tree-sitter. `codeless run
  --wait sym.index` of this repository cold (1 334 files): 11.3-11.4 s
  without the feature (109 809 symbols), 1.18-1.19 s with it (99 352).
  The release binary: 17 552 464 bytes without the feature, 28 905 736
  with it, neither stripped (grammar-feature measured 17 433 408 with
  it, before anything used the grammars). The demo's `sym.outline` of
  `commands/doc.rs` gives `tree-sitter` and 10 symbols below level 1.
* **Red commits.** `cargo xtask red` runs the default features; each
  red commit also fails there. By hand with the feature:
  c7e8d3a, `cargo test -p codeless-index --features tree-sitter
  --no-fail-fast`: `sources` 7 failed
  (`with_the_feature::the_ten_languages_are_read_by_tree_sitter`,
  `the_id_combines_both_and_differs_from_either`, both property tests,
  and three shared ones), `tree_sitter` 2
  (`a_rust_impl_block_is_labelled_by_what_it_is_and_holds_its_methods`,
  `an_impl_block_is_located_at_impl_and_is_no_definition_of_its_type`),
  `cache` 7. 84c6ce5, `cargo test -p codeless-core -p codeless-tui -p
  codeless --features codeless/tree-sitter --test sym_outline --test
  sym_index --test toc_code --test run_outline --no-fail-fast`:
  `sym_outline` 6 (`with_tree_sitter::` python levels, the upgrade and
  store, impl labels, the ten languages, C++, the generic class),
  `sym_index` 3 new (per-file source, the cache across builds, the
  definition of `Point`) beside 4 milestone 2 tests that the test
  source's switch to the chooser broke until the core used it,
  `run_outline` 1; `toc_code` passed (the flat branch, see above). The
  TypeScript and Julia outline tests were green at red: the scope
  tier gives those headers too.
* **Help texts.** `sym.outline`'s description names `tree-sitter`
  beside `scopes` and `none`, and `sym.references`'s says a use is a
  reference the symbol source extracts, a grammar or the scope rules.
  The command reference is generated from `rpc.discover`; the
  repository keeps no copy of it.
* **Left to the backlog:** a progress event carrying symbols, so a
  long file's outline need not wait for its colours (the story's own
  next step); cancelling a parse in flight (tree-sitter has a
  cancellation flag; the source does not take one); C++ method extents
  without bodies; `cargo xtask red --features` (grammar-feature asked
  for it too).

## Execution notes

* **Crates:** codeless-index (the chooser, the cache's second
  version), codeless-core (`highlight.rs`: the parse before the
  chunks; `symbols.rs`, `index.rs`, `commands/config.rs`).
* **Commands:** none new (`sym.outline`, `sym.index`, `sym.search`,
  `sym.definition`, `sym.references`: `source` says `tree-sitter`).
* **Depends on:** grammar-feature.
* **Model:** opus.
