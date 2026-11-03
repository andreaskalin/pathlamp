# Manual page and completions

As a keyboard user
I want a manual page and shell completions generated from codeless's
own argument definitions
so that `man codeless` and tab-completion are correct on day one and
stay correct as flags change.

## Refinement

* Both are generated from the same argument-parsing definitions that
  already drive the `codeless` binary's CLI, not hand-written and
  kept in sync manually — the track's "documentation is generated
  where it can be" stance applies here exactly as it does to the
  command reference.
* The manual page covers every subcommand and flag defined at the
  time it is generated: `codeless FILE`, `serve`, `run`, `ctl`,
  `render`, and the pager flags from milestone 1 (`-F`, `-X`, `-R`,
  `+N`, `+/pattern`, `+G`). A flag added later and not yet reflected
  in a regenerated man page is a documentation bug this story's own
  regeneration step is meant to prevent, via a CI check.
* Shell completions are generated for at least bash and zsh, matching
  the shells Andreas's own environment (kitty, zellij, bash) implies;
  fish is included if it comes for free from the same generation
  step, but is not separately hand-maintained if it does not.
* Generation runs as a build or CI step, not manually before each
  release — a CI check regenerates both and fails if the committed
  copies differ, the same drift-prevention pattern the command
  reference uses for `rpc.discover`.
* Out of scope: any content that is not mechanically derivable from
  the argument parser, such as worked examples — those belong in the
  user guide and scripting guide, not the man page.

* **From release 3's adjustment (2026-10-31):** release 3 adds `cargo
  xtask docs` (story command-reference), which generates
  `docs/commands.md` and `docs/keys.md` with a drift check. Make the
  manual page and the completions with the same generator and check,
  not a second one.

## Acceptance criteria

- [x] A generated man page for `codeless` lists every flag currently
      defined in the binary's argument parser, cross-checked by a test
      that walks the parser's own flag list.
- [x] A generated bash completion script offers `-F`, `-X`, `-R` and
      the subcommands (`serve`, `run`, `ctl`, `render`) as completions
      when sourced in a test shell.
- [x] A generated zsh completion script is produced and loads without
      error in a test zsh invocation.
- [x] A CI check regenerates the man page and completions and fails
      the build if the regenerated output differs from what is
      committed, catching drift after a flag is added or renamed.
- [x] `man codeless` (pointed at the generated page in a test
      environment) renders without `groff`/`man` errors.

## Execution notes

* **Crates:** codeless, xtask.
* **Commands:** none.
* **Depends on:** none.
* **Model:** haiku.

## As built

* The binary has one hidden option, `--generate KIND` (not in
  `--help`; a test checks), in `crates/codeless/src/generate.rs`
  (clap_mangen, clap_complete): `list`, `man`, `man:<subcommand>` for
  each subcommand (`run`, `caps`, `render`, `serve`, `ctl` today),
  `bash`, `zsh`, `fish`. Chosen over a library target because the CLI
  types live in `main.rs`.
* `cargo xtask docs` (release 3's generator) writes them and `--check`
  covers them: `docs/man/codeless.1` and one page per subcommand,
  `completions/codeless.bash`, `completions/_codeless`,
  `completions/codeless.fish`. `docs/releasing.md` says how packages
  pick them up, and that a version bump needs `cargo xtask docs` (the
  pages carry the version). `cargo install` installs neither.
* Deviations: one page per subcommand (clap_mangen's layout);
  `+LINE`, `+G`, `+/PATTERN` are a positional argument, shown as such.
* New dependencies, MIT OR Apache-2.0, no C: clap_complete 4.6.11,
  clap_mangen 0.3.3, roff 1.1.1 (`THIRD-PARTY.md`, the acknowledgements).
* Tests: `crates/codeless/tests/man_and_completions.rs` (every flag of
  the parser on its page; bash offers `-F -X -R` and the subcommands;
  `man --warnings -l` clean on every page; the zsh load test, which
  skips without zsh: zsh is not installed on Andreas's machine).
* Verified by the orchestrator: `cargo xtask ci` and `ci
  --no-default-features` green, red 1 of 1, `docs --check` on the
  final main.
