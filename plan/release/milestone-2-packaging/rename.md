# The project's new name

As the owner
I want the project renamed before its first publish
so that the name on crates.io, in packages and on the command line is
the one I chose, and "codeless" (which reads as "no code") never
becomes public.

Decided by Andreas on 2026-10-17: rename before publishing. The name is
not chosen yet: probably `codemore` (other candidates were `onlook` and
`kibitzer`); he sleeps on it. All were free on crates.io that day; a
name is held only by publishing it.

**⚠️ Waits for Andreas's choice of name.** 2026-12-12: he created the
GitHub repository as `pathlamp` (he still felt ghostwalk was better);
he confirms on 2026-12-13. Done the same day as the
[move to GitHub](github-move.md), the rename first.

**Open question for Andreas:** do the environment variables and the
configuration directory take the full name (`PATHLAMP_*`,
`~/.config/pathlamp`) or a short prefix?

## Refinement

* *What changes.* The binary and the crates (`codeless`, `codeless-*`
  → `<name>`, `<name>-*`), crate paths and `use` lines, environment
  variables (`CODELESS_*`), the configuration, cache, state and socket
  directories (`$XDG_*_HOME/codeless`), the theme and key profile
  locations, `--help` and messages, docs, the plan's prose where it
  names the program, `THIRD-PARTY.md`, `deny.toml`, CI files, xtask's
  CI volume names, and the working directory and worktree folder
  names (Andreas's call). The repository moves to GitHub instead of
  being renamed on GitLab (P93, [github-move](github-move.md)).
* *Old paths.* Nothing is published and the only user is Andreas: no
  fallback that reads the old configuration directory; a note in the
  story's "As built" says which directories to move by hand.
* *How.* Mechanical: one commit per kind of change (crates and paths;
  environment and directories; docs and plan), each passing `cargo
  xtask ci`, done while no story branch is open (rebasing open
  branches across a rename of every crate is costly).
* Decision records in `docs/decisions.md` keep the old name where they
  quote history.

## Acceptance criteria

- [ ] `cargo build` produces `<name>`; no crate, binary, environment
      variable or directory is named `codeless` (a `grep -ri codeless`
      over the tree finds only history: decisions, research, the plan's
      dated notes).
- [ ] `cargo xtask ci`, `cargo deny check` and `python3 plan/check.py .`
      pass.
- [ ] The example scripts and the command reference use the new name.

## Execution notes

* **Crates:** all.
* **Depends on:** Andreas's choice; before crate-publish and before
  publishable-workspace.
* **Model:** sonnet.
* **Points:** 3.
* **Split roles:** no.
