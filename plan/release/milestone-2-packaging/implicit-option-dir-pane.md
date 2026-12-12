# Turning implicit links on or off never replaces the file shown

As a reader with the directory pane focused
I want changing `nav.implicit_links` to leave the document area alone
so that the file I read stays on screen.

## Refinement

* **Found 2026-12-12** by the review of the day's merges, confirmed
  with a scratch test: `option_changed`
  (`crates/codeless-tui/src/implicit.rs`, from
  [implicit-links-turned-on](implicit-links-turned-on.md)) calls
  `crate::view::reweave` with no guard. While the directory pane is
  focused the session's current document is the directory (P29) but
  the area shows the file, so `codeless a.md`, `pane.toggle name=dir`,
  `config.set nav.implicit_links false` puts the directory listing in
  the document area. `refresh`'s own `reweave` is guarded by `shown()`.
* **The fix:** reweave only when `shown(session)` is `Some`; otherwise
  keep the option's new value and let the next turn that shows the
  document catch up.
* **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] With the directory pane focused on a markdown file's directory,
      `config.set nav.implicit_links false` (and `true`) leaves the
      document area showing the file (red before the fix); focusing
      the document again shows it with or without links as the option
      says.

## Execution notes

* **Files:** `crates/codeless-tui/src/implicit.rs`; a test beside
  `crates/codeless-tui/tests/implicit_links_option.rs`, the fixture of
  `dir_pane.rs`.
* **Depends on:** implicit-links-turned-on (merged).
