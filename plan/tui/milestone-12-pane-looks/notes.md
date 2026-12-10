# Milestone 12 — notes

## Design review (Fable, 2026-12-05)

Asked for by Andreas after comparing codeless's toc and directory
panes with markless's: "the toc pane looks fairly neat, the folder pane
is horrific"; "it looks like an old unformatted link page"; "no
underline for starters"; wrap or clip long names, perhaps reusing the
table line-break toggle.

**Why the directory pane looks as it does.** `tree_document`
(`crates/codeless-nav/src/directory.rs`) makes each entry one line
whose whole text, indentation included, is one link span; the theme's
`link` class (bright blue, underlined in `dark.toml`) then draws every
row alike, indentation underlined too. Folders differ from files only
by a trailing `/`; nothing shows whether a folder is open; the cursor
row has the `cursor.line` overlay only; ` [error: …]` sits inside the
link; a long name is cut at the pane's edge with no mark. The same
document shown in the document area (codeless started on a directory)
looks the same.

**Why the toc and the directory pane draw differently.** P29: the
directory pane shows a session document (`dir.*` act on it, the session
cursor moves in it, scripts read it), so it draws the document's laid
out runs; the toc lists what the client fetched (`doc.outline`) and
builds its rows itself. The history pane builds rows as the toc does.
So the toc and history drawers duplicate the row work (size guard,
blank row, cursor overlay, clipping) and each replaces only control
characters, where `codeless_text::sanitise` also handles bidi controls
and tag characters (HANDOFF's "known, not yet a story" item for
codeless-tui's own lists).

**Looks considered.**

* **A, quiet tree (taken):** the toc's rows; classes for folder, file,
  hidden, error; no underline, no guides.
* **B, with guide lines** (`│` per level, `|` in Ascii): easier to
  follow in deep trees, but more ink in a narrow pane and different
  from the toc. Not now; reconsider if deep trees prove hard to read.
* **C, detail column:** A plus a dim size or date column when
  `dir.sort` is by size or time. Later (backlog), not in this
  milestone.

**Long names.** End clip (the toc's) hides the end that tells
`…parser.rs` from `…printer.rs`; always wrapping makes rows jump;
horizontal scroll shows the indent or the tail, not both. Taken: a
middle cut by default, `view.wrap` as the opt-in (the directory is the
current document while the pane has focus, and `view.wrap` outside a
table or code block already means the whole document, so no new
command or key), and the full path of the cursor's entry in the status
line. The toc keeps its end cut, marked with `…`.

**Later, not in this milestone:** the size/date column (C); the
results list in the same look (it is a document-area view today; the
`results` pane body is not drawn by `pane::draw`).

## Mutants, 2026-12-07

Run on `main` at 9c665818 (in the `verify-main` worktree), `-j 2`, an
empty `XDG_CONFIG_HOME`; the milestone's code found as for git 1 (the
nine story branches' own commits, `git blame` at HEAD). codeless-core
ran with `--features tree-sitter`, skipping `fs_root.rs`'s
working-directory test (the copy has no `.git`).

| crate | found | caught | missed | unviable |
|---|---|---|---|---|
| codeless-text | 42 | 39 | 3 | 0 |
| codeless-theme | 5 | 5 | 0 | 0 |
| codeless-nav | 16 | 9 | 0 | 7 |
| codeless-layout | 12 | 11 | 1 | 0 |
| codeless-core | 4 | 2 | 0 | 2 |
| codeless-tui | 78 | 72 | 6 | 0 |
| codeless-model | 0 | | | |

The 10 survivors: `cut.rs`'s `cut_middle` at the edges of the
extension rule, `directory.rs`'s laid-out `children`, the early return
of the panes' `draw` (`pane_rows.rs`, `dir_pane.rs`), `mark_cut` with a
wide character, and the history pane's current entry. Story
tui-12-mutants adds their tests; the milestone is ticked after it and
the demo.

## Demo, 2026-12-10

Andreas ran the milestone demo on a release build of `main` 0c6682b3
(section 1 of that day's demo file): the directory pane on `crates/`
(bold folders with arrows, plain files, dim dotfiles, no underline),
the status line following the cursor, `dir.expand` from the prompt, a
long name cut in the middle, `W` wrapping and `view.wrap` from `ctl`,
and the table of contents of `docs/architecture.md`. "demo 1 ok".
Milestone ticked.
