# Viewer options before a subcommand are refused

As a reader
I want an option in the wrong place to be refused
so that it is never silently ignored.

## Refinement

Found by Andreas on 2026-10-25: `codeless --session=x ctl search.tree
…` answered "several sessions are running (…, x); choose one with
--session NAME". Decided the same day (P73 in `docs/decisions.md`):
refuse, by a general rule, not a fix for one flag.

* The top-level options of `Cli` in `crates/codeless/src/main.rs` are
  of two kinds. The `global = true` ones (`--set`, `--config`,
  `--profile`, `--color`, `--glyphs`, `--background`, `--no-query`,
  `--query-timeout`, `-N -S -i -R -F -X`) apply to every mode and stay
  accepted anywhere. The others (`--session`, `--no-socket`, `--keys`,
  `--mouse`, and FILE) belong to the viewer only; with a subcommand
  they are accepted and ignored today.
* New: clap's `args_conflicts_with_subcommands = true` on `Cli`, so a
  viewer-only option followed by a subcommand is clap's usage error,
  status 2. Check that clap leaves the global options out of the
  conflict (a test below); if it does not, stop and report rather
  than hand-writing a list.
* `ctl --session` and `serve --session` are unchanged.
* `--help` of `--session` says it names the viewer's session, and
  points to `ctl --session` for choosing one.

## Acceptance criteria

- [ ] `codeless --session x ctl session.info`, `codeless --no-socket
      run doc.info`, `codeless --keys vi render FILE` and `codeless
      --mouse never serve --headless --size 80x24` are usage errors,
      status 2, and nothing runs (black box).
- [ ] The global options still work before a subcommand: `codeless
      --set view.line_numbers=true run config.get
      name=view.line_numbers` is `true`; `codeless -N run …` likewise;
      `codeless --color never render FILE` renders.
- [ ] The viewer forms are unchanged: `codeless --session x FILE`,
      `codeless --no-socket FILE`, `codeless --keys less FILE` (the
      existing tests stay green).
- [ ] `codeless --help` describes `--session` as the viewer's own
      name, with `ctl --session` for choosing one.

## Execution notes

* **Crates:** codeless (`main.rs`), tests in `crates/codeless/tests/`.
* **Commands:** none.
* **Depends on:** none.
* **Split roles:** none.
* **Model:** haiku (one clap setting, help text, black-box tests).
* **Points:** 1.
