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

## Adjusted (2026-12-07, against the code)

* **What exists now.** As on 2026-10-28, checked again:
  `crates/codeless-tui/src/motion.rs` (`enum Target` has no `Hunk`
  yet; `outline_target` steps through the outline the client holds,
  `view.toc.step(line, count)`, when the target is `heading` and
  `view.active().source`); `toc::refresh` asks `doc.outline` for every
  document the view shows; `target=result` is the precedent for a
  target that is an error at the ends (1002 `view.no_result`).
  `commands/doc.rs`: `doc.outline` answers `has_no_outline` kinds with
  no headings, a `source` document through `definitions_as_headings`,
  anything else by parsing its text as markdown. diff-document puts
  `Diff` in `has_no_outline`; this story replaces that with the hunks.
* **What the 2026-10-28 section got wrong or left open.**
  * *"`outline_target` once its `source` condition also admits a
    diff document; `view.rs` (a `diff` flag beside `source`)".* Right,
    and only that: `view.source` must not include `diff`, since it
    also turns on the line-number gutter, which would number the
    diff's own lines (diff-document's Adjusted). The flag `diff` is
    set where `source` is (`view.rs` about line 165), and
    `outline_target` admits `source || diff`.
  * *`git.show`'s document is a diff of many files* (diff-document,
    2026-12-07). One level for everything would list `@@` lines of
    different files with nothing to tell them apart. Recommended,
    without a contract change: in a diff of more than one file, each
    file's `diff --git` line is a level-1 heading whose text is the
    file's path (the new one for a rename) and its hunks are level 2;
    in a diff of one file (every `git.diff`) the hunks are level 1, as
    the criteria say. `target=hunk` steps over the `@@` lines only,
    across files; `target=heading` steps over both levels, as it does
    in markdown.
  * *The hunk header's text reaches the terminal.* The text after the
    second `@@` is a line of the file (git's function context), and
    the contents pane draws each heading's text. The pane sanitises
    what it draws (`crates/codeless-tui/src/pane_rows.rs`), so nothing
    is new in the mechanism, but git's output now reaches the terminal
    by a second path, which by the guide's trigger, as the 2026-10-28
    notes applied it to changed-files, is reason to split roles. A
    criterion is added for it.
  * *Tests "with a diff document the test builds through
    `codeless_git` directly".* The tui does not depend on
    `codeless-git` (not even for tests). The tui's tests build a
    fixture repository with `git_support::Repo` (included with
    `#[path]`, as `crates/codeless-tui/tests/git_blame.rs` does) and
    run `git.diff --wait`.
  * The `slug` of a hunk heading: the `@@` line made a slug as a
    markdown heading's is (`codeless_markdown`'s slugger), unique by
    the same `-1`, `-2` suffixes `definitions_as_headings` uses.
    `kind` is absent.
* **Files touched now:** `crates/codeless-tui/src/motion.rs`
  (`Target::Hunk`, its errors), `view.rs` (the `diff` flag),
  `crates/codeless-core/src/commands/doc.rs` (`doc.outline` of a
  `diff` document; `Diff` out of `has_no_outline`), possibly
  `crates/codeless-git/src/diff.rs` (the headings from the parsed
  sections, if the builder keeps them; otherwise from the blocks'
  classes); tests `crates/codeless-core/tests/git_diff_outline.rs`
  (new), `crates/codeless-tui/tests/hunk_motion.rs` (new),
  `crates/codeless/tests/git_diff.rs` (the `ctl` line);
  `docs/commands.md` regenerated (the `view.goto` and `doc.outline`
  descriptions).
* **Split roles: yes** (2026-12-07; was none): the hunk header's
  context, a line of the file, is drawn in the contents pane. Opus
  writes the tests, the orchestrator checks them red, sonnet
  implements.
* **Points 3**, unchanged (the levels for many files and the escape
  test are small).
* **Model:** sonnet (implementation), opus (tests).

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
- [ ] A hunk whose header's context (after the second `@@`) holds a
      raw ESC byte is listed in the contents pane with `^[`, never the
      byte, in `view.render` (added 2026-12-07).
- [ ] `doc.outline` of the `diff` document `git.show` makes of a commit
      that changes two files lists each file as a level-1 heading
      (its path) with its hunks as level-2 headings under it;
      `target=hunk` steps from the last hunk of the first file to the
      first hunk of the second (added 2026-12-07).
- [ ] `codeless ctl view.goto target=hunk direction=next` against a
      running session with a diff open moves the reported cursor
      position to the next hunk's `@@` line, exercised through the
      command line.

## Execution notes

* **Crates:** codeless-tui, codeless-core.
* **Commands:** `view.goto` (the `hunk` target); `doc.outline` for a
  diff document.
* **Depends on:** diff-document.
* **Model:** sonnet; split roles, opus writes the tests (2026-12-07).
