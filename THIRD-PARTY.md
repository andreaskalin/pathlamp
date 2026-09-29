# Third-party software

Every crate that codeless depends on, directly or transitively, must be
listed here with its version and licence. `cargo xtask third-party`
(part of `cargo xtask ci`) compares this table with `cargo metadata`
and fails if a dependency is missing or a listed crate is no longer a
dependency. The licence allow-list itself lives in `deny.toml`.

## Dependencies

| Crate | Version | Licence |
|-------|---------|---------|

There are no external dependencies yet, so the table has no rows.

## Ported code

Code copied or adapted from other projects, with its licence and origin.

* markless (MIT), https://github.com/jvanderberg/markless. Placeholder:
  nothing has been ported yet.
