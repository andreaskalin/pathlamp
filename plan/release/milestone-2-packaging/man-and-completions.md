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

- [ ] A generated man page for `codeless` lists every flag currently
      defined in the binary's argument parser, cross-checked by a test
      that walks the parser's own flag list.
- [ ] A generated bash completion script offers `-F`, `-X`, `-R` and
      the subcommands (`serve`, `run`, `ctl`, `render`) as completions
      when sourced in a test shell.
- [ ] A generated zsh completion script is produced and loads without
      error in a test zsh invocation.
- [ ] A CI check regenerates the man page and completions and fails
      the build if the regenerated output differs from what is
      committed, catching drift after a flag is added or renamed.
- [ ] `man codeless` (pointed at the generated page in a test
      environment) renders without `groff`/`man` errors.

## Execution notes

* **Crates:** codeless, xtask.
* **Commands:** none.
* **Depends on:** none.
* **Model:** haiku.
