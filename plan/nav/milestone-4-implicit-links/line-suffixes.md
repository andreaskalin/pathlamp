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

## Acceptance criteria

- [ ] `docs/architecture.md:40` is detected as an `implicit-path`
      link with `pos.line = 40`.
- [ ] `docs/architecture.md:40:5` reports `pos = {line: 40, col: 5}`.
- [ ] `docs/architecture.md#L40` reports `pos.line = 40`.
- [ ] `docs/architecture.md (40,5)` reports `pos = {line: 40, col:
      5}`.
- [ ] `docs/architecture.md line 40` reports `pos.line = 40`.
- [ ] `codeless run doc.links path=notes.md | jq -r '.links[] |
      select(.kind == "implicit-path") | .location.pos.line'` shows
      the detected line numbers through the command line.

## Execution notes

* **Crates:** codeless-nav.
* **Commands:** doc.links (through the link provider).
* **Depends on:** path-detection, nav/milestone-2 (resolve).
* **Model:** sonnet.
