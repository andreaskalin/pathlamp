# Milestone 2 — Packaging

Goal: install codeless with one command on the owner's actual
platforms — Ubuntu, Arch and macOS — and let it be dropped onto a
fresh remote host as a single static binary with no dependencies to
install first.

Phase: 4
Depends on: release/milestone-1.

Demo: `cargo install codeless`; an Arch package; a Debian package; a
static binary copied to a fresh remote host runs.

⚠️ Andreas: the crate name `codeless` was unregistered on crates.io on
2026-09-27. Reserving it needs his crates.io account.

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

* [ ] [Release builds](milestone-2-packaging/release-builds.md) — 5 pts
* [ ] [Packages](milestone-2-packaging/packages.md) — 5 pts
* [ ] [Manual page and completions](milestone-2-packaging/man-and-completions.md) — 3 pts
* [ ] [Publishing the crate](milestone-2-packaging/crate-publish.md) — 3 pts

Total: 16 pts
