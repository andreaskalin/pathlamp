# `--session` before `ctl` chooses the session

As a reader
I want `codeless --session x ctl …` to talk to session `x`
so that a flag in the wrong place is not silently ignored.

## Refinement

Found by Andreas on 2026-10-25; decided the same day (P73 in
`docs/decisions.md`).

* There are two `--session` flags in `crates/codeless/src/main.rs`:
  the top-level one (`Cli::session`) names the viewer's own session
  (`codeless --session x FILE`), and `ctl`'s own chooses the session
  to talk to (`codeless ctl --session x …`). With a subcommand, the
  top-level one is accepted and ignored: `codeless --session=x ctl
  search.tree …` answered "several sessions are running (…, x);
  choose one with --session NAME".
* New: for `ctl`, a top-level `--session` means the same as `ctl
  --session`. Both given and different is a usage error (status 2);
  both given and equal is fine. The same for `--socket` if it exists
  at the top level (check).
* For every other subcommand that does not open a session of its own
  (`run`, `render`, …), a top-level `--session` is a usage error
  (status 2) naming where the flag belongs, instead of being ignored.
  `serve` has its own `--session`; treat a top-level one there as
  for `ctl` (the same meaning).
* `codeless --help` and `codeless ctl --help` say where the flag
  belongs.

## Acceptance criteria

- [ ] With a headless session `x` and another session running,
      `codeless --session x ctl session.info` and `codeless
      --session=x ctl session.info` answer from `x` (black box).
- [ ] `codeless --session x ctl --session y …` is a usage error,
      status 2; `--session x ctl --session x` works.
- [ ] `codeless --session x run doc.info` and `codeless --session x
      render FILE` are usage errors, status 2, with a message naming
      the flag's place; nothing is ignored silently.
- [ ] `codeless --session x serve --headless --size 80x24` serves as
      session `x`.

## Execution notes

* **Crates:** codeless (`main.rs`), tests in `crates/codeless/tests/`.
* **Commands:** none.
* **Depends on:** none.
* **Split roles:** none.
* **Model:** haiku (fully specified CLI wiring).
* **Points:** 1.
