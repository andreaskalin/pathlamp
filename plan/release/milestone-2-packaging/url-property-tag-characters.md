# The URL property knows tag characters are refused

As a maintainer
I want the external-URL property test to agree with the sanitiser
so that it never fails at random.

## Refinement

* **Found 2026-12-14** in GitHub run 49359144239 (job
  `linux-no-tree-sitter`): `nothing_unsafe_is_ever_usable_or_shown`
  (`crates/pathlamp-tui/src/external.rs`, line 327) failed with the
  minimal input `['\u{e0000}']`. `vet` refuses tag characters
  (U+E0000–U+E007F, release 2's hidden-tag-characters), but the test's
  own `unsafe_char` (line 286) lists only controls and bidi characters,
  so a generated tag character fails the property. The product is
  right; the test's oracle is stale. It fails only when `any::<char>()`
  lands in that range: rarely, at random.
* The fix: `unsafe_char` counts tag characters as unsafe (or calls the
  sanitiser's own predicate, if it is public), and the property's
  `select` list gains one tag character so the case is always tried.

## Acceptance criteria

- [ ] The property passes with the minimal input above as a fixed case
      (a unit test or a proptest regression entry).
- [ ] `cargo xtask ci` passes.

## Execution notes

* **Crates:** pathlamp-tui.
* **Points:** 1.
* **Model:** haiku.
