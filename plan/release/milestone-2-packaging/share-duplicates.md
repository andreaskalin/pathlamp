# One copy of the run sanitising and of the listing error

As a maintainer
I want code that must stay identical to exist once
so that a fix to sanitising, or to an error code, cannot miss a copy.

## Refinement

* **Found 2026-11-15** by a Codex redundancy review (asked for by
  Andreas; checked by the orchestrator). Cleanup, no behaviour change.
* `codeless-term/src/sgr.rs` `push_run` and `codeless-term/src/frame.rs`
  (the frame's run printing) each replace control characters with
  U+FFFD and add the tilde decoration, in identical code. This is the
  last sanitising step before the terminal (hard rule: file content is
  sanitised before it reaches the terminal). One function in
  codeless-term, called by both.
* `codeless-core/src/commands/dir.rs` and `commands/preview.rs` have
  identical `list_error` functions (`dir.not_found`, `dir.unreadable`).
  One function, shared.
* Not taken: one shared parameter type for `search.*`, `search.tree`
  and `text.search` (the review's third point): the generated
  schemas would change for little gain.
* **Split roles:** the sanitising part is a move with no new
  behaviour; the existing sanitising tests guard it and are not
  changed (the orchestrator checks that no test file changes).
  **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [x] The control-character replacement and the tilde decoration
      exist once in codeless-term; both renderers call it; no test
      file changes and every test passes.
- [x] `list_error` exists once.

## Execution notes

* **Crates:** codeless-term (`sgr.rs`, `frame.rs`), codeless-core
  (`commands/dir.rs`, `commands/preview.rs`).
* `cargo xtask red --allow-none`.

## As built

* `codeless-term`: `sgr::printable_run(text, decoration)`
  (`pub(crate)`, in `sgr.rs`) replaces control characters with U+FFFD
  and adds `~…~` for `Decoration::Tilde`. `sgr::push_run` and
  `Frame::put_run` in `frame.rs` both call it. `frame.rs` no longer
  imports `Decoration`.
* `codeless-core`: `list_error` is `pub(super)` in `commands/dir.rs`;
  `commands/preview.rs` imports it, and its copy and its `std::io`
  import are gone.
* No test file or test module changed; the existing tests pass.
