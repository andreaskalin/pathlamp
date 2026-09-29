# Stacked profiles

As a maintainer
I want named configuration profiles layered in a fixed order, and to
be able to ask where each value came from
so that I can share a base configuration and still know exactly which
file is responsible when something looks wrong.

## Refinement

* This story completes the layer order from this milestone's design
  notes: built-in defaults → base file → named profile file(s) → user
  file → environment (`env-flags`) → command line. An absent layer
  contributes nothing, per "never required".
* A named profile is a TOML file selected by name (a `profile = "vi"`
  setting, or `--profile NAME`), resolved in the same directory
  `config-files` established; more than one can be requested, applied
  in the order given, later winning within that layer.
* `config.sources` reports, per effective option value, which layer
  and which file (path plus line) it came from, or `"built-in"` —
  the command this milestone's demo relies on directly.
* `config.reload` re-reads every file-based layer without restarting,
  applying the same broken-file tolerance as `config-files`: a newly
  broken file falls back to the next-lower layer for its options
  rather than discarding the whole reload.
* A value set with `config.set` is the topmost layer, named
  `runtime`. It wins over the command line, lasts for the session, and
  is reported by `config.sources` as `runtime`. `config.reload` keeps
  runtime values.
* Reloading is bounded to configuration: it does not touch session
  state or re-open documents from `core/milestone-2`.

## Acceptance criteria

- [ ] With a base file setting option A and a profile setting option
      B, `config.get` returns the base value for A and the profile
      value for B.
- [ ] With both setting the same option to different values,
      `config.get` returns the profile's value.
- [ ] `config.sources` reports the base file's path for an
      option it alone sets, and `"built-in"` for one set nowhere.
- [ ] `config.reload` after editing a value in a watched file on disk
      makes `config.get` return the new value, without a restart.
- [ ] `config.reload` after a previously valid file becomes invalid
      TOML falls that file's options back a layer, leaving options
      from other files unaffected.
- [ ] `codeless run config.sources | jq` succeeds and lists a source
      for every option `config.list` reports.

## Execution notes

* **Crates:** codeless-config.
* **Commands:** config.sources, config.reload.
* **Depends on:** config-files.
* **Model:** sonnet.
