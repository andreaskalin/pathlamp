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

## Acceptance criteria

- [ ] With no configuration, `config.get name=profile` returns
      `["vi"]`, and `config.sources` gives it the layer `built-in`.
- [ ] With `--profile emacs`, it returns `["emacs"]`.
- [ ] The help's first line names the active profiles, in order.

## Execution notes

* **Crates:** codeless-core (configuration), codeless-tui (help).
* **Commands:** config.get, config.list (values only).
* **Depends on:** core/milestone-3, tui/milestone-9 help-readable.
* **Model:** sonnet.
