# A yanked crate in the lock file fails the check

As a reader who installs pathlamp
I want no warnings about withdrawn crates
so that I can trust what I install.

## Refinement

* **Found 2026-12-24 by Andreas,** installing 0.1.0 on Windows 11: cargo warned that
  `serde`, `serde_core` and `serde_derive` 1.0.229 in `Cargo.lock` are yanked. The
  index says so, and has 1.0.230 (2026-12-08), not yanked.
* `cargo deny check advisories` finds it and only warns. The comment in `deny.toml`
  says that yanked crates fail: that is not the default, `yanked = "deny"` is needed.
* Why 1.0.229 was yanked is not known here: look at serde's release notes.

## Acceptance criteria

- [ ] `Cargo.lock` has no yanked crate; the three are at 1.0.230 or later.
- [ ] `cargo deny check` fails on a yanked crate, shown once with the old lock file,
      and the comment in `deny.toml` is true.

## Execution notes

* **Files:** `Cargo.lock`, `deny.toml`. No split roles; full `xtask ci`.
* **Points:** 1. **Model:** haiku. Before 0.2.0.
