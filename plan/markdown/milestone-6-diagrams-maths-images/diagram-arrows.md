# The arrows of a diagram look like arrows

As a reader of a diagram
I want arrowheads that can be seen as arrowheads
so that I know which way a line goes without leaning forward.

## Refinement

* From Andreas, 2026-12-26, on the demo of mermaid-diagrams: "Arrows are small
  and look like dots", the fault the contents pane had with `▾`/`▸` (tui 12,
  toc-look, where `▼`/`▶` mended it).
* The library that draws takes the small marks on purpose, since the larger
  ones are of ambiguous width. We need not: where the terminal draws such
  characters two cells wide a diagram is drawn with ASCII
  (`pathlamp-core`, `draw.rs`), as its lines are of that kind too.
* So `pathlamp-draw` puts the larger one in the place of the small one, with
  Unicode glyphs:

  | Mark | From | To |
  |---|---|---|
  | arrow: up, right, down, left | `▴ ▸ ▾ ◂` | `▲ ▶ ▼ ◀` |
  | inheritance, hollow | `▵ ▹ ▿ ◃` | `△ ▷ ▽ ◁` |
  | composition, aggregation | `⬥ ⬦` | `◆ ◇` |

  Text presentation: never followed by U+FE0F. `⬤`, `◉`, `╳`, `o` and the forks
  of an ER diagram are large enough and stay.
* Only what the library draws, by its role. The same character in the text of
  the diagram's author stays as it was written.
* ASCII (`^ > v <`) is as before.

## Acceptance criteria

- [x] An arrow in each of the four directions is drawn with the larger mark; so
      are inheritance in each direction it is drawn in, composition and
      aggregation; none of the small ones is left in a drawing of any type.
- [x] A label with each of the ten small marks in it keeps them: of a node, a
      line, a group, a participant, a message, a class member, a gantt task and
      a title.
- [x] With ASCII glyphs the drawings are those of before.
- [x] The rows have the width they had, and the same roles.
- [x] The screen, `pathlamp render` and `doc.draw` show the larger marks.

## Execution notes

* **Crates:** pathlamp-draw.
* **Tests that change**, by the test writer: those that have `▾` or `▸` in a
  drawing the library made: `doc_draw.rs` (core), `render_diagrams.rs`
  (pathlamp). Those of made-up drawings (`drawings.rs` in the layout) may stay.
* **Depends on:** mermaid-diagrams.
* **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.

**Verified** 2026-12-26 by the orchestrator: the diff read; `xtask red` 3 of
3; the full `ci` at `13a32346`; every type of diagram looked at as
`pathlamp render` prints it. A look in kitty, tmux and zellij, in both
themes, is Andreas's.
