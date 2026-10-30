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

- [ ] Each survivor is caught by a test (new, or of another crate as
      rechecked above), shown by `cargo mutants -f <file> -F <pattern>`
      with the crate's `--features tree-sitter`, or recorded as
      accepted with its reason.
- [ ] "As built" lists each survivor and how it is caught.

## Execution notes

* **Crates:** codeless-index, codeless-core, xtask (tests only).
* **Depends on:** the four code 5 stories.
* **Model:** sonnet.
