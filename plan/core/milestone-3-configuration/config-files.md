# Configuration files

As a maintainer
I want an optional TOML configuration file that never blocks startup
if it is broken
so that I can adopt configuration gradually, and a typo never leaves
me unable to start codeless at all.

## Refinement

* Configuration is TOML, loaded from the XDG config directory
  (`$XDG_CONFIG_HOME/codeless/` or `~/.config/codeless/` when unset),
  following the precedent of other TUI tools rather than inventing a
  new location convention.
* `--config PATH` overrides the discovered location; `CODELESS_CONFIG`
  does the same from the environment, with the command-line flag
  winning when both are given, consistent with this milestone's layer
  order.
* A malformed file (invalid TOML, or a value failing an option's
  schema from `options-registry`) is reported with the file path and
  the line where it failed, and startup proceeds: every option not
  affected by the broken section falls back to the next-lower layer
  (the built-in default, since profiles do not exist yet).
* The reported error is captured somewhere a test can observe it, not
  merely printed; making it fully queryable through `config.sources`
  is the next story's job.
* No file at all is fully supported: codeless with no configuration
  file anywhere runs with every option at its built-in default, per
  the "zero initial configuration" design note.
* Loading happens once at startup in this story; `config.reload`, for
  re-reading after a change, is added by `profiles`.

## Acceptance criteria

- [x] `codeless run config.list` with no configuration file anywhere
      succeeds and reports every option at its built-in default.
- [x] A valid TOML file setting one known option makes `config.get`
      for it return the file's value instead of the default.
- [x] A file with invalid TOML still lets startup succeed, with every
      option falling back to default and the parse failure recorded
      and observable in a test.
- [x] A file that is valid TOML but sets one option to a
      schema-invalid value still lets startup succeed: only that
      option falls back, and other valid options in the same file
      take effect.
- [x] `--config PATH` is used instead of the XDG-discovered location,
      verified against two files with different values for one
      option.
- [x] `CODELESS_CONFIG` is honoured when `--config` is absent, and
      overridden when both are given, verified with conflicting
      values.

## Execution notes

* **Crates:** codeless-config.
* **Commands:** none (config.reload is added by `profiles`).
* **Depends on:** options-registry.
* **Model:** sonnet.
