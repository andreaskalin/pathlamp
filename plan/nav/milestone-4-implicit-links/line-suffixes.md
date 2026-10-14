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

- [ ] `docs/architecture.md:40` in a paragraph is detected as an
      `implicit-path` link with target `docs/architecture.md:40`;
      `fs.resolve target=docs/architecture.md:40 from=notes.md`
      reports `pos.line = 40`, and `nav.follow` on the link lands at
      line 40, column 1.
- [ ] `docs/architecture.md:40:5` gives the target
      `docs/architecture.md:40:5`; `nav.follow` lands at line 40,
      column 5 (the location's `pos`).
- [ ] `docs/architecture.md#L40` gives the target
      `docs/architecture.md:40`.
- [ ] `docs/architecture.md (40,5)` and `docs/architecture.md (40, 5)`
      give the target `docs/architecture.md:40:5`, and the link's
      `source` covers the parentheses.
- [ ] `docs/architecture.md line 40` gives the target
      `docs/architecture.md:40`, and the link's `source` covers
      ` line 40`.
- [ ] `docs/nonexistent.md:40` produces no link; `docs/architecture.md:`
      and `docs/architecture.md:x` give the target
      `docs/architecture.md` with no line.
- [ ] `codeless run doc.links path=notes.md | jq -r '.links[] |
      select(.kind == "implicit-path") | .target'` shows the targets
      with their lines through the command line, and `codeless run
      fs.resolve target=<one of them> from=notes.md | jq .pos.line`
      the line.

## Execution notes

* **Crates:** codeless-nav (`implicit.rs`).
* **Commands:** doc.links (the targets), nav.follow (lands on the
  line; unchanged).
* **Depends on:** path-detection, nav/milestone-2 (resolve).
* **Model:** sonnet.
* **Points:** 3.
