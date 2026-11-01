# Acknowledgements

As a maintainer
I want `codeless --acknowledgements` to print the licence and
attribution of everything the binary bundles
so that codeless stays compliant with the licences of the crates,
syntaxes, grammars and ported code it ships, not just of its direct
Rust dependencies.

## Refinement

Adjusted on 2026-10-31 against the code. The obligation comes from
`docs/research/code-intelligence.md` (section 9): two-face and bat's
syntaxes carry per-file licences, and comrak is BSD-2-Clause and asks
for its notice in binary distributions. What exists: `THIRD-PARTY.md`
(the crate table, the 59 syntaxes by licence, the tree-sitter
grammars and queries, the five markless functions with their notice)
and `cargo xtask third-party` in `ci`, which fails when the crate
table and `cargo metadata --all-features` differ. two-face 0.4.5's
`two_face::acknowledgement::listing().for_syntaxes()` (not behind a
feature) returns every syntax's name, licence and full licence text
(`License::write_md`). comrak 0.55.0 ships `COPYING`: "Copyright (c)
2017–2025, Comrak contributors", BSD-2-Clause.

* **The flag.** `--acknowledgements` on the `codeless` binary, beside
  `--version`: prints to stdout and exits 0, with no file argument,
  whether or not stdout is a terminal, before any terminal query
  (`crates/codeless/tests/version.rs` is the test pattern). It is
  listed by `--help`. No command is added (open question 2 in the
  milestone file; default: the flag only).
* **What it prints**, in this order:
  1. codeless's own licence (MIT, the `LICENSE` file's text, which
     the binary crate already packages).
  2. The embedded file `crates/codeless/acknowledgements.md`
     (below): the crate table, the notice texts, the grammars and
     queries, the ported markless code with Josh V's notice.
  3. The syntax definitions, from two-face at run time:
     `codeless-highlight` gets a pure function
     `syntax_acknowledgements() -> String` that writes
     `listing().for_syntaxes()` with `write_md` (only
     `codeless-highlight` may depend on two-face), so no syntax can be
     omitted and an upgrade of two-face updates the output by itself.
* **The embedded file is generated**, since `THIRD-PARTY.md` cannot
  be `include_str!`-ed from the binary crate (`cargo publish` ships
  only `crates/codeless/`). `cargo xtask third-party` grows a
  generator: from `THIRD-PARTY.md` and `cargo metadata
  --all-features` it writes `crates/codeless/acknowledgements.md`
  with `THIRD-PARTY.md`'s content followed by a "Notices" section:
  for every dependency whose package ships a licence file
  (`LICENSE*`, `LICENCE*`, `COPYING*`, `NOTICE*` beside its
  `manifest_path`, which is in the cargo registry after `cargo
  fetch`), the file's text, identical texts shown once with the list
  of crates that share them (the Apache-2.0 boilerplate; the MIT
  texts differ by their copyright line). A crate with no licence file
  in its package is listed under its licence name only. comrak's
  `COPYING` arrives this way. The task's check mode (what `ci` runs)
  regenerates into memory and fails with a diff when the committed
  file differs, so a new dependency fails `ci` until both
  `THIRD-PARTY.md` and the generated file are updated. This is open
  question 1 in the milestone file (default: the notice texts
  included); if Andreas chooses the names-only answer, the "Notices"
  section is dropped and the rest of the story stands.
* **Size.** The story measures the generated file and the binary with
  and without it and writes both in "As built"; the file is expected
  under 1 MB. Unicode and whitespace are kept as the licence files
  have them; CRLF is normalised to LF so the output is stable across
  machines.
* **`THIRD-PARTY.md`** gets one sentence saying the embedded copy is
  generated from it and how. `docs/architecture.md`'s stack note
  (ported code keeps its notice in `THIRD-PARTY.md` and in the source)
  stays as it is.
* **Determinism.** Sorted by crate name and version; no absolute
  paths (the registry path is not printed); no dates.
* **Out of scope:** language servers, git, ctags and any program
  codeless starts (never bundled; no attribution owed); the man page
  (release 2); a command.

## Acceptance criteria

- [x] `codeless --acknowledgements` exits 0 with non-empty output on
      stdout, with no file argument and stdout not a terminal, and
      `--help` lists the flag (black-box test, as `version.rs`).
- [x] The output includes comrak's BSD-2-Clause notice ("Comrak
      contributors" and the BSD-2-Clause text) and codeless's own MIT
      text.
- [x] The output includes an entry for every syntax
      `two_face::acknowledgement::listing().for_syntaxes()` reports
      (the test iterates the listing and asserts each name is in the
      output), and `codeless-highlight`'s
      `syntax_acknowledgements()` is unit-tested on its own.
- [x] The output includes the markless notice ("Josh V", MIT) for
      every ported function `THIRD-PARTY.md` lists at generation time
      (the test reads `THIRD-PARTY.md`'s "Ported code" section and
      asserts each function name is in the output).
- [x] `crates/codeless/acknowledgements.md` is generated by `cargo
      xtask third-party` and checked by it in `ci`: a test (in
      `xtask/tests/licences.rs`, against a throwaway workspace as the
      existing tests there) shows the check failing when a
      dependency is added without regenerating, and passing after.
- [x] `cargo xtask publish-check` passes: the packaged binary crate
      contains the generated file and builds from the package.

## Execution notes

* **Crates:** codeless (`src/main.rs`, `acknowledgements.md`,
  `tests/acknowledgements.rs`), codeless-highlight (`src/lib.rs`),
  xtask (`src/licences.rs`, `tests/licences.rs`). `THIRD-PARTY.md`.
* **Commands:** none (a CLI flag).
* **Depends on:** none. Not on the rename (the rename story renames
  the generated file's text with the rest).
* **Model:** sonnet (was haiku; licence facts and the packaging
  constraint need care).
* **Points:** 5 (was 2).
* **Split roles:** no.

## As built

* `codeless --acknowledgements` (a flag, like `--version`; release 3
  question 2) prints the embedded `crates/codeless/acknowledgements.md`
  and then the syntax definitions from
  `codeless_highlight::syntax_acknowledgements()` (two-face's listing,
  every entry). About 561 KB of text; the binary crate now depends on
  `codeless-highlight` (a workspace crate).
* The embedded file is generated by `xtask/src/licences.rs`
  (`generate_acknowledgements`): codeless's LICENSE (the crate has none
  of its own), `THIRD-PARTY.md`, then "Notices": for each non-workspace
  package of `cargo metadata --all-features --locked`, the licence and
  notice files beside its manifest in the local registry (never a
  download), CRLF to LF, trailing spaces trimmed, identical texts once
  under the sorted list of crates sharing them (145 blocks). The
  `third-party` task checks the committed file; `XTASK_BLESS=1 cargo
  xtask third-party` regenerates it.
* Nine packages ship no licence file. Four tree-sitter grammars (cpp,
  java, toml-ng, typescript) declare MIT, so their copyright lines were
  missing: the orchestrator took their LICENSE files from each
  repository's release tag into `THIRD-PARTY.md` ("Notices of the
  grammar crates that ship no licence file"). ec4rs and yaml-rust2 are
  Apache-2.0 (whose text is in the notices) with no NOTICE file; r-efi
  and the winapi `*-gnu` stubs are taken under MIT or Apache-2.0.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1,
  the docs and third-party drift checks on the final main.
