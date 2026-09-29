# File intents

As an implementer of a later story
I want codeless to accept an open-file request from another app in
the web shell
so that following a file reference in one app opens it in codeless
instead of a generic text view.

## Refinement

* Like `runtime-shim`, this story is bounded by an external unknown:
  the web shell's own intent-dispatch mechanism is planned in its own
  repository and not yet defined. This story specifies only what
  codeless must accept once handed a file to open — an "intent" here
  means, concretely, a request identifying a path (and optionally a
  line/column or anchor) that codeless should open, however that
  request physically arrives from the host runtime.
* Reuses `doc.open` and `nav.goto` (both already in the command
  catalogue) as the operations an intent resolves to; no new
  document-opening command is added. An intent is a request to call
  `doc.open path=<p>`, then, when a position was given, `nav.goto
  path=<p>` with `line`/`col`/`offset` to move there — not a new
  concept in the document model.
* Path handling follows the same root-confinement rule as the
  `web-security` story: a path from an intent is resolved against the
  session's project root with symlinks resolved first, and a path
  that escapes the root is refused, not opened.
* If the target path is not open in any existing view, codeless opens
  it as a new document in the running session, using the anchor
  (heading slug or text snippet, per `docs/architecture.md`'s
  `Location.anchor`) if one was given, so the intent can point at a
  specific place, not just a whole file.
* Out of scope: how the web shell's own event/intent bus is wired up
  on its side, and what an intent object looks like on the wire in
  that project — those belong to the web shell repository's own plan.

## Acceptance criteria

- [ ] A fixture open-file request for a path inside the project root
      results in `doc.open` being called with that path and the
      document becoming the active view.
- [ ] A fixture request carrying an anchor (a heading slug) results in
      the opened document's position matching that anchor, not the
      top of the file.
- [ ] A fixture request for a path outside the project root, or that
      resolves outside it via a symlink, is refused and no document is
      opened.
- [ ] A request for a path already open in the session re-focuses the
      existing view rather than opening a duplicate document.
- [ ] `codeless run doc.open path=<fixture>` followed by `codeless run
      nav.goto path=<fixture> line=<line of the anchor>` from the
      command line produces the same resulting position as the
      equivalent intent, proving the intent path and the ordinary
      command path converge on the same behaviour.

## Execution notes

* **Crates:** codeless-web.
* **Commands:** none (consumes existing `doc.open` and `nav.goto`).
* **Depends on:** runtime-shim.
* **Model:** sonnet.
