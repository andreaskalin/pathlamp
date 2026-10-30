# Closing code 5's mutants gaps

As a maintainer
I want a test for each behaviour `cargo mutants` showed untested in
code 5's code
so that the milestone's new code is pinned down before it is ticked.

## Refinement

* **Found** on 2026-10-30 by `cargo mutants --in-diff` over code 5's
  `src` changes (from the parent of ff500a1 to `main` at 10bcacd,
  `codeless-index`, `codeless-core`'s highlight, index, symbols,
  config_files, `commands/{sym,config,doc}.rs`, and `xtask`'s `no_c.rs`
  and `container.rs`), in three parts, each crate with its own
  `--features tree-sitter`; xtask `--in-place` (one of its tests needs
  git). index: 115 tested, 8 missed, 84 caught, 20 unviable, 3
  timeouts. core: 58 tested, 4 missed, 37 caught, 17 unviable. xtask:
  13 tested, 1 missed, 12 caught.
* **Not yet rechecked against other crates' tests.** cargo-mutants ran
  each crate's own tests. A rerun with `--test-workspace=true` gave
  only timeouts (the workspace suite is longer than its automatic 56 s
  limit) and, for core, a baseline that failed on `user_foreground`'s
  signal race (story ext 1 foreground-test-race). So: for each
  survivor, first apply it by hand and run the tests of `codeless-core`
  and `codeless` with `--features tree-sitter` (for example
  `cargo test -p codeless -p codeless-core --features codeless/tree-sitter`).
  If one fails, it is caught: record it, no new test.
* **The survivors** (the source line, then the mutant):
  * `codeless-index/src/tree_sitter/mod.rs:88`
    `taken.retain(|earlier| earlier.language != query.language)`:
    `!=` → `==` in `TreeSitterSource::with_queries` (a second query for
    one language replaces the first).
  * `mod.rs:193-194` `&& text.is_char_boundary(r.start) &&
    text.is_char_boundary(r.end)`: `&&` → `||` twice in `tags` (a range
    off a character boundary is dropped).
  * `mod.rs:198` `if range.is_empty() || !inside(&range) ||
    !inside(&tag.range)`: `||` → `&&` in `tags`.
  * `mod.rs:277` `while i < after.len()`: `<` → `<=` in `uncommented`
    (the comment stripping of `impl` labels at the end of the text).
  * `mod.rs:310` `if symbol.role != SymbolRole::Definition ||
    symbol.kind != SymbolKind::Function`: `||` → `&&` in `methods`.
  * `mod.rs:321` `.min_by_key(|(outer, _)| outer.end - outer.start)`:
    `-` → `+` and `-` → `/` in `methods` (the innermost enclosing
    class).
  * `codeless-core/src/config_files.rs:294`
    `Err(error) if error.kind() == ErrorKind::NotFound`: guard → `true`
    in `load_queries` (an unreadable `queries/` directory is an issue,
    a missing one is not).
  * `codeless-core/src/highlight.rs:578` `if !*live ||
    worker.is_cancelled()`: `||` → `&&` in `run` (a job cancelled
    during the tree-sitter parse ends cancelled).
  * `codeless-core/src/index.rs:108` `let same = self.queries ==
    queries` and `:112` `held.files() == rules.files()`: `==` → `!=` in
    `Indexing::set_rules` (unchanged rules and queries keep the index;
    changed ones drop it).
  * `xtask/src/no_c.rs:19`: `check_default` replaced with `Ok(())`
    (the no-C check over the real workspace finds nothing in the
    default build, and fails if it would).
* A survivor with no observable effect is accepted, with the reason in
  "As built". Tests only: no behaviour changes. If a test shows the
  mutant is right and the code wrong, stop and report.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] Each survivor is caught by a test (new, or of another crate as
      rechecked above), shown by `cargo mutants -f <file> -F <pattern>`
      with the crate's `--features tree-sitter`, or recorded as
      accepted with its reason.
- [x] "As built" lists each survivor and how it is caught.

## As built

Tests only; no production code changed, no real bug found. Each
survivor was applied by hand and the new test shown to fail with it.

* `mod.rs:88` (`!=` to `==`, `with_queries`): caught by the new
  `a_second_query_for_a_language_replaces_the_first`
  (`codeless-index/tests/queries.rs`): the id of two queries for one
  language equals that of the last alone, and a query of another
  language stays.
* `mod.rs:310` (`||` to `&&`, `methods`): caught by the new unit test
  `a_class_in_a_class_and_a_reference_in_a_class_stay_what_they_are`.
* `mod.rs:321` (`-` to `+` and `-` to `/`, `methods`): caught by the new
  unit test `the_innermost_enclosing_definition_decides` (one nest
  where the sum of the ends picks the outer class, one where the
  integer quotient ties and the first, outer, one wins).
* `config_files.rs:294` (guard to `true`, `load_queries`): caught by the
  new `a_queries_path_that_cannot_be_read_as_a_directory_is_an_issue`
  (`queries` is a file).
* `index.rs:108` and `:112` (`==` to `!=`, `set_rules`): caught by the
  new `after_a_query_is_written_and_config_reload_the_index_is_not_complete_until_indexed_again`
  and `after_a_rule_file_changes_and_config_reload_the_index_is_not_complete_until_indexed_again`
  (`codeless-core/tests/query_overrides.rs`; the rule one uses awk,
  which has no grammar, since the older rules-and-index tests are
  ignored with the feature). Changed queries or rules make
  `sym.search` incomplete until `sym.index` runs again; unchanged ones
  keep it complete. (The other direction of the mutant, a rebuilt
  chooser with the same id, has no effect to observe.)
* `index.rs:115` (`&&` to `||`, found by the rerun of `set_rules`):
  caught by the new
  `a_source_set_by_the_embedder_stays_when_the_queries_change`.
* `xtask/src/no_c.rs:19` (`check_default` to `Ok(())`): caught by the
  new `a_workspace_that_cargo_cannot_read_fails`; the new
  `the_default_build_of_this_workspace_passes` pins the pass.
* Accepted, no observable effect:
  * `mod.rs:193`, `:194` (`&&` to `||`, the character-boundary tests of
    `inside` in `tags`) and `mod.rs:198` (`||` to `&&`): a range of
    tree-sitter-tags on a `&str` is always inside the text and on
    character boundaries, and an empty range is dropped later too
    (`kind` finds no syntax type 0): removing the whole check changes
    no test, and a missing (zero-width) name node yields no tag. The
    checks are a guard against a crate bug, not reachable.
  * `mod.rs:277` (`<` to `<=`, `uncommented`): at `i == after.len()`
    the slice is empty, `i` moves one past, and the loop ends as it
    would: an equivalent mutant.
  * `highlight.rs:578` (`||` to `&&`, the check after the parse): a
    job cancelled by `job.cancel` is marked cancelled at once and what
    the worker returns afterwards is dropped (`jobs/mod.rs`), so the
    check only saves the work after the parse. A test cancelling in
    the parse window (a one-line 4 MB file, cancelled after the chunk
    event) passed with the mutant for that reason and was not kept.
* cargo-mutants (`CARGO_PROFILE_DEV_DEBUG=0`, under `taskset`):
  * `-f crates/codeless-index/src/tree_sitter/mod.rs --features
    tree-sitter -j 2 -F 'with_queries|tags|uncommented|methods'`: 46
    tested, 36 caught, 3 unviable, 3 timeouts (`uncommented`'s `+=`,
    loops forever), 4 missed (the accepted ones above).
  * `--in-place -f xtask/src/no_c.rs -F check_default`: 1 caught.
  * `-f crates/codeless-core/src/config_files.rs -F load_queries
    --features tree-sitter -j 2`: 7 tested, 6 caught, 1 unviable.
  * `-f crates/codeless-core/src/index.rs -F set_rules ...`: 7 tested,
    7 caught (after the new embedder test; 1 missed before it).
  * `highlight.rs` `run` was not rerun: accepted as above.

## Execution notes

* **Crates:** codeless-index, codeless-core, xtask (tests only).
* **Depends on:** the four code 5 stories.
* **Model:** sonnet.
