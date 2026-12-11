# keys-feed-sequence's property indexes the working directory

As a maintainer
I want the property of keys-feed-sequence to stay inside its own temp
directory
so that it passes alone as it does in ci, and never waits on an index
of the repository it runs in.

## Refinement

* **Found 2026-12-10.** `a_sequence_fed_in_one_call_does_what_its_keys_fed_one_by_one_do`
  (`crates/codeless-tui/tests/keys_feed_sequence.rs`) failed in a
  mutants baseline under load, then twice run alone in a worktree
  (`cargo test -p codeless-tui --test keys_feed_sequence`), each time
  "the view did not settle" after 30 s. Minimal input: emacs,
  `ctrl-f alt-, N`. The screen: `results:sym.references:one`, "no
  references to one yet (indexing)", status `indexing…`, and the
  breadcrumb `<worktree> › crates › codeless-tui`. It passes inside
  `cargo xtask ci`. An earlier seed of 2026-12-09 (`emacs f1 alt-> alt-, N`)
  is the same shape.
* **Cause, read from the screen:** after a key leaves a `results`
  document current (no file path), `alt-,` (`sym.references`) takes
  its project root from the working directory, the crate folder of the
  repository the test runs in, not from the test's temp directory. It
  indexes the whole repository; `settle` waits on `indexing…` and
  times out.
* **Read first, then choose:** which root `sym.*` uses on a generated
  document (`results`, `diff`, `help`): the working directory, as
  `fs_root.rs` says for "no path or document" — or should a `results`
  document keep the root of the document it was made from? If the
  answer is a behaviour change, stop and report it (the orchestrator
  decides; a contract row may change). Otherwise fix the test: the
  property's session gets its temp directory as its root, or leaves
  out the keys whose command indexes a project, saying why.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] The property passes ten times in a row run alone
      (`cargo test -p codeless-tui --test keys_feed_sequence`), and in
      `cargo xtask ci` (the orchestrator runs ci).
- [x] No test of the file indexes or walks outside its temp directory
      (checked by a test or stated with the reason in "As built").
- [x] The regression seeds of 2026-12-09 and 2026-12-10 are kept in
      the file's `proptest-regressions` and pass.

## Execution notes

* **Files:** `crates/codeless-tui/tests/keys_feed_sequence.rs` and its
  helpers; source only if the orchestrator decides a behaviour change.
* **Depends on:** nothing.

## As built

* **Read:** `sym.*` with no file takes `default_root`: the current
  document's project root, else that of the working directory. A
  `results`/`help` document has a pseudo path (`results:sym.references:one`),
  resolved against the working directory, so its root is the checkout
  the test runs in. That is the documented behaviour and no source
  change was made. (A `results` document keeping the root it was made
  from stays an open design question, not needed here.)
* **Fix, test only:** the session has no root or working-directory
  option, so each test, each property case and `pool` holds a
  `WorkDirectory` guard: a process-wide `Mutex` turn, a `TempDir` of its
  own as the working directory, and the previous directory restored
  before the `TempDir` drops (nothing is left in the temp directory).
  The red test
  `a_generated_document_has_a_root_outside_the_repository_the_test_runs_in`
  (`help.open`, then `fs.root`) failed before and passes.
* **A second flake found and fixed:** with the root right, the property
  failed on `emacs R alt-,`: `sym.references` reports "(indexing)" or
  the result depending on whether the index job beside the call has
  finished, so two sessions fed alike differ. `pool` leaves out the
  keys bound to `sym.*` (comment in the code).
* **Seeds:** the 2026-12-09 seed stays in `proptest-regressions`; its
  pool changed (`sym.` keys left out), so as a proptest seed it no
  longer replays the same keys. Both seeds' sequences
  (`emacs f1 alt-> alt-, N`, `emacs ctrl-f alt-, N`) are an explicit test,
  `a_name_looked_up_in_a_generated_document_indexes_only_the_temp_directory`,
  which feeds them and `settle`s.
* **No test indexes or walks outside its temp directory:** shown by the
  red test above for the working directory; the file's other tests
  open only absolute temp paths.
