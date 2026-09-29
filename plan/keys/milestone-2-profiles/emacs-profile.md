# emacs profile

As a keyboard user
I want the emacs keys I already know to navigate codeless, with a
working unmodified alternative for every chord zellij claims
so that the profile that most often fails Andreas on the real chain
stops failing.

## Refinement

* Starting point: `docs/research/web-and-navigator-ux.md` section B4's
  emacs column, corrected against the same two tables as the vi
  profile. † marks a chord zellij's default configuration intercepts;
  kept only as a non-sole alias.
* `ctrl-s` is dropped entirely rather than kept as an alias: it is
  zellij's scroll-mode chord and is explicitly on the "avoid" list in
  `docs/research/terminal-compatibility.md` section 0 (XON/XOFF
  ambiguity), so this profile does not gamble on it. Search next/prev
  use `n`/`N` instead of B4's "repeat ctrl-s / ctrl-r".
* `L` is bound to forward-history rather than to "history view" as B4
  suggests; history view moves to `H`.
* `r` is reserved for redraw, since the milestone's "ctrl-l and r"
  design note applies to every profile — so back/forward use `l`/`L`
  here rather than B4's `l`/`r`.
* Heading next/prev do not use bare `n`/`p` (those are search
  next/prev here); they use `]`/`[`, with `alt-n`/`alt-p` as aliases
  matching B4's mnemonic on the modified form only.
* `ctrl-space` (B4's "start selection") is never bound: it sends NUL
  and is commonly swallowed by the terminal, per the "avoid" table.
  `v` is used instead — the same letter as the vi profile, so the two
  profiles do not teach different selection keys.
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
* Base-layer bindings are inherited and not repeated here.

Binding table (context `document` unless noted; † = intercepted by
zellij's default configuration, alias only):

| Action | Keys (primary; alias) | Command |
|---|---|---|
| Line down / up | `down` / `up` (†ctrl-n / †ctrl-p) | view.scroll unit=line / view.scroll unit=line count=-1 |
| Half page down / up | `d` / `u` (ctrl-d / ctrl-u) | view.scroll unit=half_page / view.scroll unit=half_page count=-1 |
| Page down / up | `space` (ctrl-v) / `backspace` (`pgup`, alt-v) | view.scroll unit=page / view.scroll unit=page count=-1 |
| Block down / up | `}` / `{` (alt-} / alt-{) | view.goto target=block direction=next / view.goto target=block direction=prev |
| Heading down / up | `]` / `[` (†alt-n / †alt-p) | view.goto target=heading direction=next / view.goto target=heading direction=prev |
| Percent | `<N> %` | view.goto target=percent (the count is the value) |
| Top / bottom | `<` / `>` (`home` / `end`, alt-&lt; / alt-&gt;) | view.goto target=top / view.goto target=bottom |
| Line N | `<N> g` (alt-g g) | view.goto target=line |
| Next / prev link | `tab` / `F` (shift-tab) | view.goto target=link direction=next / view.goto target=link direction=prev |
| Search forward / back | `/` / `?` | prompt.open kind=search direction=forward / prompt.open kind=search direction=backward |
| Next / prev match | `n` / `N` | search.next / search.prev |
| Link hints | `o` | hints.show |
| Follow link | `enter` | view.follow |
| Back / forward | `l` / `L` | nav.back / nav.forward |
| TOC toggle / focus | `t` / `T` (ctrl-c t) | pane.toggle name="toc" / pane.focus name="toc" |
| Directory toggle | `-` (ctrl-x d) | pane.toggle name="dir" |
| Cycle pane focus | `w` (ctrl-x o) | pane.focus direction=next |
| Filter / find in a pane | `f` / `/` (contexts toc, dir, history, help, results) | prompt.open kind=filter / prompt.open kind=find |
| Breadcrumbs toggle | `b` (ctrl-c b) | config.toggle name="tui.breadcrumbs" |
| History view | `H` | pane.toggle name="history" |
| Select by character / by line | `v` / `V` | sel.start mode="char" / sel.start mode="line" |
| Yank selection (context select) | `y` (alt-w) | sel.yank target=selection |
| Yank line / location | `Y` / `c` | sel.yank target=line / sel.yank target=location |
| Command prompt | `:` (alt-x) | prompt.open kind=command |
| Suspend | `z` (ctrl-z) | term.suspend |
| Quit | `q` (ctrl-x ctrl-c) | session.close |
| Redraw | `r` (ctrl-l) | view.redraw |
| Help | `f1` (`?` is search; ctrl-h m) | pane.toggle name="help" |

## Acceptance criteria

- [ ] `codeless run keys.profile name=emacs` then
      `codeless run keys.feed keys="o"` dispatches `hints.show`.
- [ ] `keys.feed keys="l"` dispatches `nav.back`; `keys.feed
      keys="L"` dispatches `nav.forward`.
- [ ] `keys.feed keys="tab"` dispatches `view.goto target=link
      direction=next`; `keys.feed keys="F"` and `keys.feed
      keys="shift-tab"` both dispatch `view.goto target=link
      direction=prev`.
- [ ] `keys.feed keys="ctrl-s"` dispatches nothing in the emacs
      profile, confirming `ctrl-s` is not bound at all.
- [ ] `keys.feed keys="r"` dispatches `view.redraw`, not a navigation
      command.
- [ ] `codeless run keys.lint` reports zero errors for the emacs
      profile.
- [ ] `codeless run keys.effective context=document` origin-tags every
      row of the table above as `profile:emacs`.

## Execution notes

* **Crates:** codeless-config; `profiles/emacs.toml` (data file).
* **Commands:** none new — binds existing catalogue commands.
* **Depends on:** base-layer, keys/milestone-1.
* **Model:** sonnet.
