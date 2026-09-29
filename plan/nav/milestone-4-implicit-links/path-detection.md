# Paths in prose

As a reviewer of agent-written code
I want a file name mentioned in prose to become a link automatically
so that I can jump to it the way I would in an agent's own output.

## Refinement

* Candidates are scanned from the document model's `text` and `code`
  spans (inline code), not from the raw source string, so detection
  reuses the parse already done by the markdown or source track
  (`docs/research/code-intelligence.md`, section 6).
* Surrounding punctuation, brackets and backticks are stripped before
  matching: `(docs/architecture.md),` and `` `README.md` `` both
  strip to their bare path.
* A candidate is a path-like token: it contains a `/`, or ends in a
  recognised extension. Whether it also carries a line or column
  suffix is handled in full by the `line-suffixes` story; this story
  only needs to recognise that a suffix *may* follow and pass the
  whole token through.
* A candidate becomes a link, of kind `implicit-path`
  (`docs/architecture.md`'s `Link.kind` already lists this variant),
  only once it resolves with `exists = true` via `fs.resolve` from
  milestone 2 — "only verified implicit links", no guessing.
* Verification can be switched off, via config, for slow filesystems.
  Since the design stance is "only verified" links, turning
  verification off does not relax that rule: it suppresses
  `implicit-path` detection entirely rather than producing unverified
  links.
* Out of scope: `implicit-symbol` links (identifying code symbols in
  prose or comments) — that is a code-intelligence track concern, not
  this one.

## Acceptance criteria

- [ ] A paragraph mentioning `docs/architecture.md` (a file that
      exists) produces a link of kind `implicit-path` targeting it,
      reported by `doc.links`.
- [ ] A paragraph mentioning `docs/nonexistent.md` (no such file)
      produces no link for that mention.
- [ ] A mention wrapped in parentheses with a trailing comma,
      `(docs/architecture.md),`, is detected with the punctuation
      stripped from the link target.
- [ ] A mention inside inline code, `` `command-api.md` ``, is
      detected as a candidate from the code span.
- [ ] With verification disabled by config, `doc.links` on the same
      document produces no `implicit-path` links.
- [ ] `codeless run doc.links path=notes.md | jq -r '.links[] |
      select(.kind == "implicit-path") | .target'` lists the detected
      targets, matching the milestone demo.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** doc.links (through a registered link provider; the
  handler is not edited).
* **Depends on:** nav/milestone-2 (resolve).
* **Model:** sonnet.
