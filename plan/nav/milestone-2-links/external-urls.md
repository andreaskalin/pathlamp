# External URLs

As a user on a remote machine
I want following a link to an external URL to never try to open a
browser on my behalf
so that codeless run over ssh does not fail or hang trying to reach a
display that is not there.

## Refinement

* A link whose target is an external URL (an autolink or explicit
  link whose target scheme is not a filesystem path, for example
  `https://…`) is never opened as a browser navigation. A viewer
  running on a remote machine cannot open a browser on the local one
  anyway.
* Policy option `nav.external_open`, read through the existing
  `config` namespace (`config.get name=…`, `config.set name=…
  value=…`, `docs/command-api.md`), one of `copy | command | ask`.
  Default: `copy`.
* `copy`: `nav.follow` copies the URL via `clip.copy` (already in the
  command catalogue) and returns it in the result so a client can
  show it. It is also carried in the result as the target text for
  `codeless-term` to emit as an OSC 8 terminal hyperlink; emitting the
  escape sequence itself is out of this track's scope.
* `command`: `nav.follow` invokes the external command configured for
  this purpose (the same user-command mechanism described in
  `docs/command-api.md`'s Extension section) with the URL, and does
  not touch the clipboard.
* `ask`: `nav.follow` returns a result indicating confirmation is
  needed and performs no clipboard or command action; prompting the
  reader and re-invoking with confirmation is a client concern, out
  of scope here.
* Whatever the policy, `nav.follow` on an external URL never spawns a
  browser process directly; only the explicitly configured `command`
  policy spawns anything at all, and only what the reader configured.

## Acceptance criteria

- [ ] `nav.follow` on an external URL link with the default policy
      returns a result with `data.kind = "nav.external_url"` and
      copies the URL, observed the same way a `clip.copy` call is
      observed.
- [ ] With `config.set name=nav.external_open value=ask`, following
      the same link returns a result requiring confirmation and
      performs no clipboard or command action.
- [ ] With `config.set name=nav.external_open value=command`,
      following the link invokes the configured external command with
      the URL and does not touch the clipboard.
- [ ] For all three policy values, following an external URL link
      never spawns any process other than the one configured under
      the `command` policy.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** nav.follow (extended), config.get, config.set,
  clip.copy.
* **Depends on:** follow.
* **Model:** sonnet.
