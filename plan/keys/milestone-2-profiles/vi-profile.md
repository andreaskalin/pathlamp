# vi profile

As a keyboard user
I want the vi keys I already know to navigate and search codeless
so that reading a project feels like the editor I already use, without
learning a second set of chords.

## Refinement

* Starting point: `docs/research/web-and-navigator-ux.md` section B4's
  vi column, corrected against the zellij conflict table and the
  "Keys to avoid or double-bind" table in
  `docs/research/terminal-compatibility.md` section 0.
* Every action's primary binding below uses only unmodified keys;
  Ctrl/Alt chords are listed only as aliases, marked † where zellij's
  default configuration intercepts them (they then only work outside
  zellij, or after unlocking it).
* Conflict resolution, per the milestone's design notes: `f`, `v`,
  `y`, `g` and `t` keep their vi/navigation meaning here (link hints,
  select, yank, sequence prefix, TOC) rather than less's meaning; the
  `less-profile` story keeps the less meaning instead.
* `g` is never bound to a command by itself, only as a sequence
  prefix (`g g`, `g h`, `g y`, `g ?`) — nothing is lost by waiting for
  the second key, so the pending-sequence timeout never triggers on
  ordinary use.
* `enter` follows the focused link via `view.follow`.
* `tab` moves focus to the next link (`view.goto target=link
  direction=next`). `shift-tab` moves to the previous one
  (`view.goto target=link direction=prev`), but does not survive
  every terminal, so `F` is the unmodified alternative for "previous
  link".
* In a pane, `f` opens the filter prompt and `/` the find prompt
  (`prompt.open kind=filter`, `prompt.open kind=find`), which drive
  `pane.filter` and `pane.find` (`pane-filter`, tui/milestone-3). In
  the document, `f` and `/` keep their document meaning; the context
  decides.
* `H` and `L` are history back and forward, which takes them from vi's
  screen-top and screen-bottom; a deliberate choice for a reader.
* There is no bare `z` for suspend (decision P11): `ctrl-z` suspends,
  and the lint counts the command prompt as its unmodified path.
* The breadcrumbs toggle is not bound (decision P12; `config.toggle`
  arrives with core 3).
* Base-layer bindings (arrows, pgup/pgdn, home/end, `q`, `f1`) are
  inherited and not repeated here, and so is `f1` for help.
* Every top, bottom and page movement here has a letter or punctuation
  key, so a keypad without home/end/pgup/pgdn loses nothing.

Binding table (context `document` unless noted; † = intercepted by
zellij's default configuration, alias only):

| Action | Keys (primary; alias) | Command |
|---|---|---|
| Line down / up | `j` / `k` | view.scroll unit=line / view.scroll unit=line count=-1 |
| Half page down / up | `d` / `u` (ctrl-d / ctrl-u) | view.scroll unit=half_page / view.scroll unit=half_page count=-1 |
| Page down / up | `space` / `b` (ctrl-f / †ctrl-b) | view.scroll unit=page / view.scroll unit=page count=-1 |
| Block down / up | `}` / `{` | view.goto target=block direction=next / view.goto target=block direction=prev |
| Heading down / up | `] ]` / `[ [` | view.goto target=heading direction=next / view.goto target=heading direction=prev |
| Percent | `<N> %` | view.goto target=percent (the count is the value) |
| Top / bottom, or line N | `g g` / `G` (`<N> G`) | view.goto target=line value=1 / view.goto target=line |
| Next / prev link | `tab` / `F` (shift-tab) | view.goto target=link direction=next / view.goto target=link direction=prev |
| Search forward / back | `/` / `?` | prompt.open kind=search direction=forward / prompt.open kind=search direction=backward |
| Next / prev match | `n` / `N` | search.next / search.prev |
| Link hints | `f` | hints.show |
| Follow link | `enter` | view.follow |
| Back / forward | `H` / `L` (†ctrl-o) | nav.back / nav.forward |
| TOC toggle / focus | `t` / `T` | pane.toggle name="toc" / pane.focus name="toc" |
| Directory toggle | `-` | pane.toggle name="dir" |
| Cycle pane focus | `w` (ctrl-w w) | pane.focus direction=next |
| Filter / find in a pane | `f` / `/` (contexts toc, dir, history, help, results) | prompt.open kind=filter / prompt.open kind=find |
| History view | `g h` | pane.toggle name="history" |
| Select by character / by line | `v` / `V` | sel.start mode="char" / sel.start mode="line" |
| Yank selection (context select) | `y` | sel.yank target=selection |
| Yank line / location | `Y` / `g y` | sel.yank target=line / sel.yank target=location |
| Command prompt | `:` | prompt.open kind=command |
| Suspend | `ctrl-z` (no bare key) | term.suspend |
| Quit | `q` (`Z Z`) | session.close |
| Redraw | `r` (ctrl-l) | view.redraw |
| Help | `g ?` (base: `f1`) | pane.toggle name="help" |

## Acceptance criteria

- [ ] `codeless run keys.profile name=vi` then
      `codeless run keys.feed keys="j"` dispatches
      `view.scroll unit=line`.
- [ ] `keys.feed keys="g g"` dispatches `view.goto target=line
      value=1`; `keys.feed keys="G"` dispatches `view.goto
      target=line`; `keys.feed keys="1 2 0 G"` dispatches
      `view.goto target=line value=120` (the count replaces `value`).
- [ ] `keys.feed keys="ctrl-z"` dispatches `term.suspend`, and no
      unmodified key is bound to it.
- [ ] `keys.feed keys="f"` dispatches `hints.show`; `keys.feed
      keys="L"` dispatches `nav.forward`.
- [ ] `keys.feed keys="tab"` dispatches `view.goto target=link
      direction=next`; `keys.feed keys="F"` and `keys.feed
      keys="shift-tab"` both dispatch `view.goto target=link
      direction=prev`.
- [ ] `keys.feed keys="/"` in context `dir` dispatches
      `prompt.open kind=find`, and `keys.feed keys="f"` dispatches
      `prompt.open kind=filter`; in context `document` the same keys
      dispatch the search prompt and `hints.show`.
- [ ] `codeless run keys.lint` reports zero errors for the vi profile.
- [ ] `codeless run keys.effective context=document` origin-tags every
      row of the table above as `profile:vi`, and the inherited rows
      (including `f1`) as `base`.
- [ ] The vi profile lives in `profiles/vi.toml`; the phase-1 tests
      that use vi keys still pass.

## Execution notes

* **Crates:** codeless-keymap (`profiles/vi.toml`, data file).
* **Commands:** none new — binds existing catalogue commands.
* **Depends on:** profile-loader, base-layer, keys/milestone-1.
* **Model:** sonnet.
