# Formatting in the core is tested where mutants survive

As a developer
I want code 6's code in `pathlamp-core` and `pathlamp-layout` tested
where mutation testing found it untested
so that a broken outline cache or job hold cannot pass the suite.

## Refinement

* **Found by code 6's milestone-end mutants run** (2026-12-16, on
  `main` a293fa45): `pathlamp-layout` 1 missed of 60, `pathlamp-core`
  14 missed of 114 (`pathlamp-config`'s two mutants do not build).
* **Where:** `pathlamp-layout` `format.rs` `spaced` (`>` → `>=`);
  `pathlamp-core` `data_outline.rs` `DataOutlines::known` (both `&&`),
  `close` (returns `None` or `Some(0)`), `hold` (does nothing);
  `format.rs` `Formats::of` (`>` → `>=`, the threshold), `Formats::hold`,
  `is_data` (always true; `&&` → `||`), `plan_of` (`+` → `*`);
  `session.rs` `hold_formatting`, `hold_outlining` (do nothing);
  `commands/doc.rs` `outline_depth` (always 1), `data_anchors`
  (`len() <= INLINE_BYTES` guard always true). The `hold` mutants say
  no test shows a job's result is kept while a newer one runs, or
  dropped when the document closes.
* **Rule:** tests through dispatch or the public API, asserting what a
  reader or script notices; a test failing on today's code is a bug:
  stop and report it.

## Acceptance criteria

- [ ] Each survivor is killed by a test or shown equivalent (reason
      here); the orchestrator reruns `cargo mutants --iterate` on the
      two crates.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-layout (tests). No behaviour:
  one agent. **Points:** 3. **Model:** sonnet.
