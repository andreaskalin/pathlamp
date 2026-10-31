# The generated command reference

As a script author
I want a command reference and a key sheet in `docs/` that are
generated from the program and checked in CI
so that what I read is what `rpc.discover` and `keys.effective`
report today, never a hand-written list that has drifted.

## Refinement

Split from [Scripting guide](scripting-guide.md) on 2026-10-31: the
generator is code in xtask with a CI drift check, and the scripting
guide and the user guide both link to its output, so it comes first.
`docs/command-api.md` ("Self-description") and
`docs/command-signatures.md` already say the reference is generated
from `rpc.discover` and never written by hand; today nothing
generates it.

* **The task** is `cargo xtask docs`, in `xtask/src/docs.rs`, added
  to `CI_ORDER` after `scripts` (both need the binary; reuse
  `scripts::binary`, which takes `--bin` or builds a debug binary).
  Without a flag it writes the files; with `--check` it regenerates
  into memory and fails, with a `diff -u` as `scripts.rs` prints one,
  when a committed file differs. `ci` runs `--check`. The usage line
  in `main.rs` lists it.
* **`docs/commands.md`**, from `codeless run rpc.discover`: a header
  saying it is generated and how (`cargo xtask docs`), the
  `api_version`, then one section per namespace in alphabetical order
  and one entry per command: name, layer, stability, the description,
  a parameter table (name, required, the schema's type in one word or
  `object`/`array of …`; an enum's values; a default where the schema
  has one), and the result's one-line shape. The JSON schemas
  themselves are not reproduced (they are in `rpc.discover`; the
  entry says so once). The rendering is a pure function from the
  discovery JSON to a string, with unit tests on a fixture document
  (`xtask` has `serde_json`), so the markdown shape is tested without
  a binary.
* **Isolation.** The generator runs the binary with an empty
  configuration (`--config` pointing at an empty file in a scratch
  directory, `CODELESS` and `CODELESS_CONFIG` removed), so a user
  command (`user.*`) from the developer's own configuration never
  lands in the reference, and with `env_remove("CODELESS_SOCKET")`
  as `scripts.rs` does.
* **`docs/keys.md`**, from `codeless run keys.effective
  format=markdown context=CTX --keys PROFILE` for every context the
  keymap has (`document`, `toc`, `dir`, `results`, `prompt`, `pick`,
  `hints`, `ask`, `select`, `help`, `cursor`) and every shipped
  profile (vi, emacs, less), same isolation: a header, one section
  per profile, one table per context, exactly the markdown
  `keys.effective` returns. A context whose table is empty for a
  profile is left out. The user guide links to this file; the help
  inside the program (`f1`) shows the same bindings.
* **Determinism.** The output must not depend on the machine: no
  absolute paths, no dates, no socket names. A drift check that
  flaps is a bug of this story.
* **Not in this story:** the man page and completions
  (release 2, man-and-completions; the orchestrator points that story
  at this task so they are generated the same way), the guides' prose,
  any change to what `rpc.discover` returns (a contract).

## Acceptance criteria

- [x] `cargo xtask docs` writes `docs/commands.md` listing every
      command `rpc.discover` reports, each with its layer, stability,
      description and parameters; a test asserts that the set of
      command names in the file equals the set `rpc.discover` returns
      (run through the binary with an empty configuration).
- [x] `cargo xtask docs` writes `docs/keys.md` with one table per
      context and profile, equal to what `keys.effective
      format=markdown` returns for that context and profile (a test
      compares one table).
- [x] `cargo xtask docs --check` exits non-zero with a diff when a
      committed file differs from the regenerated one, and zero when
      none does; it is in `CI_ORDER` (a test as in
      `xtask/src/main.rs`'s tests of the order).
- [x] Neither file contains an absolute path or a `user.` command
      (test), and two runs of the generator give the same bytes.
- [x] The rendering of a fixture discovery document is unit-tested:
      namespace order, a required and an optional parameter, an enum,
      stability and layer shown.

## Execution notes

* **Crates:** xtask (`src/docs.rs`, `src/main.rs`). Files:
  `docs/commands.md`, `docs/keys.md` (generated).
* **Commands:** none new; consumes `rpc.discover` and
  `keys.effective`.
* **Depends on:** none.
* **Model:** sonnet.
* **Points:** 3.
* **Split roles:** no.

## As built

* `xtask/src/docs.rs`: pure `render_commands` and `render_keys`, and
  `generate(bin)`, which runs the binary with an empty configuration
  (`--config` an empty file; `CODELESS`, `CODELESS_CONFIG`,
  `CODELESS_SOCKET` removed): `rpc.discover`, and `keys.effective` for
  11 contexts in each of the three profiles. `cargo xtask docs` writes
  `docs/commands.md` (133 commands) and `docs/keys.md`; `--check`
  compares and prints a `diff -u`. `ci` runs the check after
  `scripts`; a scratch workspace without `docs/` skips it.
  `xtask/src/scripts.rs`'s `binary` and `diff` became `pub(crate)` for
  reuse. man-and-completions is to call `generate`.
* Result fields come out alphabetical (serde_json); `view.goto`'s
  result shows as `object {line, top} or any`.
* Contract: `docs/command-api.md` ("Self-description") names the two
  files and the check (the orchestrator).
* Every branch that changes a command must run `cargo xtask docs` and
  commit the result, or ci fails on drift.
* Verified by the orchestrator: `cargo xtask ci` green (docs check
  included), red 1 of 1.
