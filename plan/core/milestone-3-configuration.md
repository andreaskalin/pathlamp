# Milestone 3 — Configuration

Goal: configuration that is never required and is always inspectable.
pathlamp must be useful the moment it is installed, with zero
configuration files anywhere, and once a file exists it must be
possible to ask, for any option, exactly where its effective value
came from.

Phase: 3
Depends on: core/milestone-2.

Demo: start with no configuration file at all, confirm pathlamp runs
normally; then add a profile and show, with `pathlamp run
config.sources`, which file each value came from.

## Design notes (apply to all stories)

* Zero initial configuration. Every option has a default that makes
  the tool useful; nothing in this milestone requires a user to write
  a file before pathlamp is usable.
* A broken configuration file never prevents startup. The error names
  the file and line where parsing failed; every other configuration
  source still applies, so one typo in a profile does not take down
  the whole session.
* Layers, later wins: built-in defaults → base → named profile → user
  file → environment → command line → runtime (`config.set`). This
  order is fixed and is not itself configurable.
* Options are typed and registered (not read as free-form key/value
  pairs), so `config.list` and any later generated documentation are
  complete by construction: an option cannot exist without also
  having a description and a schema.

## Stories

* [x] [Options registry](milestone-3-configuration/options-registry.md) — 5 pts
* [x] [Configuration files](milestone-3-configuration/config-files.md) — 3 pts
* [x] [Stacked profiles](milestone-3-configuration/profiles.md) — 3 pts
* [x] [Flags from the environment](milestone-3-configuration/env-flags.md) — 2 pts

Total: 13 pts
