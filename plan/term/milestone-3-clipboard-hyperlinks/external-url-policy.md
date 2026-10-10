# External URL policy

As a user on a remote machine
I want following an external link to copy its URL, or hand it to a
command I chose, and never to open a browser on its own
so that the URL is one paste away without codeless trying to reach a
display that is not there.

## Refinement

* Completes nav 2's `external-urls` (`docs/decisions.md`, P13). Until
  this story `nav.follow` on an external URL returns `{ kind:
  "external", url }` and the client only shows it.
* Option `nav.external_open`, registered in core 3's options registry
  (`config.get`, `config.set`), one of `copy | command | ask`.
  Default `copy`. Option `nav.external_command` names the command for
  the `command` policy.
* This policy is applied by the client, not by `nav.follow`: the
  client receives `kind = "external"` and then runs the action, so the
  core keeps no dependency on the terminal crate.
  * `copy`: runs `clip.copy text=<url>` (osc52 and the clipboard
    policy decide the mechanism) and shows `copied: <url>` in the
    message line, or the refusal `clip.copy` reports.
  * `command`: runs the configured command with the URL as its single
    argument, no shell, and does not touch the clipboard.
  * `ask`: shows a confirmation prompt with the URL; on yes it runs
    the `copy` action. No action before the answer.
* Whatever the policy, codeless never spawns a browser itself; only
  the `command` policy spawns anything, and only what the reader
  configured.
* The URL is shown through the sanitising path of the message line
  and is never interpreted as a format string or escape sequence. An
  OSC 8 hyperlink of the URL is the `hyperlinks` story's job.

* **As built (2026-10-10; split roles): `docs/decisions.md`, P44.**
  One function (`external::vet` in `crates/codeless-tui/src/
  external.rs`) decides whether a URL may be used; copying and
  starting a program both need its result. A URL with a control or
  bidi character is refused. The `command` policy runs `http`,
  `https` and `mailto` only, from an argument vector with no shell,
  in a process group of its own, not awaited
  (`codeless-platform/src/spawn.rs`). `ask` is a question in the
  status row, answered with `view.answer answer=yes|no` in the key
  context `ask` (`y` yes, every other key no); it ends when another
  document is shown. The message line now sanitises when text is
  stored, and gives a message up to two thirds of the row. Left:
  `:view.follow` typed at the command prompt clears the message, so
  `copied: …` is not shown on that path; digits `1`–`9` are taken as
  a count before they can answer (keys 1,
  digits-in-text-contexts).

## Acceptance criteria

- [x] With the default policy, following an external link results in
      a `clip.copy` of the URL (observed on the virtual client and
      in the PTY harness as an OSC 52 sequence under `osc52`).
- [x] With `config.set name=nav.external_open value=ask`, following
      the link performs no clipboard or command action until the
      prompt is answered.
- [x] With `value=command` and a configured command, the command is
      run with the URL and the clipboard is not touched.
- [x] For all three policy values no process other than the
      configured one is spawned (test with a spy command).
- [x] A URL containing an escape sequence is shown and copied
      sanitised or refused, never emitted raw.

## Execution notes

* **Crates:** codeless-tui, codeless-core (options).
* **Commands:** none new (uses nav.follow, clip.copy, config.get,
  config.set).
* **Depends on:** core/milestone-3 (options-registry), osc52,
  nav/milestone-2 (external-urls).
* **Model:** sonnet.
