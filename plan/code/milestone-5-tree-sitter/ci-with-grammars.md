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

## Acceptance criteria

- [ ] `cargo xtask ci --features tree-sitter --target
      x86_64-unknown-linux-musl` passes in the CI container (`cargo
      xtask ci-container linux-musl`) with `musl-tools` installed, and
      the resulting binary is static (`ldd` reports none) and parses a
      Rust fixture through `sym.outline` with `source: "tree-sitter"`.
- [ ] `cargo xtask ci` (no features) runs the no-C check and passes; a
      test of the check against a metadata fixture that lists `cc`
      fails with a message naming `cc` and the dependent crate.
- [ ] `.gitlab-ci.yml`'s two jobs differ only in the target, the
      feature and the `musl-tools` install line; a test in xtask (or a
      script in `examples/scripts/`) checks the file names both.
- [ ] `cargo xtask ci --features tree-sitter` on glibc passes locally
      (the feature's tests run there too when asked).

## Execution notes

* **Crates:** xtask (`--features`, the no-C check), `.gitlab-ci.yml`.
* **Commands:** none.
* **Depends on:** grammar-feature.
* **Model:** sonnet.
