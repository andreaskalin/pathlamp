# The version on the command line

As a user who installed the program from crates.io
I want `codeless --version` to say which version I have
so that I can tell what I installed and quote it in a bug report.

Decided by Andreas on 2026-10-18, before the first publish: found
when publishable-workspace's install check ran `codeless --version`
and clap answered "unexpected argument '--version'".

## Refinement

* clap's own version flag: `#[command(version)]` on the top-level
  parser in `crates/codeless/src/main.rs`, which takes the version
  from `CARGO_PKG_VERSION` (the workspace version). It gives
  `--version` and `-V`; nothing else on the command line uses `-V`.
* Output as clap writes it: `codeless 0.1.0` and a newline on stdout,
  exit 0. No build date, commit or feature list.
* The subcommands do not get their own `--version`.
* Not a command of the command API: `rpc.discover` already gives
  `api_version`, and the program's version is a property of the
  binary, not of a session.

## Acceptance criteria

- [x] `codeless --version` and `codeless -V` print `codeless <the
      workspace version>` (read from `CARGO_PKG_VERSION` in the test,
      not written into it) and exit 0, in a black-box test of the
      built binary.
- [x] `codeless --help` lists `-V, --version`.

## Execution notes

* **Crates:** codeless (`src/main.rs`, a test under `tests/`).
* **Model:** haiku.
* **Points:** 1.
* **Split roles:** no.

## As built

* `crates/codeless/src/main.rs`: `version` added to the top-level
  `#[command(...)]` attribute. clap now answers `--version` and `-V`
  with `codeless <CARGO_PKG_VERSION>` on stdout, exit 0, and lists
  `-V, --version` in `--help`. Nothing else changed; the subcommands
  have no version flag of their own.
* `crates/codeless/tests/version.rs`: three black-box tests of the
  built binary (long flag, short flag, help). The version is read from
  `CARGO_PKG_VERSION` in the test, not written into it.
* Red commit `red: release/m2: codeless --version and -V print the
  version` ran with all three tests failing; the implementation
  commit makes them pass.
