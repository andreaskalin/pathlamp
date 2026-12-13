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

**Decided by Andreas on 2026-12-13 (P94 in `docs/decisions.md`):**
the name is **`pathlamp`**, and the environment variables and the
configuration directory take the full name (`PATHLAMP_*`,
`~/.config/pathlamp`). Done before the
[move to GitHub](github-move.md), so the first push already has the
new name.

## Refinement

* **Inventory, 2026-12-12** (`git grep -i codeless` on `main` at
  383c861e): 1 535 tracked files, 12 091 occurrences. By top folder:
  plan 5 179, crates 4 652, docs 584, completions 247 (generated:
  `cargo xtask docs`), xtask 129, Cargo.lock 96, Cargo.toml 33,
  scripts 14, examples 12, THIRD-PARTY.md 11, CLAUDE.md 7. 23 crates
  (`codeless`, `codeless-command` … `codeless-tui`). Thirteen
  environment variables: `CODELESS_SOCKET` (93), `_CONFIG` (60),
  `_ROOT` (41), `_SESSION` (40), `_FILE` (21), `_LANG` (12), `_LINE`
  (10), `_COL` (9), and five for benches and tests. Directories:
  `.config/codeless`, `.cache/codeless`, `state/codeless`, the runtime
  `codeless` and `codeless-<uid>`; the string `"codeless"` 72 times in
  the crates.
* **The plan's prose** (5 179): the default proposed is that history
  stays as written (the journal, story files of done stories, notes,
  decisions quoting history) and only what speaks of the program from
  now on is renamed (the READMEs, open stories); `docs/` is renamed
  except where it quotes history. Andreas may say otherwise.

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

- [x] `cargo build` produces `<name>`; no crate, binary, environment
      variable or directory is named `codeless` (a `grep -ri codeless`
      over the tree finds only history: decisions, research, the plan's
      dated notes).
- [x] `cargo xtask ci`, `cargo deny check` and `python3 plan/check.py .`
      pass.
- [x] The example scripts and the command reference use the new name.

## As built

* 2026-12-13, by a script run in three commits (crates and paths;
  environment, directories, messages and every other tracked path named
  codeless, such as completions, man pages and the hostile-home fixture;
  docs and plan prose), plus one fix-up: the three render snapshots of
  `fixtures/markdown/idea-review.md` keep "codeless", since the fixture
  is data and stays as written.
* History keeps the old name: `docs/decisions.md`, `docs/research/`,
  `idea-review.md`, `prompt.md`, `plan/journal.md`, every `notes.md`
  and the file of every done story (432 files). The GitLab URLs
  (`Cargo.toml`, `crates/pathlamp/README.md`) wait for
  [github-move](github-move.md).
* No fallback reads the old directories. Move them by hand:
  `~/.config/codeless` → `~/.config/pathlamp`, `~/.cache/codeless` →
  `~/.cache/pathlamp`, `~/.local/state/codeless` →
  `~/.local/state/pathlamp`. A running viewer's socket under the old
  runtime directory is not found by the new binary: restart it.

## Execution notes

* **Crates:** all.
* **Depends on:** Andreas's choice; before crate-publish and before
  publishable-workspace.
* **Model:** sonnet.
* **Points:** 3.
* **Split roles:** no.
