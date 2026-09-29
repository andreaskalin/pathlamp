# Licence policy enforced

As a maintainer
I want the dependency licence allow-list enforced by `cargo xtask ci`
so that a GPL or otherwise incompatible dependency cannot land by
accident, in this crate or any later track's.

## Refinement

* `deny.toml` at the workspace root with an allow-list: MIT,
  Apache-2.0, BSD-2-Clause, BSD-3-Clause, Unlicense, ISC, Zlib,
  Unicode, CC0-1.0, 0BSD. This matches the licences already recorded
  in `docs/architecture.md`'s Stack table and
  `docs/research/code-intelligence.md`, section 9.
* MPL-2.0 is not on the default allow-list. Section 9 of that research
  file flags several attractive later dependencies (tree-house,
  syntastica, nucleo, Helix's `languages.toml`) as MPL-2.0; the policy
  allows them only as explicit per-crate exceptions in `deny.toml`,
  listed by name. There are none at the start of this project.
* `THIRD-PARTY.md`, generated or hand-updated per dependency, with one
  line per crate: name, version, licence. A section for code ported
  from other projects, starting with a placeholder for markless
  (MIT), per `docs/architecture.md`'s closing note on ported code.
* `cargo xtask deny` (from `xtask-ci`) runs `cargo deny check` and
  fails the build on a disallowed licence, an unmaintained advisory,
  or a duplicate major version, per `cargo-deny`'s default check set.
* A fixture: a scratch `Cargo.toml` naming a known GPL-licensed crate
  (for example a crate with only a GPL-2.0/3.0 licence on crates.io),
  used only by this story's own test harness, never added to the real
  workspace dependency graph.
* Out of scope: auditing every dependency the whole project will ever
  use; this story only builds and proves the gate.

## Acceptance criteria

- [x] `cargo deny check` passes against the milestone-0 workspace as
      it stands after `workspace-scaffold`.
- [x] `cargo xtask deny` (and therefore `cargo xtask ci`) fails with a
      message naming the crate and its licence when the GPL fixture
      manifest is checked.
- [x] `cargo deny check` fails when a crate whose only listed licence
      is MPL-2.0 is added, unless it is named in an explicit exception
      list in `deny.toml`.
- [x] `THIRD-PARTY.md` lists every direct and transitive dependency of
      the milestone-0 workspace, verified by a test that diffs the
      file's crate names against `cargo metadata` output.
- [x] Removing a dependency from `THIRD-PARTY.md` while it is still in
      `Cargo.lock` fails a dedicated `cargo xtask` check (the file must
      stay complete, not merely present).

## Execution notes

* **Crates:** xtask.
* **Commands:** none.
* **Depends on:** xtask-ci.
* **Model:** sonnet.
