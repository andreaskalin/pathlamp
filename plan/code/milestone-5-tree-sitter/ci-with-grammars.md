# CI with grammars

As a maintainer
I want CI to prove both that the default build needs no C and that
the static musl build works with the grammars compiled in
so that decision D7's exception is checked by a machine every time,
not claimed.

## Refinement

* `.gitlab-ci.yml`: the `linux-glibc` job runs `cargo xtask ci` as
  now (the default build, no feature). The `linux-musl` job installs
  `musl-tools` (`apt-get install -y musl-tools` on the `rust:1`
  image; the research found the grammar build scripts fail without
  `x86_64-linux-musl-gcc`) and runs `cargo xtask ci --target
  x86_64-unknown-linux-musl --features tree-sitter`. So every push
  tests the feature on musl and the default on glibc, and the pipeline
  does not double in length.
* `cargo xtask ci` gains `--features <list>`, passed through to every
  cargo invocation it makes (build, test, clippy, the binary-size
  report of `grammar-feature`); `cargo xtask ci-container` passes it
  to the job it runs, so the musl job is reproducible locally.
* **The no-C check**, in xtask, part of `cargo xtask ci` when run
  without `--features`: read `cargo metadata` (as `licences.rs` does)
  resolved for the default features, and fail if the graph contains
  `cc`, `tree-sitter`, `tree-sitter-language` or any crate whose name
  starts with `tree-sitter-`. The message names the crate and the
  path to it. This is the test of the hard rule in `CLAUDE.md`.
* `cargo xtask red` and `cargo xtask stress` need no change: a story's
  red commits that touch the feature are checked with `--features`
  given explicitly in the brief.
* "As built" records the musl job's duration before and after, and
  the size of the musl release binary with the feature.
* Out of scope: a macOS or Windows job (term 5), caching the compiled
  grammars between pipelines, cross builds (`cross`, `cargo-zigbuild`:
  not verified by the research).

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * `xtask/src/main.rs`: `Options { target, root, deny_checks, runs,
    packages, bin, script_timeout, any_version }`, `parse_options`,
    `CI_ORDER` (fmt, clippy, test, deny, third-party, publish-metadata,
    scripts), `run_named`, and `cargo(options, args, takes_target)`,
    which puts `--target` before any `--`. `--features <list>` joins
    `Options` and goes where `--target` goes, for `clippy` and `test`
    (and `build` where a task builds); `fmt`, `deny` (all features
    already) and `third-party` (`--all-features` since
    grammar-feature) take none. `cargo xtask stress` and `bench` build
    their own commands (`stress`, `bench_command`) and get the flag
    the same way.
  * `.gitlab-ci.yml`: `linux-glibc` and `linux-musl` differ in one
    line today (`--target x86_64-unknown-linux-musl`); both install
    `cargo-deny`. `xtask/src/container.rs::parse_jobs(yaml)` already
    parses the file for `cargo xtask ci-container [JOB...]`, with
    unit tests; the test that the two jobs differ only in the target,
    the feature and the `apt-get install -y -qq musl-tools` line
    belongs beside them, not in `examples/scripts/` (those are
    end-to-end scripts of the binary, run by `xtask/src/scripts.rs`).
  * The metadata reader: `xtask/src/licences.rs::cargo_metadata(root)`
    runs `cargo metadata --format-version 1 --locked` and
    `external_packages` walks `packages` against `workspace_members`.
    The no-C check reuses the reader with the default features
    (**not** `--all-features`, which the third-party check now
    passes), and names the offending crate and the member that pulls
    it in, which is found by walking `resolve.nodes` from the members.
  * `rust:1` is Debian-based; `musl-tools` is in Debian's `apt`. The
    multiplexer job shows the `apt-get update -qq && apt-get install
    -y -qq` form to copy.
* **What the story got wrong or left open.**
  * "The binary-size report of grammar-feature" is `cargo xtask size`
    (question 2 of the milestone) and not part of `ci`; `--features`
    reaches it like every other task.
  * `cargo xtask ci --features tree-sitter --target
    x86_64-unknown-linux-musl` in the container needs podman or
    docker on the machine; the criterion is met once in the container
    and on every push on GitLab. The static check is `file` or `ldd`
    on `target/x86_64-unknown-linux-musl/debug/codeless`, run by hand
    in the container (not a test: the test suite has no musl target to
    assume).
  * The no-C check runs in `ci` **only when `--features` is empty**: a
    `ci --features tree-sitter` has `cc` by design.
* **Files touched:** `xtask/src/main.rs` (`--features`, the check in
  `CI_ORDER` as `no-c`), `xtask/src/licences.rs` (the metadata reader
  shared), `xtask/src/no_c.rs` (new: the walk, the message, a test on
  a metadata fixture under `xtask/src/fixtures/`), `xtask/src/container.rs`
  (the yml test), `.gitlab-ci.yml`, `docs/releasing.md` only if it
  describes the CI jobs (check; a sentence on the feature in the musl
  job).
* **Split roles:** none.
* **Points 2 → 3**: `--features` through every task, the no-C check
  with its fixture test, the yml test, and a container run are four
  separate pieces.
* **Model:** sonnet.

## Acceptance criteria

- [x] `cargo xtask ci --features tree-sitter --target
      x86_64-unknown-linux-musl` passes in the CI container (`cargo
      xtask ci-container linux-musl`) with `musl-tools` installed, and
      the resulting binary is static (`ldd` reports none) and parses a
      Rust fixture through `sym.outline` with `source: "tree-sitter"`
      (recorded in "As built", with the job's duration before and
      after).
- [x] `cargo xtask ci` (no features) runs the no-C check and passes; a
      test of the check against a metadata fixture that lists `cc`
      fails with a message naming `cc` and the dependent crate; with
      `--features tree-sitter` the check is skipped and the output says
      so.
- [x] `.gitlab-ci.yml`'s two check jobs differ only in the target, the
      feature and the `musl-tools` install line; a test in
      `xtask/src/container.rs` checks it on the file as committed.
- [x] `cargo xtask ci --features tree-sitter` on glibc passes locally
      (the feature's tests run there too when asked), and `--features`
      reaches `clippy`, `test`, `stress`, `bench` and `size`.

## Execution notes

* **Crates:** xtask (`--features`, the no-C check), `.gitlab-ci.yml`.
* **Commands:** none.
* **Depends on:** grammar-feature.
* **Model:** sonnet.

## As built (2026-10-29, merged with the first criterion open)

* **The no-C check:** `xtask/src/no_c.rs`, a breadth-first walk of
  `cargo metadata --locked` (default features) from the workspace
  members, forbidding `cc`, `tree-sitter` and `tree-sitter-*`, each hit
  named with its path (`app -> index -> tree-sitter-rust -> cc`). In
  `CI_ORDER` as `no-c` after `deny`, and a sub-command of its own; with
  `--features` it is skipped with a note. `licences::cargo_metadata` is
  shared.
* **`--features`** reaches clippy, test, stress (`stress_test_args`),
  bench, size, scripts and mux-smoke; not fmt, fetch or deny.
  `cargo xtask red` still runs default features only (it runs its own
  `cargo test --workspace`): feature-gated red tests are checked by hand.
* **`.gitlab-ci.yml`:** `linux-musl` installs `musl-tools` and runs
  `cargo xtask ci --target x86_64-unknown-linux-musl --features
  tree-sitter`; a test checks that it differs from the glibc job only
  there.
* **The first criterion, open.** In the container (`cargo xtask
  ci-container linux-musl`, under `taskset`; podman's own processes
  could not be pinned without changing xtask) fmt and clippy passed
  with the ten grammars on musl, and the `test` step failed on the
  file-watch tests, as on the host (inotify held by another project's
  codegraph server; the container shares the host's limits). The
  remaining steps run one by one in the container passed (deny,
  third-party, publish-metadata, scripts 5 of 5); `ldd` says
  `statically linked`. `sym.outline` gave `"source": "scopes"`: nothing
  uses the tree-sitter source until tree-sitter-symbols. To tick: after
  tree-sitter-symbols, with the watches free, run the container job
  whole and the outline on its binary, and record the job's duration.
  The fourth criterion was met on 2026-10-29 evening: `cargo xtask ci
  --features tree-sitter` green on `main` (bb30596) once the watches
  were free.
* **The first criterion, met on 2026-10-30.** On `main` at 4146229
  (tree-sitter-symbols in), with the inotify watches free, `cargo xtask
  ci-container linux-musl` passed whole in 497 s (the earlier run had
  no whole time to compare with: it failed at `test`). Its binary
  (`x86_64-unknown-linux-musl/debug/codeless`, in the job's target
  volume) is `static-pie`, `ldd` says `statically linked`, and
  `codeless run sym.outline path=fixtures/code/impls.rs` gives
  `"source":"tree-sitter"`, `impl Point` at level 1 with its methods at
  level 2. The debug binary is 87 MB; the release size with the feature
  is in tree-sitter-symbols' "As built" (glibc, 28.9 MB).
* **Verified by the orchestrator:** red 3 of 3, fmt, clippy with
  default and all features, deny, `cargo xtask no-c`, xtask's tests;
  the suite green but the six file-watch targets.
