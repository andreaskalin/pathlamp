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

* **Settled by the orchestrator, 2026-12-26** (contract: `docs/architecture.md`, "Keys"; `docs/command-signatures.md`,
  "Enter"):
  * One new context, `link`, not two: it is in effect in the document area while `view.follow` has
    something to follow. That is a focused link of which something is on the screen, or, with none
    focused, the entry on the cursor's line of a `results` or a `directory` document. It falls through
    to `document`. So `enter` never fails with `view.no_link`: on a line of a list without a target it
    is a line down.
  * A directory is a list too: `enter` opens the entry, as in the other profiles (vi's `enter` does).
  * A link scrolled off the screen keeps its focus, as now, but `enter` is a line down again until it
    is seen: the reader does not follow what they do not see.
  * **Settled after the review, 2026-12-26:** "on the screen" means that a cell of the link is drawn: a
    link beside the screen, in a table scrolled sideways or a chopped line, is not. In a list (results,
    directory) a selected entry of which nothing is on the screen counts as none, for `view.follow`
    itself in every profile: the entry on the cursor's line is opened, and not one that is out of sight.
  * `cursor`, `select`, `record`, `hints`, the panes and the help keep their contexts: `link` is only
    where `document` would be. In the help `enter` is as before.
  * The less profile binds `enter` in `link` to `view.follow`, and `tab` and `shift-tab` in `document` to
    `view.goto target=link` as vi does. The vi and emacs profiles bind nothing in `link`.
  * `[keys.link]` works in a user's file as every context does; a user who bound `enter` in `document`
    in the vi or emacs profile sees no change.
  * With several keys typed (`2 enter`), a count is for the line down; `view.follow` ignores it.
  * The key help (`h`, `f1`) and the hints of the status line, where they show keys by context, name it.

## Acceptance criteria

- [x] In the less profile `enter` in a list of results (`&`, project search, references) opens the
      entry at the cursor; `j` and `e` scroll there.
- [x] A link in a document is selected and followed: `tab` and `shift-tab` select, `enter` follows,
      and `enter` with none selected is a line down.
- [x] The vi and emacs profiles, and a user's own bindings of `results`, are as before.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui. **Split roles** (P100). After filter-key-asks.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-26)

* The key context `link` (`wanted` in `crates/pathlamp-tui/src/selection.rs`) is in effect when
  `follows_on_screen` in `link.rs` says that `view.follow` has something to follow that is drawn. The
  command and the context share one rule, `to_follow`. It reads the rows of the screen only: 9 µs at worst
  in 200,000 lines of markdown, unoptimised.
* `link` coming or going leaves a count or a half-typed sequence alone.
* From the review: a link beside the screen is not followed; in a list a selected entry that is out of sight
  counts as none, in every profile; a hint opens its own entry.
* The less key sheet has two more rows, and scrolls at 80x24.
* To be tried by Andreas (P121): the demo of 2026-12-26, section 9. Filed: tab-selects-what-is-seen.

**Verified** 2026-12-26 by the orchestrator: `xtask red` 9 of 9; the opus review with random walks (vi and
emacs against `main`: no difference but the longer help); the full `ci` at `c93ebffb` with
send-picks-the-pane, then joined with picture-output as said there.
