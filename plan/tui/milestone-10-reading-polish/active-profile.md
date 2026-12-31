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

## Adjusted (2026-12-31, against the code)

* **Done by other stories; close it.** All seen in a run:
  * `config.get name=keys.profile` says `vi`; `config.sources` says `built-in`; with `--keys emacs` it says `emacs`.
  * The first line of the help is `Keys: document, vi · q, f1 or g ?: back · space: all keys`, and with `--keys emacs`, `Keys: document, emacs · …`. Also for the contexts record, select, cursor, link, prompt and hints. It is tested: `crates/pathlamp-core/tests/help.rs:503` and `:756`, `crates/pathlamp-tui/tests/help.rs:143`.
* **Not done:** the configuration profiles in that line (`--profile NAME`, files of settings). **Default:** leave it out. It is another thing with the same word, the line is about keys, and `config.get name=profile` answers it.
* Tick criteria 1 and 2, strike the second half of criterion 3, and tick the story. **Points left:** 0.
