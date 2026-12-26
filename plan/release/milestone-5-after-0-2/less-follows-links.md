# The less profile has keys for links and results

As a reader who chose the less profile
I want to open an entry of a list of results, and to follow a link, with a key
so that the keys of `less` do not leave me without what the other profiles have.

## Refinement

* **Found 2026-12-26** by filter-key-asks; the list was noted by goto-definition (code 2) and never
  decided. The less profile binds no `view.follow`: `enter` is a line down, `f` a page down. Only
  the mouse or a command opens an entry of a list, or follows a link.
* **Decided** (Andreas, 2026-12-26, P121): `tab` and `shift-tab` select a link, as in the vi profile, and
  `enter` follows the one selected and is a line down with none; `f` stays a page down. In a list
  of results `enter` opens the entry at the cursor. Andreas: "Hopefully not too confusing. We'll try
  it and see." So it may change after the try: the demo file gets a section on it at the merge.
* **The key contexts:** `results` is the context of the history pane only (P20,
  `docs/architecture.md`, "Keys"): a list of results in the document area has `document`. To make
  `results` active there would break the vi and emacs profiles, whose keys for it are of panes.
  Recommended by filter-key-asks' implementer: a new context, say `list`, for the document area
  with a list of results, that falls through to `document`, as `help` does in
  `crates/pathlamp-tui/src/pane.rs`. A contract change: `docs/architecture.md`,
  `docs/configuration.md` (which also says that less has no key for a link), `context.rs`.
* A selected link needs something too: a context, or a command that follows or else scrolls.

## Acceptance criteria

- [ ] In the less profile `enter` in a list of results (`&`, project search, references) opens the
      entry at the cursor; `j` and `e` scroll there.
- [ ] A link in a document is selected and followed: `tab` and `shift-tab` select, `enter` follows,
      and `enter` with none selected is a line down.
- [ ] The vi and emacs profiles, and a user's own bindings of `results`, are as before.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui. **Split roles** (P100). After filter-key-asks.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
