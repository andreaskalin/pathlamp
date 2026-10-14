# Line and column suffixes

As a reviewer of agent-written code
I want `path:line` and similar references to jump straight to that
line
so that a stack trace or an agent's file reference lands exactly
where it means to.

## Refinement

* Suffix forms recognised, directly following a verified path
  candidate from `path-detection`: `path:line`, `path:line:col`,
  `path#L10`, `path (10,5)`, and the textual form `path line N`,
  following the forms VS Code's terminal link parser recognises
  (`docs/research/code-intelligence.md`, section 6).
* The base path is verified first (`path-detection`'s job); a suffix
  is only trusted once the base path resolves, so a suffix never
  causes a link to appear for a path that does not exist.
* Suffix parsing reuses the grammar `fs.resolve` already defines for
  explicit link targets (milestone 2's `resolve` story), applied here
  to implicit candidates instead of explicit ones, so explicit and
  implicit links share one line-suffix grammar.
* A line number beyond the file's actual length is kept as detected;
  it is not rejected at detection time. Clamping it to the file's
  length is a concern of whatever command actually navigates there,
  not of detection.

## Adjusted 2026-10-14

Against the code as built (orchestrator):

* **What exists and is reused.** `codeless_fs::resolve` splits
  `#L<n>`, `:<line>` and `:<line>:<col>` off a target
  (`split_suffix`, `LinePos`), and `nav.follow` turns the `pos` it
  gives into the location (`commands/nav.rs::follow`, through
  `position`). So the whole of `path:line`, `path:line:col` and
  `path#L10` is there once a candidate's text reaches `fs.resolve`
  unchanged: path-detection's scan already keeps a `:12:5` on the
  token, and its verification resolves the path without the suffix.
  The convention that a target carries its position as
  `path:line:col` is the one the `results` documents use
  (`commands/sym.rs::entries`, `search.filter_lines`) and the command
  line (`crates/codeless/src/opening.rs`, `FILE:LINE[:COL]`).
* **What the story got wrong.** A `Link` has no `pos`, and `doc.links`
  reports `id`, `kind`, `target`, `title`, `source`, `broken?`: the
  criteria that read `pos.line` or `.location.pos.line` off a link
  cannot be met and are rewritten. The line lives in the **target**,
  in `fs.resolve`'s grammar: whatever form was written, the target is
  `<path>:<line>` or `<path>:<line>:<col>`, so `fs.resolve` of the
  target gives `pos`, and `nav.follow` lands there. `#L40` is also
  understood by `fs.resolve` but is normalised too, so that one
  target form stands for one place. "Clamping is the navigating
  command's concern" does not describe `nav.follow`: a line past the
  end is `-32602 nav.invalid_position` there today, as for
  `nav.goto`. That stays as it is (decision for Andreas: a clamp to
  the last line, for a transcript that outlived its file, would be a
  change to `nav.follow` and `nav.goto` alike, not to this story).
* **Where the work goes.** All of it in the pure scan of
  path-detection (`crates/codeless-nav/src/implicit.rs`): a
  candidate's suffix is parsed from its token (`:line`, `:line:col`,
  `#L<n>`, the trailing punctuation stripped first, so
  `docs/a.md:40,` and `docs/a.md:40:` give line 40) and, when the
  token has none, from the text that follows it in the same span:
  ` (line,col)` with optional spaces inside the parentheses, and
  ` line N`. Nothing else: not `, line N`, not `on line N`, not
  `[line, col]`. The suffix's characters belong to the link's
  `source` (the span is cut after them), and the target is written
  from the path and the parsed numbers. The verification of
  path-detection resolves the path alone; the suffix never makes a
  link appear or disappear. A column without a line is not a form.
  Nothing in `codeless-core` changes beyond what path-detection
  builds; `fs.resolve` is not changed.
* **Not this story**: a line past the end of the file (unchanged in
  `nav.follow`); marking the column in the view (backlog, "The column
  of `FILE:LINE:COL`"); forms with a file name that has spaces.

## Acceptance criteria

- [x] `docs/architecture.md:40` in a paragraph is detected as an
      `implicit-path` link with target `docs/architecture.md:40`;
      `fs.resolve target=docs/architecture.md:40 from=notes.md`
      reports `pos.line = 40`, and `nav.follow` on the link lands at
      line 40, column 1.
- [x] `docs/architecture.md:40:5` gives the target
      `docs/architecture.md:40:5`; `nav.follow` lands at line 40,
      column 5 (the location's `pos`).
- [x] `docs/architecture.md#L40` gives the target
      `docs/architecture.md:40`.
- [x] `docs/architecture.md (40,5)` and `docs/architecture.md (40, 5)`
      give the target `docs/architecture.md:40:5`, and the link's
      `source` covers the parentheses.
- [x] `docs/architecture.md line 40` gives the target
      `docs/architecture.md:40`, and the link's `source` covers
      ` line 40`.
- [x] `docs/nonexistent.md:40` produces no link; `docs/architecture.md:`
      and `docs/architecture.md:x` give the target
      `docs/architecture.md` with no line.
- [x] `codeless run doc.links path=notes.md | jq -r '.links[] |
      select(.kind == "implicit-path") | .target'` shows the targets
      with their lines through the command line, and `codeless run
      fs.resolve target=<one of them> from=notes.md | jq .pos.line`
      the line.

## As built

* **Tests.** The scan and the weave: `crates/codeless-nav/tests/implicit.rs`
  (one test per form, `other_wordings_are_not_suffixes`, the colon
  without a number, inline code, a suffix woven into the link's span,
  and the property `every_written_form_of_a_position_gives_one_target`:
  any line and column in any of the six forms, with any leading and
  trailing punctuation, give one candidate with the one target form
  and a source that ends in the suffix as written). Criteria 1 to 6
  through dispatch: `crates/codeless-core/tests/links_implicit.rs`
  (`every_suffix_form_gives_one_target_and_following_lands_on_the_position`,
  the missing file, the colon without a number, and a line past the end
  staying an error on `nav.follow`); criterion 7 through
  `codeless run`: `crates/codeless/tests/run.rs::line_suffixes_through_run_give_targets_with_lines_that_resolve`.
* **Only `codeless-nav` changed**, in `implicit.rs`; `Candidate.path`
  is now the target (`path:line[:col]`), and the verification in
  `codeless-core` is unchanged: `fs.resolve` strips the suffix itself.
  The existing test `a_line_suffix_is_passed_through_with_the_token`
  changed its expectation for `#L9` (now `src/b.rs:9`) and its name.
* **A `:` that no number follows ends the path** (`path.md:x`,
  `path.rs:fn_name`): the candidate is the part before the first `:`,
  when that is a candidate itself. Not in the story's list beyond the
  `:x` case; it is the same rule.
* **Spelled forms need spaces, not line breaks:** ` (l,c)` and ` line N`
  are read only across spaces in the same `text` span, so a suffix
  never reaches into the next line of a paragraph.
* **In inline code** only the colon and `#L` forms exist (a code span
  with white space is never a candidate).

## Execution notes

* **Crates:** codeless-nav (`implicit.rs`).
* **Commands:** doc.links (the targets), nav.follow (lands on the
  line; unchanged).
* **Depends on:** path-detection, nav/milestone-2 (resolve).
* **Model:** sonnet.
* **Points:** 3.
* **Orchestrator, after mutants (2026-10-14):** a path followed by
  more than two numbers (`docs/a.md:1:2:3`) is the path with no
  position; it was `docs/a.md:1` as the path, which never exists, so
  nothing was linked. A signed number (`:+5`) is no line (pinned:
  Rust's `parse` takes a sign).
