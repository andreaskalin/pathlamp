# The active profile can be seen

As a user
I want to ask the viewer which key profile is active
so that I know why a key does what it does.

## Refinement

* Found on the tui 4 demo (2026-10-10): Andreas asked "How can I
  verify that I'm in vi mode?" With no configuration file the vi
  profile is used, but `config.get name=profile` returns `[]`, and
  nothing in the viewer names the profile. Only the `origin` of each
  binding in `keys.effective` shows it.
* The option's built-in default becomes what is in effect, `["vi"]`,
  so `config.get` and `config.list` tell the truth.
* The help names the active profiles in its first line.
* **Adjusted 2026-10-13 (P52).** The story took the option `profile`
  for the key profile; it selects configuration profiles
  (`profiles/NAME.toml`), and its default `[]` is the truth. The key
  profile becomes the option `keys.profile` (default `vi`) in keys 3,
  key-profile-option, which `config.get`, `config.list` and
  `config.sources` then show like any option; that answers the
  first two criteria below as rewritten. What is left here is the
  help's first line.

## Acceptance criteria

- [ ] With no configuration, `config.get name=keys.profile` returns
      `"vi"`, and `config.sources` gives it the layer `built-in`
      (key-profile-option; checked here, not built here).
- [ ] With `--keys emacs`, it returns `"emacs"` (the same).
- [ ] The help's first line names the active key profile, and the
      configuration profiles layered, if any.

## Execution notes

* **Crates:** pathlamp-core (configuration), pathlamp-tui (help).
* **Commands:** config.get, config.list (values only).
* **Depends on:** core/milestone-3, tui/milestone-9 help-readable,
  keys/milestone-3 key-profile-option.
* **Model:** sonnet.
