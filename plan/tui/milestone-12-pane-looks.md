# Milestone 12 — Pane looks

Goal: the side panes read as neat lists. The directory pane stops
looking like a page of underlined links: folders, files and hidden
entries are told apart, folders fold with the toc's arrows, and long
names keep the part that tells them apart. The toc's fold arrows are
large enough to see, and its entries take the colours of the headings
they name.

Phase: 4
Depends on: tui/milestone-3, nav/milestone-5.

Demo: open the directory pane on `crates/` and see bold folders with
`▼`/`▶`, plain files and dim dotfiles, no underline; a long file name
cut in the middle (`very-long-module…parser.rs`); `W` wraps the pane
and `W` again cuts; the status line shows the full path of the entry
under the cursor. Open the toc of `docs/architecture.md`: its arrows
are clearly arrows, and each level has its heading colour.

## Design notes (apply to all stories)

* **Decided by Andreas, 2026-12-05 (P89):** look A of the design
  review below, the "quiet tree": the toc's row form (marker column,
  2 columns of indent a level, fold arrow, text) for the directory
  pane too; folders bold in their own colour with the trailing `/`
  kept, files plain, hidden entries dim, an unreadable entry's message
  dim after its name; no underline (every row is a link, so the
  underline tells nothing); no guide lines. Long names are cut in the
  middle; `view.wrap` (`W`) wraps the directory pane as an option.
  Andreas also asked for the drawing to be shared where that makes the
  code cleaner, and it does (pane-rows).
* The design review (Fable, 2026-12-05) is summarised in
  [notes](milestone-12-pane-looks/notes.md), with the looks not taken.
* **Contract changes, by the orchestrator before the story that needs
  them:** the directory document's blocks carry an entry role and the
  link covers the name only (dir-entry-roles: the document model and
  the directory document's description); the theme classes `dir`,
  `dir.directory`, `dir.file`, `dir.hidden`, `dir.error` (dir-classes:
  the class list is the theme contract); the `view.wrap` row says a
  directory document starts unwrapped (dir-wrap).
* Glyph tiers as everywhere: Unicode, Basic and Ascii; no icon fonts.
* Written against the code on 2026-12-05; no separate adjustment pass
  is needed before the first dispatch.

## Stories

* [x] [One way to draw a pane's rows](milestone-12-pane-looks/pane-rows.md) — 3 pts
* [x] [The toc's arrows and colours](milestone-12-pane-looks/toc-look.md) — 2 pts
* [x] [A directory entry says what it is](milestone-12-pane-looks/dir-entry-roles.md) — 5 pts
* [x] [Colours for folders, files and hidden entries](milestone-12-pane-looks/dir-classes.md) — 3 pts
* [x] [A long name cut in the middle](milestone-12-pane-looks/middle-cut.md) — 2 pts
* [x] [The directory pane as a quiet tree](milestone-12-pane-looks/dir-tree-look.md) — 5 pts
* [x] [Wrapping the directory pane](milestone-12-pane-looks/dir-wrap.md) — 5 pts
* [x] [The full path of the entry under the cursor](milestone-12-pane-looks/dir-path-in-status.md) — 2 pts
* [x] [A wrapped folder pane uses the room each entry has](milestone-12-pane-looks/dir-wrap-depth.md) — 2 pts (found 2026-12-06 by dir-wrap)
* [x] [tui 12's surviving mutants](milestone-12-pane-looks/tui-12-mutants.md) — 2 pts (milestone-end mutants, 2026-12-07)

Order: pane-rows, then toc-look; dir-entry-roles, then dir-classes;
middle-cut beside them; dir-tree-look needs pane-rows, dir-entry-roles,
dir-classes and middle-cut; dir-wrap and dir-path-in-status after it.

Total: 31 pts (29 before tui-12-mutants, 27 before dir-wrap-depth)
