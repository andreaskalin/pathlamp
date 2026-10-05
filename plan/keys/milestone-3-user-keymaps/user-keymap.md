# User key bindings

As a keyboard user
I want to add my own key bindings in the config file, on top of
whichever profile I chose
so that I can fix the one key that bothers me without forking a whole
profile.

## Refinement

* User bindings live under `[keys.<context>]` in the config file, one
  key-notation-to-command-string entry per binding, loaded as the
  `user` layer on top of `base` → profile (the `layers` story's
  mechanism, from milestone 1).
* Parsing reuses the `notation` story's parser for the key side. The
  command side is checked against the live command registry — a
  reasonable check, since `codeless-config` already depends on
  `codeless-command` per the crate dependency table — so an unknown
  command name is caught at load time, not only when the key is
  pressed.
* Both kinds of problem — malformed key notation and an unknown
  command name — are reported the same way: with the config file's
  path and line number, collected into the result of `config.reload`
  (and the initial load), not only printed to a log. The rest of the
  file's valid bindings still apply.
* An unbind value (`""`, matching the `layers` story's convention)
  removes a profile or base binding from the user's config without
  needing to know what that binding currently is.
* Out of scope: a GUI or wizard for editing the file. This story is
  config-file-only.

## Acceptance criteria

- [x] A config file with `"ctrl-j" = "view.scroll unit=line count=5"`
      under `[keys.document]` makes `codeless run keys.feed
      keys="ctrl-j"` dispatch `view.scroll` with `unit=line count=5`.
- [x] A config entry naming an unknown command is reported with the
      file path and line number, and does not stop the rest of the
      file's bindings from loading.
- [x] A config entry with unparsable key notation is reported the same
      way and skipped, not fatal.
- [x] Binding a key already bound by the active profile to `""`
      (unbind) removes it from `keys.effective`.
- [x] `codeless run keys.effective context=document` shows a user
      binding with `origin="user"`.

## Execution notes

* **Crates:** codeless-config, codeless-keymap.
* **Commands:** none new (keys.effective already reports origins;
  config.get, config.sources already exist).
* **Depends on:** keys/milestone-2, core/milestone-3.
* **Model:** sonnet.
