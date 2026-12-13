# The window test never counts below line 1

As a maintainer
I want `a_window_of_markdown_moves_as_the_whole_document` to work for a
document of any length
so that editing a document it reads never fails it.

## Refinement

* **Found 2026-12-13** verifying panic-message-sanitised: five lines
  added to `docs/architecture.md`, which the test walks, made its
  `step_by` reach `lines + 2`, where `lines + 1 - line`
  (`crates/pathlamp-tui/src/window.rs`, the steps of the test) underflows
  ("attempt to subtract with overflow"). A latent test bug; the program
  is not involved.
* Fix: `(lines + 1).saturating_sub(line).max(1)`, the reversed line
  clamped to the document. Test-only; no `red:` commit (the failing
  case is the document's length, shown by the verification).

## Acceptance criteria

- [x] The test passes with `docs/architecture.md` at any length (it
      failed with the panic story's five lines, passes after the fix).

## Execution notes

* **Crates:** pathlamp-tui (test).
* **Points:** 1.
* **Model:** opus (the orchestrator; one line, found during verification).
