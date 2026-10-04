# Keymap lint

As a maintainer
I want CI to fail the build when a shipped profile leaves a command
unreachable without a Ctrl or Alt chord
so that the next command a track adds gets checked automatically,
instead of relying on someone remembering the avoid-list by hand.

## Refinement

* `keys.lint profiles=[vi, emacs, less]` (default: all shipped
  profiles) loads each profile layered on `base` and, per context,
  reports: (a) any bound command with no unmodified-key path to it,
  and any top, bottom, page or line movement whose unmodified paths
  are all in the navigation cluster (arrows, `home`, `end`, `pgup`,
  `pgdn`), since those keys are missing on some keypads: at least one
  path must be a letter, digit or punctuation key, `space`, `enter`
  or `backspace`;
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
  through from, carries no Ctrl or Alt modifier. "That command" is
  string equality of the bound command string, parameters included:
  `view.scroll unit=line` and `view.scroll unit=line count=-1` are two
  commands, each needing its own unmodified path, except that top
  (`target=top`, `target=line value=1`) and bottom (`target=bottom`,
  `target=line` with no value) are each one movement for check (a). Bindings ending in
  `<char>` compare as written.
* Exempt from (a): `term.suspend` and `view.redraw`, whose unmodified
  path is the command prompt (`:` → `prompt.open kind=command`,
  decision P11), provided the effective map binds that. The profiles
  also bind `r` for redraw; `ctrl-z` has no bare key.
* The forbidden-as-sole-binding chords are the left column of the
  "avoid" table: `ctrl-/`, `ctrl-_`, `ctrl-7`, `ctrl-space`, `ctrl-@`,
  `ctrl-2`, `ctrl-shift-*`, `shift-enter`, `ctrl-enter`, `ctrl-tab`,
  `ctrl-s`, `ctrl-q`. `ctrl-z`, `ctrl-c` and `ctrl-\` are exempted —
  reserved for suspend, interrupt and quit signals, which have no
  unmodified equivalent by nature.
* `ctrl-h`/`backspace` get a dedicated check: both must resolve to the
  same command in every context that binds either one, per the
  milestone-1 design note.
* Check (c) reads the loader's raw entries (`profile-loader`), since a
  `Layer` has already dropped a duplicate. A key that is both a binding
  and a prefix (`g` and `g g`) is legal, not a duplicate.
* The result is a structured report (a list of `{context, command,
  problem}` entries); `codeless run keys.lint` exits non-zero exactly
  when the error list — not the informational report — is non-empty.
* The check is a pure function in `codeless-keymap` over the loader's
  output. It runs against the profiles embedded in the binary, not a
  session's live effective map: it needs no terminal. The tests that
  need bad profiles (the criteria below) call the function with
  in-memory TOML, since the command takes only `profiles?`.
* CI wiring is a `cargo test` that runs the lint over every embedded
  profile and fails on any error, so `cargo xtask ci` covers it with
  no new xtask step; `codeless run keys.lint` is a thin command over
  the same function and has its own test. (`xtask` has no step that
  runs the binary.)
* A prefix such as `ctrl-x` in `ctrl-x o` is judged by its whole
  sequence; `ctrl-c` and `ctrl-h` as the first key of a sequence are an
  error in any shipped profile.
* Out of scope: linting the `user` layer (milestone 3) — a malformed
  user binding is reported and skipped at load time instead, by the
  `user-keymap` story.

## Acceptance criteria

- [x] `codeless run keys.lint` against the current vi, emacs and less
      profiles exits 0 with an empty error list.
- [x] A profile with a command bound only via `ctrl-p` (no unmodified
      alternative) is reported as an error naming that command and
      context.
- [x] A profile binding `ctrl-h` and `backspace` to different commands
      in the same context is reported as an error.
- [x] A profile binding a command only to `ctrl-s` is reported as an
      error (forbidden chord as sole binding).
- [x] A profile that binds line-down only to `down` (no letter) is
      reported as an error; the shipped profiles each have one.
- [x] A profile binding `ctrl-h` as a prefix (`ctrl-h m`) while
      `backspace` has another binding is reported as an error.
- [x] A TOML file with the same key twice in one context is reported
      as an error naming the row.
- [x] `ctrl-z` → `term.suspend` and `ctrl-l` → `view.redraw` pass when
      `:` is bound to the command prompt, and `term.suspend` is
      reported as an error when it is not.
- [x] The informational report lists `ctrl-o`, `ctrl-p`, `ctrl-n`,
      `ctrl-b`, `ctrl-g`, `ctrl-h`, `ctrl-s`, `ctrl-q` and `ctrl-t`
      among zellij-intercepted chords when a profile uses any of them
      as an alias.
- [x] A `cargo test` fails the build when any embedded profile has a
      lint error, so `cargo xtask ci` runs it; `codeless run keys.lint`
      has its own test of the command and its exit status.

## Execution notes

* **Crates:** codeless-keymap (lint logic), codeless-core (command
  registration next to the other `keys.*` commands).
* **Commands:** keys.lint (new).
* **Depends on:** profile-loader, base-layer, vi-profile,
  emacs-profile, less-profile.
* **Model:** sonnet.
