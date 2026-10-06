# Milestone 4 — Highlighting and themes

Goal: fenced code blocks highlighted as well as markless does it.
Themes for element classes already exist from milestone 2; this
milestone defines the token-class taxonomy and adds token-class
mappings to those same built-in themes, then highlights code with
syntect and two-face and renders it in colour that degrades cleanly
down to whatever the terminal actually supports.

Phase: 3
Depends on: markdown/milestone-2, term/milestone-1.

Demo:
```
codeless render README.md --color=always | less -R
NO_COLOR=1 codeless render README.md        # strong bold, links underlined, emphasis italic
```

## Design notes (apply to all stories)

* syntect with the `default-fancy` feature (pure Rust) plus two-face
  for bat's syntax set. No process-global state anywhere: markless
  has a global theme and a global background mode, and this track
  avoids both.
* syntect parses line by line with carried state, so jumping to line
  N needs the state from the start of the file unless it has been
  cached. Cache the state every N lines and highlight off the main
  thread.
* Foreground colour only, never background: token classes extend the
  milestone-2 theme files without introducing a background colour
  anywhere, the same rule those built-in themes already follow.
* two-face embeds syntaxes with their own licences. The
  acknowledgements output must be reflected in `THIRD-PARTY.md`.

## Stories

* [x] [Highlighter interface](milestone-4-highlighting-themes/highlighter-trait.md) — 3 pts
* [x] [Highlighting with syntect](milestone-4-highlighting-themes/syntect-highlighter.md) — 5 pts
* [x] [Lazy highlighting](milestone-4-highlighting-themes/lazy-highlighting.md) — 5 pts
* [x] [Coloured rendering](milestone-4-highlighting-themes/render-ansi.md) — 3 pts

Total: 16 pts
