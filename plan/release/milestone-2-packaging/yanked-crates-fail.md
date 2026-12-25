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

- [x] `Cargo.lock` has no yanked crate; the three are at 1.0.230 or later.
- [x] `cargo deny check` fails on a yanked crate, shown once with the old lock file,
      and the comment in `deny.toml` is true.

## Execution notes

* **Files:** `Cargo.lock`, `deny.toml`. No split roles; full `xtask ci`.
* **Points:** 1. **Model:** haiku. Before 0.2.0.

## As built (2026-12-25)

* serde, serde_core and serde_derive went from 1.0.229 to 1.0.230 in `Cargo.lock` and
  `THIRD-PARTY.md`; nothing else in the lock file moved.
* With `yanked = "deny"` and the old lock file `cargo deny check` ends with 1: "detected
  yanked crate" for each of the three. With the new one it passes.
* crates.io gives no reason for the yank, and neither do serde's release notes.
* From now on a crate withdrawn by its author makes the daily CI run red, with no change
  of ours: update it, or name it under `ignore` with a reason.

**Verified (orchestrator, 2026-12-25):** no behaviour; full `xtask ci` passed on 3def2bd6.
