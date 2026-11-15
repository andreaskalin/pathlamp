# Symbol providers

As an implementer of a later story
I want one interface every symbol source implements, ranked by tier
so that `tags-provider`, `codegraph-provider` and, later, the LSP tier
plug into the same `sym.*` commands without those commands knowing
which source actually answered.

## Refinement

* A `Provider` trait in `codeless-index`: given a query (a name lookup
  for `sym.definition`/`sym.references`/`sym.search`, or a call-graph
  lookup for the next milestone's `sym.callers`/`sym.callees`), a
  provider returns its own candidates or "no answer", tagged with its
  tier. Tier 1 from milestone 2 (the index over the `SymbolSource`:
  scopes, or tree-sitter per language with milestone 5's feature)
  becomes the first implementation, refactored to fit rather than
  kept as a special case. The choice between scopes and tree-sitter
  stays below this interface: one tier-1 provider.
* Tiers rank per `docs/architecture.md` (Code intelligence tiers): 0
  (none) < 1 (the files: scopes, tree-sitter) < 2 (external index) <
  3 (language server,
  milestone 4). A `sym.*` command asks every registered provider and
  merges by rank: a higher tier's candidates for the same name replace
  a lower tier's, since a higher tier is assumed more precise, not
  merely additional.
* Multiple Tier 2 providers can be registered at once (a project can
  have both a `tags` file and `.codegraph/`); they merge as peers by
  union, with duplicates on identical location collapsed.
* Upgrade in place: when a provider that started asynchronously (every
  Tier 2 provider shells out) returns after a lower tier already
  answered, the result upgrades in place rather than the caller
  re-querying — exercised first by the Tier 2 providers in this
  milestone, and reused unchanged by the Tier 3 LSP provider in
  milestone 4.
* This story adds no command itself; it is the seam `sym.*` commands
  already call into, now made an explicit trait with more than one
  implementation.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * Tier 1 is `symbols_named` in
    `crates/codeless-core/src/commands/sym.rs`: the open documents'
    symbols (`Highlights::symbols_where`) plus `Index::lookup` from
    the `Indexing` slot (`crates/codeless-core/src/index.rs`), with
    `complete` and `indexed` in `Found`. `rank`, `checked`,
    `read_under`, `entries` and `results_document` follow for every
    command. This story keeps all of it and calls it the tier 1
    provider; it is not moved into `codeless-index`, because the open
    documents are core's.
  * The trait goes in `codeless-index` (`src/provider.rs`), which the
    crate table lets `codeless-lsp` depend on later:
    `Provider { fn name(&self) -> &'static str; fn tier(&self) -> Tier;
    fn answer(&self, query: &Query) -> Answer }`, with `Query` being
    `Definitions(name)`, `References(name)`, `Search { prefix, limit }`,
    `Callers(name)`, `Callees(name)` and `Answer` being `None`,
    `Found(Vec<Hint>)` or `Later` (a job was started: later-answers).
    A `Hint` is what an index knows: `path` (relative to its root or
    absolute), `line`, `col?`, `name`, `kind`, `role`; it is not a
    `Symbol`, because a `Symbol`'s `location` needs the byte offset
    (`checked` verifies `offset_to_pos(offset) == pos`), which only
    the file gives. `locate(root, hints)` in core turns hints into
    `Symbol`s by reading each file once under the root (the read
    `checked` does today, so one read serves both) and finding the
    name on the line; a hint whose line has no such name is dropped.
  * The merge is pure, in `codeless-index` (`provider.rs::merge`):
    the answers of every provider, by tier; the highest tier with a
    non-empty answer wins (question 5); peers of one tier are joined,
    duplicates by identical `(path, line, name)` collapsed. Its
    property test is the crate's.
  * Registration: a `Providers` slot in core (`Registry::insert_state`,
    as `Indexing` is inserted in `sym::register`), filled at
    `Session::with_config` as `apply_rules` is, from the project root
    of the query (a provider is made per root and kept: a `tags`
    file or a `.codegraph/` directory is looked for when a root is
    first asked about). `Session::with_extensions(&[Register])`
    (`session.rs`) is how a test registers a double.
  * The `source` field (question 3): the sorted `+`-joined names of
    the sources whose candidates are in the result. For tier 1 the
    name per candidate comes from `FileEntry.source` (code 5,
    tree-sitter-symbols) and, for an open document, from the
    `Source` its outline reports.
* **What the story got wrong or left open.**
  * "Tier 1 becomes the first implementation, refactored to fit": no.
    `codeless-index` cannot see the open documents, and the five
    steps after the lookup (rank, check, entries, jump) are the same
    for every tier. The seam is between `symbols_named` and `rank`:
    the tier 1 result and the tier 2 answers meet in `merge`, and
    everything after it is untouched.
  * "Upgrade in place" is its own story, later-answers; this one
    answers synchronously (a double that answers at once; `Later` is
    defined here and used there). The fourth criterion moved there.
  * Candidates of a tier 2 provider are hints, located by reading the
    file; they go through `checked` like everything else, so a stale
    index entry whose line no longer holds the name is dropped there,
    which is also why staleness is a flag and not a filter.
  * `sym.search` with `match=prefix` asks providers with
    `Search { prefix, limit }`; a provider that cannot search by prefix
    (codegraph's fuzzy `query` can, a tags file can by its sort)
    answers `None` for it.
* **Files touched:** `crates/codeless-index/src/lib.rs`, `provider.rs`
  (new: the trait, `Query`, `Answer`, `Hint`, `merge`),
  `tests/provider.rs` (new, with the property test);
  `crates/codeless-core/src/commands/sym.rs` (`symbols_named` → the
  tier 1 answer; the merge before `rank`; `source` on three results),
  `commands/providers.rs` (new: the slot, lookup per root, `locate`),
  `commands/mod.rs`, `session.rs` (the slot filled with the
  configuration), `tests/sym_providers.rs` (new: the doubles),
  `tests/sym_definition.rs` and `sym_references.rs` (`source`
  present, unchanged behaviour); `docs/command-signatures.md` only by
  the orchestrator (question 3).
* **Split roles:** none.
* **Points 5 → 5**, after the split: later-answers took 3 and the
  hints, `locate`, `source` and the per-root slot came in.
* **Model:** opus.

## Adjusted (2026-11-15)

Re-checked against the code after code 5 and phase 4. The 2026-10-28
section holds except:

* **Stale.**
  * "Depends on code 5 tree-sitter-symbols" is met. The source name
    per candidate exists: `SourceName` (`scopes`, `tree-sitter`,
    `as_str`; `crates/codeless-index/src/sources.rs`),
    `FileEntry.source` for an indexed file, and
    `symbol_source(document, &sources)`
    (`crates/codeless-core/src/highlight.rs`) for an open document.
    `symbols_named` returns bare `Symbol`s, so it has to hand back
    the source name of each candidate's file as well. A tier 2
    provider's name is its `name()`; `SourceName` gets no new
    variant (it is the chooser's and the cache's, version 2).
  * `SearchResult`, `DefinitionResult` and `ReferencesResult` still
    have no `source`; only `sym.outline` and `sym.rules` name one.
  * `commands/providers.rs` becomes a directory,
    `commands/providers/mod.rs` (the slot, the lookup per root,
    `locate`), so that tags-provider and codegraph-provider each add
    one file and one line and can be built side by side.
  * A test registers a double as `Session::set_symbol_source`
    (`session.rs`) sets a source: a public
    `Session::add_symbol_provider(Arc<dyn Provider>)`. The tui's and
    the binary's tests of later stories need it too, so it is not a
    `Register` trick.
  * What a hint says is not trusted: its name reaches a result only
    after `locate` found it on the line of the file, and a results
    line only through `flat`, as tier 1's names do (new criterion).
* **Files touched now:** `crates/codeless-index/src/lib.rs`,
  `provider.rs` (new), `tests/provider.rs` (new);
  `crates/codeless-core/src/commands/sym.rs`,
  `commands/providers/mod.rs` (new), `commands/mod.rs`, `session.rs`,
  `tests/sym_providers.rs` (new), `tests/sym_definition.rs`,
  `tests/sym_references.rs`; `crates/codeless/tests/sym_definition.rs`
  and `sym_references.rs` where they compare a whole result. The
  rows of `docs/command-signatures.md` are the orchestrator's.
* **Criteria:** one added (the last).
* **Split roles:** none. The new criterion is at the edge of
  sanitising without editing it: the orchestrator reads its red
  test before the implementation is merged.
* **Points:** 5. **Model:** opus.

## Acceptance criteria

- [x] A test double provider at tier 2, with candidates differing
      from tier 1's, causes `sym.definition name=<n>` to return the
      tier 2 candidates for the name, located and checked in their
      files, with `source` naming the double; a double whose answer
      is empty leaves tier 1's candidates in place (question 5).
- [x] Two tier 2 test doubles with overlapping candidates (same file,
      line and name from both) produce one merged entry, not a
      duplicate, and `source` names both, sorted and joined with `+`.
- [x] Registering no tier 2 or tier 3 provider leaves
      `sym.definition`, `sym.references` and `sym.search` behaving
      exactly as milestone 2 left them (every existing test passes;
      the only new field is `source`, `scopes` or `tree-sitter` or
      both).
- [x] A hint whose line in the file does not hold the name is not a
      candidate; a hint whose path leads outside the project root
      (`..`, a symbolic link) is not read.
- [x] Property test (in `codeless-index`): for any set of answers
      with tiers and any query, the merged answer's tier is the
      highest tier with a non-empty answer, its candidates are the
      union of that tier's answers without duplicates, and an empty
      answer at any tier changes nothing.
- [x] A double whose hint carries an escape sequence or a bidi
      control in its name or its path adds no candidate and no
      results line with those bytes: the name is not on the line, or
      it is returned as `flat` makes it.

## Execution notes

* **Crates:** codeless-index (the trait, the merge), codeless-core
  (the slot, `locate`, the seam in `commands/sym.rs`).
* **Commands:** none new (`sym.definition`, `sym.references`,
  `sym.search` gain `source`).
* **Depends on:** code/milestone-5 tree-sitter-symbols (the source
  name per indexed file).
* **Model:** opus.

## As built (2026-11-15)

* **`codeless-index`, `provider.rs`:** `Tier` (`None` < `Files` <
  `External` < `Server`), `Query`, `Hint`, `Answer` (`None`,
  `Found`, `Later`), the `Provider` trait as the adjustment gives it,
  and a pure, generic `merge(answers: Vec<Answered<T>>, key)`: the
  highest tier with a non-empty answer wins, its peers are joined,
  equal keys collapse into one `Candidate` that lists every source
  that had it, sorted. `source_names` sorts, deduplicates and joins
  with `+`. The property tests are in `tests/provider.rs`.
* **Core, `commands/providers/mod.rs`:** the `Providers` slot (only
  providers added with `Session::add_symbol_provider`, asked for every
  project; the per-root lookup of a `tags` file or `.codegraph/` is the
  later stories' one line each), `Texts` (each file of the project
  read once, shared by `locate` and `checked`; `read_under` moved
  here), and `locate`.
* **The seam** is inside `symbols_named`: tier 1 is grouped by the
  source name of each candidate's file (`FileEntry.source` for the
  index, the chooser's `which` for an open document), each provider's
  hints are filtered by role and name, located, and everything is
  merged before `rank`. Candidates are keyed by path, byte offset and
  name after locating, so two hints of one place collapse even when
  one names the file relatively and the other absolutely; two tier 1
  uses on one line stay two.
* **Choices the story left open:**
  * Hints are located *before* the merge, so a provider whose hints
    all fail to locate counts as an empty answer and tier 1 stays.
  * `locate` takes a hint's column as "the name starts at or after
    it" (codegraph gives the node's start), else the first place on
    the line; the name must stand alone, not inside a longer
    identifier.
  * A hint whose name or path (given or canonical) holds anything
    `flat` would replace is dropped outright, even where the file
    holds those bytes.
  * At most `min(limit, 200)` hints per provider are located, so a
    provider cannot make one command read more files than tier 1's
    check does. They are taken in the provider's order, before
    ranking.
  * `source` of an empty result is `none`, as in `sym.outline`.
  * `Session::with_config` fills nothing yet: no real provider exists.
* **Outside the expected files:** the whole-result comparisons of an
  empty `sym.search` in `crates/codeless-core/tests/sym_index.rs` and
  `crates/codeless/tests/sym_index.rs` gained `"source": "none"`.
