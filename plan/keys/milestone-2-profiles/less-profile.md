# less profile

As a keyboard user
I want less's own keys unchanged
so that decades of muscle memory from `git log`, `man` and plain
`less` keep working when I choose strict compatibility over vi or
emacs conventions.

## Refinement

* Target: the "keep" list in `docs/research/web-and-navigator-ux.md`
  section B3, plus the less meaning of the five conflict keys from
  section B4's conflict note: `f`, `v`, `y`, `g` and `t` keep less's
  page-forward, editor, line-up, immediate-goto and next-tag meaning
  here — the opposite choice from `vi-profile` and `emacs-profile`.
* `v` (open `$EDITOR`) and `t`/`T` (next/prev ctags tag) are left
  unbound this milestone: codeless has no editor-handoff command and
  no tag-navigation command in the catalogue yet (both are later
  tracks — extension, and code-intelligence tier 2). Repurposing
  those keys for something else would break the "strict
  compatibility" reason this profile exists, so they wait rather than
  being reused.
* This profile does not bind TOC, directory, breadcrumbs or
  pane-focus-cycle keys: none of those exist in less. A `less`-profile
  user reaches them, if at all, through the command prompt or their
  own user layer (milestone 3).
* `esc` then `u` (`esc u`, clear search highlighting) is genuinely
  ambiguous with an `alt-u` binding, per the `sequences` story's
  esc/alt timeout. It is kept anyway because less users expect it, and
  it is the only esc-prefixed sequence this profile defines.
* Marks: `m` then a letter sets a mark, `'` then a letter jumps to it.
  Decision P10: the bindings are `m <char>` → `mark.set name={char}`
  and `' <char>` → `mark.jump name={char}`, matching `mark`'s
  catalogued signature.
* `esc u` needs `esc` to be a prefix; base leaves `esc` unbound, so it
  is one. A lone `esc` then does nothing, which the resolver treats as
  an unbound key.
* There is no bare `z` for suspend (decision P11): `ctrl-z` suspends,
  and the lint counts the command prompt as its unmodified path.
  Capital `H` is an alias of `h` for help, not history as in the vi
  profile.
* Top and bottom: less has `g`/`G`, so a keypad without home/end loses
  nothing.
* Base-layer bindings, including `f1` for help, are inherited and not
  repeated here.

Binding table (context `document` unless noted; † = intercepted by
zellij's default configuration, alias only):

| Action | Keys (primary; alias) | Command |
|---|---|---|
| Line down | `enter` / `j` / `e` (`down`, ctrl-e) | view.scroll unit=line |
| Line up | `y` / `k` (`up`, ctrl-y) | view.scroll unit=line count=-1 |
| Page forward | `space` / `f` (ctrl-f) | view.scroll unit=page |
| Page backward | `b` (†ctrl-b) | view.scroll unit=page count=-1 |
| Half page down / up | `d` / `u` (ctrl-d / ctrl-u) | view.scroll unit=half_page / view.scroll unit=half_page count=-1 |
| First / last line, or line N | `g` / `G` (`<N> g`, `<N> G`) | view.goto target=line value=1 / view.goto target=line |
| Percent | `<N> %` (`<N> p`) | view.goto target=percent (the count is the value) |
| Search forward / back | `/` / `?` | prompt.open kind=search direction=forward / prompt.open kind=search direction=backward |
| Next / prev match | `n` / `N` | search.next / search.prev |
| Filter lines | `&` | search.filter_lines |
| Set / jump mark | `m <char>` / `' <char>` | mark.set name={char} / mark.jump name={char} |
| Clear search highlight | `esc u` | search.clear |
| Command prompt | `:` | prompt.open kind=command |
| Help | `h` (`H`; base: `f1`) | pane.toggle name="help" |
| Quit | `q` | session.close |
| Redraw | `r` (ctrl-l) | view.redraw |
| Suspend | `ctrl-z` (no bare key) | term.suspend |

## Acceptance criteria

- [x] `codeless run keys.profile name=less` then
      `codeless run keys.feed keys="y"` dispatches
      `view.scroll unit=line count=-1`; `keys.feed keys="space"` and
      `keys.feed keys="f"` both dispatch `view.scroll unit=page`.
- [x] `keys.feed keys="&"` dispatches `search.filter_lines`.
- [x] `keys.feed keys="m a"` dispatches `mark.set name="a"`;
      `keys.feed keys="' a"` dispatches `mark.jump name="a"`; `m 7`
      dispatches `mark.set name="7"`.
- [x] `keys.feed keys="esc u"` dispatches `search.clear`; with
      `wait=true`, a lone `esc` dispatches nothing.
- [x] `keys.feed keys="ctrl-z"` dispatches `term.suspend`.
- [x] `codeless run keys.effective context=document` shows no binding
      for `t`, `T` or `v`.
- [x] `codeless run keys.lint` reports zero errors for the less
      profile.

## Execution notes

* **Crates:** codeless-keymap (`profiles/less.toml`, data file).
* **Commands:** none new — binds existing catalogue commands.
* **Depends on:** profile-loader, base-layer, keys/milestone-1.
* **Model:** sonnet.
