# Flags from the environment

As a maintainer
I want a `CODELESS` environment variable in the manner of `LESS`
so that I can set a few common options from my shell profile without
writing a configuration file.

## Refinement

* `CODELESS` is parsed as a sequence of short flags, in the tradition
  of the `LESS` variable read by the `less` pager — a convention
  Andreas already relies on (see `prompt.md`'s comparison of
  `less`-like tools).
* Mapped flags: `-N` (line numbers), `-S` (chop long lines), `-i`
  (case-insensitive search), `-R` (allow raw control characters
  through at the display level only — this must not bypass
  `sanitise`'s security guarantee from milestone 1), `-F` (quit if
  content fits one screen), `-X` (no alternate screen). Each maps to
  an option already registered by `options-registry`; no new options
  are registered here.
* This is its own layer, sitting at "environment" in `profiles`'
  order: a value from `CODELESS` wins over a file-based value and
  loses to an explicit command-line flag.
* An unrecognised flag character is reported once at startup and
  ignored, matching the file layers' "never blocks startup"
  tolerance.
* `config.sources` reports `"environment"` as the source for any
  option set this way, alongside file-sourced values.
* Out of scope: any `less` flag beyond the six listed above.

## Acceptance criteria

- [x] `CODELESS=-N codeless run config.get name=<line-numbers-option>`
      returns the value that flag maps to, not the built-in default.
- [x] `CODELESS=-NS` sets both mapped options, checked with
      `config.get` on each.
- [x] An unrecognised flag (for example `-Z`) does not prevent
      startup, and is reported exactly once, not once per command.
- [x] A value set via `CODELESS` is overridden by the same option
      given on the command line, for at least one of the six flags.
- [x] `config.sources` reports `"environment"` for an option set only
      through `CODELESS`, distinct from a file-sourced option in the
      same run.
- [x] `CODELESS=-R` against the milestone-0 hostile fixture still
      produces `doc.text` output with no raw ESC byte, proving `-R`
      does not weaken `sanitise`.

## Execution notes

* **Crates:** codeless-config.
* **Commands:** none (extends source reporting behind
  config.get/config.sources).
* **Depends on:** options-registry.
* **Model:** haiku.
