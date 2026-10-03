# Profile data and loader

As a maintainer
I want the vi, emacs and less profiles and the base layer to be TOML
data embedded in the binary, parsed by one loader
so that profiles are data as the architecture says, the placeholder
in `codeless-core` can go, and the lint sees exactly what ships.

## Refinement

* Decision P9 (`docs/decisions.md`): profiles are TOML files in
  `crates/codeless-keymap/profiles/` (`base.toml`, `vi.toml`,
  `emacs.toml`, `less.toml`), embedded with `include_str!` and parsed
  in `codeless-keymap`. The crate stays pure: the loader takes a
  `&str`. `codeless-config` does not exist before core 3 and is not
  used.
* The file format is one table per context, each entry a key sequence
  and a command string, in the notation of `docs/command-signatures.md`.
  This story fixes the schema and documents it in the file header of
  `base.toml`; the stories that follow only add rows. Adding `toml`
  (and anything it pulls in) to `codeless-keymap` is recorded in
  `THIRD-PARTY.md`, and `cargo deny check` passes.
* The loader returns the raw entries in file order, as well as the
  built `Layer`. A `Layer` is a map and drops a duplicate silently;
  the lint (`keymap-lint`) needs the raw list to report duplicates.
  A duplicate sequence in one file is an error of the loader's
  raw-entry report, not of loading.
* Decision P10: a binding may end in the pseudo-key `<char>`, which
  matches any printable key typed at that position; `{char}` in the
  command is replaced by that key (`m <char>` → `mark.set
  name={char}`). The resolver and `keys.feed` support it, and
  `keys.effective` shows the binding with `<char>` as written. A
  specific binding wins over `<char>` at the same position.
* The profile names, the default profile (`vi`) and the base layer
  come from the loader. `crates/codeless-core/src/placeholder_keymap.rs`
  is deleted, along with its mention in `crates/codeless-core/src/lib.rs`
  and `commands/keys.rs`, which now read the loader.
* This story ships `base.toml` and the three profile files with the
  **same bindings as the placeholder**, so that nothing changes for
  the user yet; the following stories replace their contents.
* The phase-1 tests that relied on placeholder keys are migrated, not
  weakened: `crates/codeless-core/tests/{keys,feed}.rs`,
  `crates/codeless-tui/tests/{cursor,motions}.rs` and the viewer and
  ptytest tests that press placeholder emacs keys (`n`, `p`, `r`,
  `alt-n`, `ctrl-s`). The `emacs-profile` story later changes those
  keys; whoever changes a key updates the tests that use it in the same
  change. `ctrl-z` and `ctrl-l` stay bound in every profile
  (`term.suspend`, `view.redraw`), as `tests/keys.rs` asserts.

## Acceptance criteria

- [ ] `codeless run keys.profile name=vi`, `emacs` and `less` still
      load, and `codeless run keys.effective context=document` shows
      `base` and `profile:<name>` origins as before.
- [ ] `crates/codeless-core/src/placeholder_keymap.rs` no longer
      exists, and `grep -r placeholder_keymap crates` finds nothing.
- [ ] A property test: for any generated list of bindings, writing it
      as TOML and loading it yields the same `Layer`, and the raw
      entries come back in file order.
- [ ] A TOML file with the same sequence twice in one context loads,
      and the raw entries contain both rows.
- [ ] A malformed key, an unknown context or an empty sequence is an
      error naming the file, context and row; it is never skipped for
      a shipped file (a build-time test loads every embedded file).
- [ ] `keys.feed keys="m a"` against a test profile with `m <char>` →
      `mark.set name={char}` dispatches `mark.set name="a"`; with a
      more specific binding `m x` also present, `m x` dispatches that
      one.
- [ ] All phase-1 tests pass after migration, with no test deleted
      and none loosened.
- [ ] `THIRD-PARTY.md` lists the new dependency and `cargo deny check`
      passes.

## Execution notes

* **Crates:** codeless-keymap (loader, `<char>`, `profiles/*.toml`),
  codeless-core (use the loader; delete the placeholder),
  codeless-tui and codeless (test migration only).
* **Commands:** none new; `keys.profile`, `keys.effective` and
  `keys.feed` read the loader.
* **Depends on:** keys/milestone-1.
* **Model:** sonnet.
