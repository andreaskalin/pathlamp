# Using codegraph

As a reader
I want codeless to use a `.codegraph/` index my project already has
so that a project someone already ran codegraph against gets richer
navigation, including callers and callees, without codeless needing to
understand its database.

## Refinement

* A Tier 2 `Provider` in `codeless-index` that detects a `.codegraph/`
  directory at the project root and shells out to the `codegraph`
  command line with `--json` — `query`, `callers`, `callees`, `node`,
  `files`, `status` (`docs/research/code-intelligence.md`, section 4)
  — never by opening `.codegraph/codegraph.db` directly.
* Deliberate, not a placeholder: reading the SQLite file would need a
  bundled C library (`rusqlite`), breaking the no-C-dependencies
  default build, and would bind this project to a schema that has
  already moved from version 4 (installed on Andreas's machine) to
  version 9 upstream. Going through the CLI makes codegraph's own tool
  responsible for its schema.
* codegraph bundles its own Node runtime, so each invocation's
  start-up cost is unverified in the research (CNV). Measuring it —
  enough invocations for a stable wall-clock figure — is part of this
  story, and decides whether later stories need a persistent
  subprocess or per-query spawning suffices.
* Detection is presence of `.codegraph/` plus a working `codegraph`
  binary on `$PATH`; absence of either means no answers registered,
  Tier 1 (and, if present, `tags-provider`) still works.
* `codegraph query --json` maps onto this provider's
  `sym.definition`/`sym.references`/`sym.search` answers; `callers`
  and `callees` are stored for `call-hierarchy` to expose.
* Out of scope: any write access to `.codegraph/` (codeless never
  triggers a scan or update).

## Acceptance criteria

- [ ] A fixture project with a `.codegraph/` directory and a stub
      `codegraph` script on `$PATH` that returns fixed `--json` output
      answers `sym.definition name=<fixture name>` with that output's
      location.
- [ ] A project with `.codegraph/` present but no `codegraph` binary
      on `$PATH` falls back to Tier 1 results with no error.
- [ ] A project with no `.codegraph/` directory registers no answers
      from this provider, with no subprocess spawned at all.
- [ ] A timing test invokes the stub `codegraph` binary enough times
      to report a stable measured start-up cost, recorded as a
      documented figure (no pass/fail threshold, since none exists
      yet).
- [ ] Malformed or unexpected `--json` output from the stub binary is
      handled without a panic: the provider registers no answer for
      that query and the command still returns whatever other tiers
      have.

## Execution notes

* **Crates:** codeless-index.
* **Commands:** none (registers as a provider behind existing `sym.*`
  commands; `sym.callers`/`sym.callees` are exposed by
  `call-hierarchy`).
* **Depends on:** provider-interface.
* **Model:** sonnet.
