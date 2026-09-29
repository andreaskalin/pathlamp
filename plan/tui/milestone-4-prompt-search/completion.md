# Completion

As a keyboard user
I want `tab` to complete the command I am typing the way bash does
so that I can type `nav.` and `tab` my way to the rest, without
cycling through every candidate.

## Refinement

* `prompt.complete line=<text> cursor=<n>` (already catalogued) returns
  `{ prefix, candidates }`: `prefix` is the longest string that every
  candidate starts with, `candidates` is the full matching list. It
  takes no client state, so a later web client gets identical
  completion (`research/web-and-navigator-ux.md`, B5, A4).
* Providers, tried in order based on cursor position in the parsed
  command string: command names (from the registry, via the same
  listing `rpc.discover` exposes), parameter names (from the chosen
  command's parameter schema once a method is recognised), path
  arguments (from `fs.list` on the directory typed so far), option
  names (from `config.list`), and profile names (from `keys.profile`'s
  known set).
* `tab` always inserts `prefix` via `prompt.edit action=insert
  text=<added suffix>` and shows `candidates`; it never cycles through
  them one at a time, unlike readline's `menu-complete` or rustyline's
  `Circular` mode — the style Andreas named as unwanted (`prompt.md`).
* When `prefix` already equals the typed text (more than one
  candidate, no further common prefix), `tab` only shows the candidate
  list; it does not beep or insert anything.
* An empty candidate list is not an error; it returns `{ prefix: "",
  candidates: [] }` so the client can show "no matches" instead of a
  dispatcher error.
* Candidates are returned in a stable order (registry order for
  commands, sorted for paths and options), so repeated completion of
  the same prefix is deterministic for tests.

## Acceptance criteria

- [ ] `dispatch("prompt.complete", {line:"nav.", cursor:4})` on a
      registry containing `nav.back`, `nav.forward`, `nav.follow`
      returns `prefix:"nav."` and all three as `candidates`.
- [ ] `dispatch("prompt.complete", {line:"nav.f", cursor:5})` returns
      `prefix:"nav.f"` unchanged (no further common prefix, since
      `follow` and `forward` diverge) and both candidates.
- [ ] `dispatch("prompt.complete", {line:"nav.fo", cursor:6})` where
      only `nav.follow` matches returns `prefix:"nav.follow"` (the
      full command), `candidates` of length 1.
- [ ] `dispatch("prompt.complete", {line:"view.scroll un", cursor:15})`
      completes a parameter name (`unit=`) once `view.scroll` is
      recognised as the method.
- [ ] Property test: for any registry and any typed prefix, the
      returned `prefix` is itself a prefix of every returned
      candidate, and no string longer than `prefix` has that property
      for all candidates.

## Execution notes

* **Crates:** codeless-core (`prompt.complete` handler and the
  provider functions).
* **Commands:** prompt.complete.
* **Depends on:** none.
* **Model:** sonnet.
