# Breadcrumbs bar

As a reader
I want a breadcrumbs bar showing how I reached the current document
so that I understand my place in a chain of link follows without
opening the full history view.

## Refinement

* Drawn from `nav.breadcrumbs` (already catalogued) — a read-only
  strip listing the chain of locations from some root to the current
  one, updated on every `nav.follow` and `nav.goto`.
* Visibility is a config option, toggled with `config.toggle
  name="tui.breadcrumbs"`, not a new command: the contract does not
  add namespaces for a single toggle, so this reuses the
  already-catalogued `config.*` commands, read back with `config.get
  name="tui.breadcrumbs"`.
* Bound to a key in each profile that calls `config.toggle
  name="tui.breadcrumbs"`
  (`research/web-and-navigator-ux.md`, B4: `g b` vi, `ctrl-c b`
  emacs).
* The bar takes one row of the client's available height, the same as
  the status line; when hidden, the document viewport reclaims that
  row. Long chains truncate with an ellipsis rather than pushing the
  document off-screen.
* Out of scope: this is not the history view (its own story) — it
  shows the current chain to the root, not the full navigation stack.

## Acceptance criteria

- [ ] `view.render` with breadcrumbs enabled shows a one-line strip
      listing the chain from `nav.breadcrumbs`, above the document
      text.
- [ ] `config.toggle name="tui.breadcrumbs"` when the option is `true`
      then `view.render` omits the strip, and `view.info`'s reported
      document viewport height increases by one line.
- [ ] `keys.feed keys="g b"` toggles the same config value as calling
      `config.toggle` directly, verified by `config.get` afterward.
- [ ] Following three links in sequence updates the breadcrumbs strip
      to three entries in order, matching `nav.breadcrumbs`'s own
      list.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none new (uses config.get, config.toggle,
  nav.breadcrumbs).
* **Depends on:** back-and-forward.
* **Model:** sonnet.
