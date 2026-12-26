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

- [x] `codeless --session x ctl session.info`, `codeless --no-socket
      run doc.info` and `codeless FILE run config.list` (FILE before a
      subcommand) are usage errors, status 2, and nothing runs (black
      box). `--keys` and `--mouse` are assignment flags, global like
      `-N`: `codeless --keys less run …` and `codeless --mouse never
      serve …` are accepted and set `keys.profile` and `term.mouse`.
- [x] The global options still work before a subcommand: `codeless
      --set view.line_numbers=true run config.get
      name=view.line_numbers` is `true`; `codeless -N run …` likewise;
      `codeless --color never render FILE` renders.
- [x] The viewer forms are unchanged: `codeless --session x FILE`,
      `codeless --no-socket FILE`, `codeless --keys less FILE` (the
      existing tests stay green).
- [x] `codeless --help` describes `--session` as the viewer's own
      name, with `ctl --session` for choosing one.

## Execution notes

* **Crates:** codeless (`main.rs`), tests in `crates/codeless/tests/`.
* **Commands:** none.
* **Depends on:** none.
* **Split roles:** none.
* **Model:** haiku (one clap setting, help text, black-box tests).
* **Points:** 1.

## As built

* Not the clap setting from the refinement. `args_conflicts_with_subcommands
  = true` was tried and is not viable: clap then stops recognising the
  subcommand whenever a global option comes first. `codeless -N run
  config.get ...`, `codeless --set ... run ...` and `codeless --color never
  render FILE` all failed with "only one FILE is allowed", so the globals
  were not left out of the conflict, and the setting was dropped (the
  refinement's stop condition).
* Instead, in `crates/codeless/src/main.rs`: `Cli::command().try_get_matches()`,
  then `refuse_viewer_options_before(&matches)`, then
  `Cli::from_arg_matches`. When a subcommand is present, every argument that
  is not `global` and whose `value_source` is `CommandLine` is refused with
  clap's `ArgumentConflict` error (status 2, nothing runs):
  "--session applies to the viewer only; it cannot come before the
  subcommand `ctl`; to choose a session, put it after the subcommand, e.g.
  `codeless ctl --session x …`". The `--session` hint is the only
  option-specific text. Nothing is named as a list; FILE is covered by the
  same rule (`value_source` of `file`), and `view` / the file handling are
  untouched.
* `--session` help now says it names this viewer's own session and points
  to `ctl --session NAME`.
* Tests: `crates/codeless/tests/viewer_options.rs` (7). Red commits b42ab9b
  (the refusals, globals, viewer forms, help) and 5b3bf83 (the refusal
  message names the option and, for `--session`, the `ctl` form). Already
  green before the change: the globals test and the viewer-forms test. The
  refusal tests and the help test failed before the change.
* No existing test changed.
* Decision (coordinator, after the `--keys` conflict): `--keys` and
  `--mouse` stand for `--set` assignments (`keys.profile`, `term.mouse`),
  so they are `global = true`, like `-N`. They are accepted before or
  after any subcommand, and `key_profile_flag` passes unchanged. The
  refusal is therefore only for `--session`, `--no-socket` and FILE, which
  are the viewer's own. The generic check in `refuse_viewer_options_before`
  names no options, so it needs no list. The `--session` hint is the only
  option-specific text.
* Tests (`viewer_options.rs`, 7): the `--keys vi render` and `--mouse
  never serve` refusals were replaced by an acceptance test; a FILE before
  a subcommand is refused. Red commit bd83ef7 holds the test change: at
  HEAD the acceptance test already passes (green), and the FILE and
  `--session`/`--no-socket` refusal tests fail.
