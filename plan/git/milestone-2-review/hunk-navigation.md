# Moving between hunks

As a reviewer of agent-written code
I want to jump straight from one changed hunk to the next
so that I do not have to scroll past unchanged context to find what
matters in a long diff.

## Refinement

* Uses `view.goto target=hunk direction=next|prev`, the same command
  that moves between headings, links and search results
  (`docs/command-api.md`, "Moving between things"). It operates on the
  current document when it is of kind `diff`. No new command name is
  introduced.
* A hunk, for this purpose, is one block of the `diff` document from
  the diff-document story. "Next" moves to the start of the next
  block in source order; "prev" to the start of the previous one.
* At the last hunk, `direction=next` leaves the position unchanged
  and returns error code 1002 (nothing to do), the same convention
  `nav.back` uses when history is empty — not a wraparound and not a
  crash.
* Calling `view.goto target=hunk` on a document that is not a `diff`
  document returns error code 1003 (not permitted), since there are
  no hunks to jump between.
* Out of scope: any key binding — this story proves the command
  works through the dispatcher; binding it to a key is a tui-track
  concern.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.** `view.goto` is the tui's
  (`crates/codeless-tui/src/motion.rs`: `enum Target`, the handler
  registered with `register_with_context` on `ViewState`); heading
  motion in a source document goes through the outline the client
  holds (`outline_target` → `toc.step(line, count)`, filled by
  `toc::refresh` from `doc.outline`), and in any other document
  through the layout's heading runs (`window.rs::step_starts`,
  `motion.rs::heading_starts`, class prefix `heading.`); `target=
  result` is the precedent for a target that errors at the ends
  (1002 `view.no_result`). The core's `doc.outline`
  (`commands/doc.rs`): `has_no_outline(kind)` gates kinds, and
  `definitions_as_headings` shows how a non-markdown document gives
  headings (`level`, `slug`, `text`, `location`).
* **What the story got wrong or left open.**
  * The crates: not `codeless-git` and `codeless-core` but
    `codeless-tui` (the target) and `codeless-core` (the outline).
  * A hunk is a `diff.hunk` block (the milestone's question 1), not
    a block of its own kind. The step: `doc.outline` of a `diff`
    document lists its hunks as level-1 headings whose text is the
    `@@` line (question 3), so the contents pane lists them and
    `target=heading` already steps between them through
    `outline_target` once its `source` condition also admits a diff
    document; `target=hunk` is that step with its own errors: 1002
    `view.no_hunk` at the ends and in a document that is not a diff
    (the story said 1003 there). `count` works as for headings.
  * "Lands on the third hunk's block id": `view.goto` returns the top
    layout line and its source line, not a block id; the criterion
    compares source lines with the hunk lines the fixture knows.
  * A diff document of one notice line (`no changes`) has no hunks:
    1002.
* **Files touched:** `crates/codeless-tui/src/motion.rs`,
  `crates/codeless-tui/src/view.rs` (a `diff` flag beside `source`),
  `crates/codeless-core/src/commands/doc.rs` (outline of a diff
  document), tests in `crates/codeless-core/tests/git_diff.rs`
  (outline), `crates/codeless-tui/tests/` (the motion, with a diff
  document the test builds through `codeless_git` directly, no git
  needed), `crates/codeless/tests/git_diff.rs` (the ctl line).
* **Split roles:** none (no sanitising, no source mapping, no main
  loop).
* **Points 2 → 3:** the outline of a diff document joins the story.
* **Model:** sonnet.

## Acceptance criteria

- [ ] `doc.outline` of a `diff` document with three hunks lists three
      level-1 headings whose texts are the `@@` lines and whose
      locations are those lines; the contents pane shows them.
- [ ] On a fixture `diff` document with three hunks, starting at the
      first hunk, `view.goto target=hunk direction=next` twice reports
      the third hunk's `@@` line as the source line; `count=2` does it
      in one call; `target=heading` steps the same way.
- [ ] From the last hunk, `view.goto target=hunk direction=next`
      returns error code 1002 `view.no_hunk` and leaves the position at
      the last hunk; from the first hunk, `direction=prev` does the
      same.
- [ ] `view.goto target=hunk` against a current `text` document (not a
      diff), and against a diff document of one notice line, returns
      error code 1002 `view.no_hunk`.
- [ ] `codeless ctl view.goto target=hunk direction=next` against a
      running session with a diff open moves the reported cursor
      position to the next hunk's `@@` line, exercised through the
      command line.

## Execution notes

* **Crates:** codeless-tui, codeless-core.
* **Commands:** `view.goto` (the `hunk` target); `doc.outline` for a
  diff document.
* **Depends on:** diff-document.
* **Model:** sonnet.
