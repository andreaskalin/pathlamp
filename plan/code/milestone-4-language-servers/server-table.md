# Server table and discovery

As a reader
I want codeless to know which language server to look for, for the
language I am reading
so that Tier 3 activates automatically when a server is already
installed, with no configuration required to get the benefit.

## Refinement

* A static table in `codeless-lsp`, of our own rather than adopted
  from Helix's `languages.toml` (MPL-2.0, file-level copyleft) — about
  25 entries, each: language, program name, command-line arguments,
  root markers (files or directories identifying a project root, e.g.
  `Cargo.toml` for Rust), and an install hint (a short human-readable
  string, not a download link).
* Discovery is `$PATH` lookup only for the program name — per the
  track's "nothing is downloaded" stance. A language with no server
  found on `$PATH` simply has no Tier 3; Tiers 0-2 are unaffected.
* Root marker matching walks upward from the opened file, the same
  direction as the `.editorconfig` walk in `tabs-and-editorconfig`
  (`plan/code/milestone-1-source-viewing/tabs-and-editorconfig.md`),
  implemented independently since the crates and marker sets differ.
* New command `lsp.servers`: lists the table's entries relevant to
  the current project, each annotated with whether its program was
  found on `$PATH` and, if so, the resolved root it would use — the
  read side of "is a server available here".
* The table is data (language → server definition), not logic; this
  story is the table plus the discovery function, not process
  spawning (`lsp-transport`) or the handshake (`lsp-lifecycle`).
* Out of scope: version or capability probing of a found server —
  discovery only checks the program name and project root; what the
  server supports is discovered through `initialize`, in
  `lsp-lifecycle`.

## Acceptance criteria

- [ ] `codeless run lsp.servers` on a fixture Rust project with a
      `Cargo.toml` and a stub `rust-analyzer` script on `$PATH`
      reports it found, with the project root resolved to the
      directory containing `Cargo.toml`.
- [ ] The same command with no `rust-analyzer` on `$PATH` reports the
      Rust entry as not found, with its install hint included in the
      result.
- [ ] A language present in the table but with an ambiguous root (no
      root marker found above the file) reports the server as not
      applicable to that file, not a crash.
- [ ] The table covers Rust, Python, TypeScript/JavaScript and Go at
      minimum, each with a distinct program name and at least one root
      marker (checked by asserting these four languages' entries exist
      and differ).
- [ ] `lsp.servers` is reachable through `codeless run` and returns
      valid JSON with no running language server process required.

## Execution notes

* **Crates:** codeless-lsp, codeless-core.
* **Commands:** lsp.servers (new).
* **Depends on:** none.
* **Model:** haiku.
