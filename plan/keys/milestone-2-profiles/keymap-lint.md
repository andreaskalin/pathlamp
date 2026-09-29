# Keymap lint

As a maintainer
I want CI to fail the build when a shipped profile leaves a command
unreachable without a Ctrl or Alt chord
so that the next command a track adds gets checked automatically,
instead of relying on someone remembering the avoid-list by hand.

## Refinement

* `keys.lint profiles=[vi, emacs, less]` (default: all shipped
  profiles) loads each profile layered on `base` and, per context,
  reports: (a) any bound command with no unmodified-key path to it;
  (b) any binding whose sole path is a chord from the "Keys to avoid
  or double-bind" table in `docs/research/terminal-compatibility.md`
  section 0; (c) two bindings in the same context resolving to the
  same key; (d) a separate, informational list of chords that
  zellij's and tmux's own default configurations intercept, for
  chords used only as aliases — informational because an alias is
  allowed to be shadowed outside zellij or tmux.
* "Reachable with unmodified keys" means: canonicalise every bound key
  (the `notation` story's canonicalisation) and check that at least
  one binding for that command, in that context or a context it falls
  through from, carries no Ctrl or Alt modifier.
* The forbidden-as-sole-binding chords are the left column of the
  "avoid" table: `ctrl-/`, `ctrl-_`, `ctrl-7`, `ctrl-space`, `ctrl-@`,
  `ctrl-2`, `ctrl-shift-*`, `shift-enter`, `ctrl-enter`, `ctrl-tab`,
  `ctrl-s`, `ctrl-q`. `ctrl-z`, `ctrl-c` and `ctrl-\` are exempted —
  reserved for suspend, interrupt and quit signals, which have no
  unmodified equivalent by nature.
* `ctrl-h`/`backspace` get a dedicated check: both must resolve to the
  same command in every context that binds either one, per the
  milestone-1 design note.
* The result is a structured report (a list of `{context, command,
  problem}` entries); `codeless run keys.lint` exits non-zero exactly
  when the error list — not the informational report — is non-empty,
  so it plugs into `cargo xtask ci` as a plain shell command.
* Runs against the shipped `profiles/` data files, not a session's
  live effective map: it is a static check, callable without a
  terminal or a running session.
* Out of scope: linting the `user` layer (milestone 3) — a malformed
  user binding is reported and skipped at load time instead, by the
  `user-keymap` story.

## Acceptance criteria

- [ ] `codeless run keys.lint` against the current vi, emacs and less
      profiles exits 0 with an empty error list.
- [ ] A profile with a command bound only via `ctrl-p` (no unmodified
      alternative) is reported as an error naming that command and
      context.
- [ ] A profile binding `ctrl-h` and `backspace` to different commands
      in the same context is reported as an error.
- [ ] A profile binding a command only to `ctrl-s` is reported as an
      error (forbidden chord as sole binding).
- [ ] The informational report lists `ctrl-o`, `ctrl-p`, `ctrl-n`,
      `ctrl-b`, `ctrl-g`, `ctrl-h`, `ctrl-s`, `ctrl-q` and `ctrl-t`
      among zellij-intercepted chords when a profile uses any of them
      as an alias.
- [ ] `codeless run keys.lint` on the shipped profiles is wired into
      `cargo xtask ci`, exercised through `codeless run`.

## Execution notes

* **Crates:** codeless-keymap (lint logic), codeless-core (command
  registration), xtask (CI wiring).
* **Commands:** keys.lint (new).
* **Depends on:** base-layer, vi-profile, emacs-profile, less-profile.
* **Model:** sonnet.
