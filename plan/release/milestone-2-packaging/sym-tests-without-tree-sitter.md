# The symbol tests pass without tree-sitter

As a maintainer
I want the suite without default features to pass
so that the build with no C in it stays tested.

## Refinement

* **Found 2026-12-13** by github-move's first GitHub run (job
  `linux-no-tree-sitter`, `cargo xtask ci --no-default-features`):
  `crates/pathlamp/tests/sym_calls.rs` fails twice
  (`run_sym_callers_lists_the_two_call_sites_from_extents`, line 198:
  `source` is `"none"`, expected `"tree-sitter"`; and
  `run_sym_callees_lists_the_calls_inside_the_function_not_its_callers`,
  line 211). The tests expect tree-sitter's answer in a build without
  it. GitLab's job of the same name had not run since pushes skipped
  CI, so this may not be the only one.
* The tests either run only with the feature, or check the answer the
  build without tree-sitter gives (as the test at line 166 does with
  `cfg!(feature = "tree-sitter")`). Run the whole suite with
  `--no-default-features` and fix every failure of this kind.
* Consider whether `cargo xtask ci` on this machine should catch this
  (it builds only the default features); say what was decided in "As
  built".
* No behaviour change of the program: `--allow-none` unless a test
  shows the program is wrong.

## Acceptance criteria

- [x] `cargo xtask ci --no-default-features` passes; the
      `linux-no-tree-sitter` job passes.

## Execution notes

* **Crates:** pathlamp (`tests/`), perhaps others.
* **Depends on:** none.
* **Points:** 2.
* **Model:** sonnet.

## As built

* **What failed:** only the two tests named above, in
  `crates/pathlamp/tests/sym_calls.rs`. The rest of the suite passes
  with `--no-default-features` (checked by running
  `cargo xtask ci --no-default-features` to the end after the fix).
* **Change:** both tests now check the answer the build without
  tree-sitter gives: `source` is `"none"` and the document text is
  "no callers of bump" / "no callees of run". With the feature they
  check what they checked before. The program is unchanged.
* **Developer-machine decision:** `cargo xtask ci` is left as it is
  (default features only). Running the whole pipeline a second time
  would double its length for every change. Proposal, not done: a
  `cargo xtask ci --no-default-features` run before a release or
  after a change to a feature-gated crate, which the GitHub job
  `linux-no-tree-sitter` already does on every push.
