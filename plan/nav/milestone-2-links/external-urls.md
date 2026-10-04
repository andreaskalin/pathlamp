# External URLs

As a user on a remote machine
I want following a link to an external URL to never try to open a
browser on my behalf
so that codeless run over ssh does not fail or hang trying to reach a
display that is not there.

## Refinement

* Scope per `docs/decisions.md`, P13: in phase 2 `nav.follow` on an
  external URL returns it and does nothing else. `clip.copy` (term 3)
  and the `config` options (core 3) do not exist yet; copying, the
  open policy `copy | command | ask` and the OSC 8 hyperlink belong to
  term 3's story `external-url-policy`.
* A link whose target is an external URL (an autolink or explicit
  link whose target has a URL scheme such as `https:`, `http:`,
  `mailto:` or `ftp:`, not a filesystem path) is never opened as a
  browser navigation, and nothing is copied, spawned or written.
* The result is `{ kind: "external", url }` (P14), an ordinary
  result, not an error. No location is set, no history is pushed.
* The client shows the URL in its message line. That is tui 2's
  `messages` story; this story only returns the data.
* A target that looks like a Windows path (`C:\x`) or `file.md:12` is
  not a URL: only a known scheme list followed by `:` counts.
  The list is a constant of this story.

## Acceptance criteria

- [x] `nav.follow` on an `https://…` link returns `kind = "external"`
      and `url` equal to the target, and sets no location.
- [x] After following an external link, `nav.history` has the same
      entries as before.
- [x] `nav.follow` on a `mailto:` link returns `kind = "external"`;
      on `docs/a.md:12` it does not.
- [x] Following an external link spawns no process and touches no
      clipboard (a test registers no `clip.copy` and the call still
      succeeds).

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** nav.follow (extended).
* **Depends on:** follow.
* **Model:** sonnet.
