# pathlamp finds its configuration file on Windows

As a reader on Windows
I want a `config.toml` where Windows programs keep theirs
so that my settings work with no variable set.

## Refinement

* **Found 2026-12-25,** by reading, while the Windows guide for Andreas was written.
  `pathlamp_config::file::config_file` looks at `--config`, `PATHLAMP_CONFIG`,
  `XDG_CONFIG_HOME` and `HOME`. Windows sets none of them (Git Bash sets `HOME`), so no
  configuration is read there: no key, rule, theme or user command of the reader's.
* On Windows, after `PATHLAMP_CONFIG` and an absolute `XDG_CONFIG_HOME`:
  `%APPDATA%\pathlamp\config.toml`, the user's own and never the project's. `HOME` is not
  asked there, so that the file is the same one from PowerShell and Git Bash. Taken by the
  orchestrator, reported to Andreas.
* The system is a parameter, as in `pathlamp_platform::dirs`; what lies beside the file
  (profiles, themes, rules, queries) follows it. `docs/configuration.md`, the manual page and
  `--help` say where it is.

## Acceptance criteria

- [x] The choice is a pure function of the system and the variables, tested for each; Unix as
      before.
- [x] On the Windows runner: an option and a user command in `%APPDATA%\pathlamp\config.toml`
      work with `HOME` unset, and with `HOME` set to another directory.
- [x] The documentation is true for Windows.

## Execution notes

* **Crates:** pathlamp-config, pathlamp, docs. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet. Before 0.2.0.

## As built (2026-12-25)

* `config_file` decides from the text and `System` what an absolute path is: on Unix a
  leading `/`; on Windows a drive with a root, or `\\server\name`, with either separator
  (`\\?\C:\...` counts). `XDG_CONFIG_HOME` and `APPDATA` must be so; `PATHLAMP_CONFIG` and
  `--config` are taken as written, as before.
  So the Unix choice is the same when asked on a Windows build, where `Path::is_absolute`
  refuses `/x`. The parts are joined by `Path::join`, the build's own separator: `\` in the
  Windows binary, which is the only one that asks for `System::Windows` outside tests (the
  acceptance tests expect the same of a Unix build asking for it).
* `base.toml`, profiles, rules, queries and `editors.toml` are found from the user file's
  directory and needed no change. There are no user theme files.
* The other Windows tests that run `pathlamp run` or `render` directly, and `cargo xtask
  smoke`, give it an `APPDATA` of its own. The pseudo-console harness clears the
  environment already.
* For the release notes: on Windows the configuration is `%APPDATA%\pathlamp`. A file
  under `HOME\.config` that pathlamp found through Git Bash's `HOME` is no longer read
  there; move it, or set `XDG_CONFIG_HOME` to that `.config`.

**On Windows (orchestrator, 2026-12-25):** the tests failed on the red commits (run 51810163055)
and pass with the implementation; run 51811005835, `cargo xtask smoke` too.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed on the branch; full `xtask ci`
passed on 74999402, with `main` merged in.
