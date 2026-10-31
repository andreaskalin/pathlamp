# Tree-sitter by default

As someone who runs `cargo install codeless`
I want the tree-sitter symbols without asking for them
so that what I install is what the project ships.

## Refinement

* **Decided** by Andreas on 2026-10-31, after code 5's demo (P81, D7
  revised): `tree-sitter` becomes a default feature. The hard rule in
  `CLAUDE.md` now reads "no C dependencies in the build without default
  features (`--no-default-features`)"; `docs/architecture.md` and
  `docs/decisions.md` are already changed (the orchestrator). This
  story makes the code, the checks and the docs match.
* **What changes:**
  * `default = ["tree-sitter"]` on the binary crate `codeless`, forwarding
    as today (`codeless-core`, `codeless-index`). Decide whether the
    library crates keep it off by default (a library user opts in) or
    on: say which and why in "As built". The comments that say "never
    in the default build" (`Cargo.toml`, the crates' `Cargo.toml`)
    say what holds now.
  * `xtask no_c.rs`: the check examines the build without default
    features, and its messages and doc comments say so. It must still
    fail for a C crate that gets into that build (keep its existing
    tests' strength; mutants found gaps here before).
  * `cargo xtask ci`: the default run builds and tests the default
    build, now with tree-sitter; a way to run the suite without default
    features (`--no-default-features`, passed through like
    `--features`). The glibc CI job (`.gitlab-ci.yml`) runs the suite
    both ways, or the default one plus the no-C build; the musl job
    and `xtask container` no longer need `--features tree-sitter` to
    get it (keep `musl-tools`). `cargo xtask stress` and `red` follow
    the default.
  * The tests that are ignored or adapted with the feature (27 outline
    tests of code 2 ignored, four adapted: see code 5's
    tree-sitter-symbols "As built") keep running in the build without
    default features.
  * `cargo deny check` and `THIRD-PARTY.md` cover the default graph,
    which now has the grammar crates (check they are already listed).
  * Docs: `README.md` (install), `docs/configuration.md` and
    `docs/releasing.md` wherever they say the feature is off by
    default or must be asked for; say how to build without it.
* **Not in this story:** the second, smaller release build
  (release-builds), and publishing.
* Test first: a `red:` commit (for example an xtask test that the
  no-C check reads the graph without default features, and a test that
  the default build's `sym.outline` answers `source: "tree-sitter"`),
  then the change.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [x] `cargo build` with no flags gives a binary whose `sym.outline`
      of a Rust file answers `"source": "tree-sitter"`; with
      `--no-default-features` it answers `"scopes"`.
- [x] The no-C check runs on the build without default features and
      fails for a C crate added there (test).
- [x] `cargo xtask ci` passes, and passes with
      `--no-default-features`; CI configuration runs both.
- [x] Docs say tree-sitter is on by default and how to build without
      it; no doc or comment still says it is off by default.

## Execution notes

* **Crates:** codeless, codeless-core, codeless-index (`Cargo.toml`),
  xtask (`no_c.rs`, `ci`, `container.rs`), `.gitlab-ci.yml`, docs.
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.

## As built

* `crates/codeless/Cargo.toml`: `default = ["tree-sitter"]`. The
  library crates `codeless-core` and `codeless-index` keep it off by
  default (a library user opts in and needs no C compiler); only the
  binary opts in, which is what `cargo install` builds. Under `cargo
  test --workspace` feature unification gives every crate the feature.
* `xtask`: a `--no-default-features` flag (before `--features` and
  `--target`); the no-C check reads `cargo metadata
  --no-default-features` and is never skipped any more; `xtask size`'s
  "without tree-sitter" build passes `--no-default-features`.
* CI: `linux-glibc` runs the default (tree-sitter) suite; `linux-musl`
  needs no `--features` (keeps `musl-tools`); a new job
  `linux-no-tree-sitter` runs `cargo xtask ci --no-default-features`.
  `xtask container` runs these too (not run locally).
* Docs: `README.md` (building), `docs/configuration.md`,
  `docs/releasing.md` (the `cargo install` smoke needs a C compiler),
  `THIRD-PARTY.md` wording.
* Tests (`crates/codeless/tests/run_outline.rs`): the manifest's
  default, and `sym.outline` of a Rust file answering `tree-sitter`
  with the feature and `scopes` without.
* Verified by the orchestrator: `cargo xtask ci` and `cargo xtask ci
  --no-default-features` green, red 1 of 1. The musl container job
  runs on the next push.
