# Milestone 2 — Packaging

Goal: install codeless with one command on the owner's actual
platforms — Ubuntu, Arch and macOS — and let it be dropped onto a
fresh remote host as a single static binary with no dependencies to
install first.

Phase: 4
Depends on: release/milestone-1.

Demo: `cargo install codeless`; an Arch package; a Debian package; a
static binary copied to a fresh remote host runs.

⚠️ Andreas: `codeless` and the nineteen `codeless-*` library crate
names were free on crates.io on 2026-10-13. There is no reservation:
the names are taken by publishing the workspace, which needs his
crates.io account (login is by GitHub account; the private one), a
token for the first publish, and about 45 minutes of his time plus
two and a half hours of rate-limited waiting
([Publishing 0.1.0](milestone-2-packaging/crate-publish.md)).

⚠️ Andreas: publishing to the AUR and a Homebrew tap needs his
accounts.

## Design notes (apply to all stories)

* `cargo-dist` builds the release artifacts; `cargo-zigbuild` handles
  cross compilation. `cross` is treated as stale — its last release
  was 2023-02 — so it is not used.
* Targets: Linux x86_64 and aarch64, both glibc and static musl; macOS
  aarch64. This matches the platform table in `docs/architecture.md`
  ("First-class, tested in CI").
* Every artifact ships with a checksum.

## Stories

Bugs, fixed before publishing (Andreas, 2026-10-17: bugs are fixed
before the release; moved from the backlog):

* [x] [Test binaries that crash](milestone-2-packaging/test-crashes.md) — 5 pts
* [x] [Symbols in a results list use the right project](milestone-2-packaging/results-root.md) — 2 pts
* [x] [Two layout properties that give up at high case counts](milestone-2-packaging/property-rejects.md) — 2 pts
* [x] [`g d` asks again once the index is built](milestone-2-packaging/reask-not-made.md) — 3 pts (from code 2's demo, reproduced 2026-10-18)

Packaging (the rename first, before anything is published; ⚠️ the
name waits for Andreas):

* [ ] [The project's new name](milestone-2-packaging/rename.md) — 3 pts
* [x] [The version on the command line](milestone-2-packaging/version-flag.md) — 1 pt (Andreas, 2026-10-18)
* [ ] [Publishable workspace](milestone-2-packaging/publishable-workspace.md) — 5 pts
* [ ] [Publishing 0.1.0](milestone-2-packaging/crate-publish.md) — 3 pts
* [ ] [Release builds](milestone-2-packaging/release-builds.md) — 5 pts
* [ ] [Packages](milestone-2-packaging/packages.md) — 5 pts
* [ ] [Manual page and completions](milestone-2-packaging/man-and-completions.md) — 3 pts

The crate stories come first: they depend on nothing else in the
milestone, the source-based AUR package builds from the published
crate, and Andreas wants `cargo install codeless` before the rest
(HANDOFF, 2026-10-12). The old single story "Publishing the crate"
(3 pts) was rewritten on 2026-10-13 against the workspace as built
and split in two, since the internal crates must be published too.

Total: 37 pts
