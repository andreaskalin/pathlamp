# Acknowledgements

As a maintainer
I want `codeless --acknowledgements` to list every embedded syntax,
grammar and dependency licence
so that codeless stays compliant with the licences of everything it
bundles, not just the licences of its direct Rust dependencies.

## Refinement

* Adds an `--acknowledgements` flag to the `codeless` binary that
  prints licence text and attribution for every bundled component,
  generated from the dependency and asset manifests, not maintained as
  separate prose — the same "documentation is generated where it can
  be" stance the man page follows.
* Exists specifically because of the licence findings in
  `docs/research/code-intelligence.md` (section 9): `two-face` and
  bat's bundled syntaxes carry per-file licences, and comrak is
  BSD-2-Clause and requires attribution. The research states that
  shipping `two-face` obliges codeless to "ship an
  `--acknowledgements` output" — this story is that obligation.
* Content includes, at minimum: comrak's BSD-2-Clause notice, the
  licence set behind every bundled syntax/grammar shipped with
  `codeless-highlight`, and every entry already in `THIRD-PARTY.md`
  (the per-dependency file the `licence-policy` story establishes,
  which the Definition of Done requires every new dependency to
  update). This story generates its output from that same file, so
  the two cannot drift apart.
* Code ported from markless keeps its own copyright notice in
  `THIRD-PARTY.md` and in a comment at the top of the ported function,
  per `docs/architecture.md`'s stack notes; the acknowledgements
  output includes that notice too.
* A CI check (a generation-drift check, the same pattern as the man
  page and command reference) fails the build if a new dependency is
  added without a corresponding acknowledgements entry.
* Out of scope: acknowledging language servers or external tools
  invoked as subprocesses (git, ctags) — those are never bundled or
  redistributed, so they carry no attribution obligation here.

## Acceptance criteria

- [ ] `codeless --acknowledgements` run from the command line includes
      comrak's BSD-2-Clause notice.
- [ ] The output includes a licence entry for every bundled syntax
      shipped via `two-face`, with no syntax silently omitted.
- [ ] The output includes the markless-derived copyright notice for
      any ported code present in `THIRD-PARTY.md` at generation time.
- [ ] Adding a new dependency with a licence not already covered and
      running the acknowledgements-generation check in CI fails until
      the dependency has a corresponding entry.
- [ ] `codeless --acknowledgements` exits 0 and produces non-empty
      output with no file argument and stdout not a tty, consistent
      with other informational flags.

## Execution notes

* **Crates:** codeless.
* **Commands:** none (CLI flag).
* **Depends on:** none.
* **Model:** haiku.
