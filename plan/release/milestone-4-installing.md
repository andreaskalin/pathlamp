# Milestone 4 — Installing without cargo

Goal: install pathlamp on Ubuntu, Arch and macOS with the system's own
package manager, and drop it onto a fresh remote host as one static
binary.

Phase: 9 (0.7: Andreas, 2026-12-31, P136; in 0.3 before that)
Depends on: release/milestone-2 (0.2.0 is on crates.io).

Demo: an Arch package; a Debian package; a static binary copied to a
fresh remote host runs.

⚠️ Andreas: publishing to the AUR and a Homebrew tap needs his
accounts. He has put these stories off ("later").

Split from milestone 2 and milestone 3 on 2026-12-26, when 0.2 was
closed: 0.2.0 was published with `cargo install` only.

## Stories

* [ ] [Release builds](milestone-4-installing/release-builds.md) — 5 pts (adjusted 2026-11-01: `cargo xtask release` over `cargo-zigbuild`, ten artifacts, no `cargo-dist`)
* [ ] [Release pipeline](milestone-4-installing/release-pipeline.md) — 4 pts (split from release builds, 2026-11-01)
* [ ] [Packages](milestone-4-installing/packages.md) — 5 pts
* [ ] [The user guide's install section](milestone-4-installing/user-guide-install.md) — 2 pts (waits for release 2)

Total: 16 pts
