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

- [ ] The choice is a pure function of the system and the variables, tested for each; Unix as
      before.
- [ ] On the Windows runner: an option and a user command in `%APPDATA%\pathlamp\config.toml`
      work with `HOME` unset, and with `HOME` set to another directory.
- [ ] The documentation is true for Windows.

## Execution notes

* **Crates:** pathlamp-config, pathlamp, docs. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet. Before 0.2.0.
