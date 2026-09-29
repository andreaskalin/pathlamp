# Research: markless — fork, reuse, or build fresh

*Investigated 2026-09-27 by a research subagent. Method: cloned
https://github.com/jvanderberg/markless at HEAD (318917082, "Release
v0.9.29") and read the source; metadata from `gh` and the crates.io API.
Shallow clones of termimad, tui-markdown, md-tui and mdcat were read for
the survey. Statements marked "inference" were not tested by running
code.*

## Conclusion

**Build fresh on the same crates, borrowing markless's look and selected
functions under MIT with attribution.** Do not fork, and do not depend
on the `markless` crate.

## 1. License, author, activity

| Item | Fact |
|---|---|
| License | MIT (`LICENSE`: "Copyright (c) 2026 Josh V"; `Cargo.toml` `license = "MIT"`) |
| Author | Josh Vanderberg (`jvanderberg`) |
| Latest version | v0.9.29, released 2026-05-17 (GitHub release and crates.io) |
| History | 89 commits; first 2026-02-04, last 2026-05-17 |
| Commits per month | Feb 67, Mar 13, Apr 1, May 8, none since |
| Contributors (git authors) | Josh Vanderberg (74 under two names), "Claude" 9, "Sprite" 3, Hari Bhaskaran 2, TimofeyK 1 |
| Popularity | 232 stars, 17 forks, 1,572 crates.io downloads |

Responsiveness was fast until mid-May 2026 and has been absent since:

- 5 open issues, all with zero comments: #62 (2026-05-19), #64, #66,
  #67, #68.
- 2 open PRs unattended: #63 (2026-07-12, code block border
  misalignment with full-width chars) and #65 (2026-08-03, stdin
  support).
- Several external PRs were closed unmerged and reimplemented by the
  author (#18, #36, #41, #49, #50, #52).

The project is heavily AI-assisted (`CLAUDE.md`, `AGENTS.md`, "Claude"
commits). Treat it as single-maintainer and currently dormant.

## 2. Dependency stack

Versions from `Cargo.toml` / `Cargo.lock`; licenses from crates.io.

| Purpose | Crate | Locked version | License |
|---|---|---|---|
| TUI | ratatui | 0.30.0 | MIT |
| Terminal, keyboard, mouse | crossterm | 0.29.0 | MIT |
| Markdown parsing | comrak (default-features off, `shortcodes`) | 0.31.0 (latest is 0.55.0) | BSD-2-Clause |
| Syntax highlighting | syntect (`default-fancy`) | 5.3.0 | MIT |
| Images | ratatui-image | 10.0.6 | MIT |
| Images | image | 0.25.9 | MIT OR Apache-2.0 |
| Mermaid | mermaid-rs-renderer | 0.2.0 | MIT |
| SVG rasterizing | resvg | 0.44.0 | Apache-2.0 OR MIT |
| Math | typst / typst-svg / typst-assets | 0.14.x | Apache-2.0 (typst; the other two not checked) |
| Math | mitex | 0.2.4 | Apache-2.0 |
| Math | unicodeit | 0.2.0 | MIT AND LPPL-1.3c |
| File watching | notify | 7.0.0 | CC0-1.0 |
| Editor buffer | ropey | 1.6.1 | MIT OR Apache-2.0 |
| CSV tables | csv | 1.4.0 | Unlicense/MIT |
| Width | unicode-width | 0.2.0 | MIT OR Apache-2.0 |
| CLI | clap | 4.5.56 | MIT OR Apache-2.0 |

- **Not used:** pulldown-cmark, tree-sitter. `two-face` is in the
  lockfile only as a transitive dependency of typst.
- **Clipboard:** no crate. Spawns `pbcopy` on macOS, otherwise writes an
  OSC 52 sequence (`src/app/effects.rs:712-745`). No xclip or wl-copy
  path.
- **Mouse:** crossterm `EnableMouseCapture`, toggled by
  `--no-mouse-select` (PR #45).
- **Edit mode:** a home-grown editor on ropey (`src/editor/buffer.rs`,
  935 lines), plus `--editor <cmd>` for an external editor.
- **Image protocols:** Kitty, Sixel, iTerm2 and half-block, through
  ratatui-image. The `sixel` and `kitty` cargo features are empty.
- **Weight:** typst, resvg, the mermaid renderer and ratatui-image are
  all unconditional dependencies, with no feature gates.

## 3. Architecture

Layout under `src/`:

- `app/` — Elm-style model, update, input, effects, event loop
- `document/` — `parser.rs`, `types.rs`, `mod.rs`
- `ui/` — render, style, viewport, images, overlays, status
- `highlight/`, `image/`, `editor/`, `search/`, `watcher/`
- `math.rs`, `mermaid.rs`, `svg.rs`, `config.rs`, `term_query.rs`,
  `perf.rs`

**Size:** 21,730 lines of Rust in `src/`, tests included. `parser.rs`
is 4,263 lines, of which about 1,900 are tests. `app/tests.rs` is 3,849
and `ui/tests.rs` 1,246.

**Tests:** 655 `#[test]` functions, mostly inline unit tests. UI tests
use ratatui `TestBackend`; one proptest block (viewport), two criterion
benches, one integration test file. No snapshot testing. CI runs fmt,
clippy with `-D warnings`, and tests.

**Document model** (`src/document/types.rs`): parsing and layout are one
pass. `process_node` walks the comrak AST and emits a flat
`Vec<RenderedLine>` already wrapped to the given width. Alongside it sit
side tables: `headings`, `links`, `images`, `footnotes`, `code_blocks`.

- `RenderedLine` = content string + `LineType` + `Vec<InlineSpan>`. The
  types are ratatui-independent.
- There is no intermediate block tree.
- Resize re-parses the whole document (`Model::reparse_document`,
  `src/app/model.rs:628`).
- `RenderedLine.source_range` exists but is never set, so there is no
  mapping from rendered lines back to source.

**Separability:** a lib target exists (`src/lib.rs`, all modules `pub`,
published in the `markless` crate), but it is not designed as a library.

- `document` depends on `highlight`, math and mermaid.
- `highlight` uses process-global state (a `OnceLock` theme and a global
  background mode).
- `Document::from_parsed` is `pub(crate)`.
- No API stability is promised.

**Source-code files** are displayed by wrapping the file in a markdown
fence: `` format!("```{language}\n{content}\n```") ``
(`src/document/mod.rs:28`). Inference, not tested: a source file
containing a line that starts with a fence would end the block early.
There are no line numbers.

## 4. Known limitations

| Limitation | Status | Evidence |
|---|---|---|
| Links limited to 1-9 | Verified | `open_visible_links` does `visible.truncate(9)`; keys `'1'..='9'` (`effects.rs:136`, `input.rs:256`). No issue filed. |
| Wide tables are cut off | Verified | Column width is the max cell width with no shrinking; the `Paragraph` has no wrap, so ratatui clips. Issue #54 asked for horizontal scrolling and was declined: "that would be a bit too complex". |
| Wide code blocks are clipped | Verified | Issue #55 / PR #57: the missing right `│` is the intended cue. |
| No navigation history / back | Verified | No history or stack anywhere in `src`; following a local link calls `load_file` directly. No issue filed. |
| No Ctrl-Z suspend | Verified | No SIGTSTP or Ctrl-Z handling. No issue filed. |
| No search in TOC / dir pane | Verified | `/` always searches the document. |
| Search is coarse | Verified | Line-level, case-insensitive substring. `PrevMatch` exists as a message but has no key binding; Enter is next only. Highlighting needs 3+ characters. |
| Directory pane | Verified | Reuses the TOC pane. Single flat directory, not a tree. Hides dotfiles unconditionally. Dirs first, case-insensitive sort. `..` entry. No filter. |
| Heading TOC collapse/expand | Verified no-op | `TocCollapse`/`TocExpand` act only in browse mode, despite the README. |
| Selection / copy | Verified | Mouse only, whole lines only, copies on release. No keyboard selection. Issue #43 (native terminal selection blocked) led to `--no-mouse-select`. |
| Link positions | Verified | `LinkRef` holds `{text, url, line}` with no column. Click hit-testing re-finds the link text by substring search in the rendered line (`link_at_column`, `input.rs`), which is fragile with duplicate text. |

## 5. How it renders tables, wrapping, and code blocks

This section is the visual spec to match.

**Tables** (`render_table`, `collect_table_rows`, `render_table_row`,
`render_table_inner_divider`; `parser.rs:1341-1504`):

- No outer border.
- Each cell is padded with one space either side; columns are separated
  by `│`.
- One divider under the header only, built from `─` and `┼`.
- Alignment is honoured per column.
- Default style, with inline styles kept inside cells.
- CSV reuses the same path.

**Wrapping** (`wrap_spans`, `parser.rs:1908`): greedy word wrap over
styled tokens.

- Measured with unicode-width.
- Takes `prefix_first` / `prefix_next` to produce hanging indents for
  lists and blockquotes.
- Drops leading whitespace on wrapped lines.
- Long words are not broken.

**Headings:** the literal `#` prefix is kept, with two blank lines above
and one below. Colours (`src/ui/style.rs`):

| Level | Dark-background colour | Modifiers |
|---|---|---|
| H1 | cyan | bold, underlined |
| H2 | green | bold |
| H3 | yellow | bold |
| H4 | blue | bold |
| H5 | magenta | bold |

**Other inline styles:** inline code is bold red; links are underlined
light blue; the horizontal rule is a short `─────`.

**Code blocks** (`emit_code_block`, `parser.rs:945`):

- Frame: `┌ lang ───┐`, body lines `│ code   │`, then `└───┘`.
- Width is the longest line plus 3 columns of right padding.
- The frame uses the terminal width, not `--wrap-width`.

**Highlighting** (`highlight_code`, `src/highlight/mod.rs`):

- Lazy: `ensure_highlight_for_range` highlights only blocks near the
  viewport.
- syntect `HighlightLines`, with `\n` re-appended to each line.
- Foreground colour only, never background.
- Foreground is post-processed by `adjust_fg_for_background`: on dark
  backgrounds luma is compressed toward 175 at ratio 0.45; on light
  backgrounds bright colours are scaled by 0.42.
- Falls back to xterm-256 when truecolor is not detected.
- Theme preference starts with "Monokai Extended". Inference, not run:
  syntect's bundled themes do not include it, so the effective themes
  are "Solarized (dark)" and "InspiredGitHub".

## 6. Assessment: what a fork would inherit

1. The flat pre-wrapped line model with no source mapping and no link
   columns. This blocks precise link navigation, character-level
   selection, table reflow and horizontal scrolling.
2. Source files as fenced markdown, which is wrong for a code-first
   tool.
3. A TOC pane overloaded as the directory browser.
4. About 2,000 lines of editor, math, mermaid and typst not needed in a
   read-only viewer, plus their compile time and binary size.
5. comrak pinned 24 minor versions behind.
6. Global highlight state.
7. A dormant upstream, so no benefit from staying mergeable.

Depending on the crate is not advisable: unstable API, heavy mandatory
dependencies.

**Worth porting nearly verbatim (MIT, with attribution):** `wrap_spans`,
the table and code-frame renderers, `style.rs`,
`adjust_fg_for_background`, the OSC 52 copy, and `term_query.rs`
(OSC 11). Its 113 parser tests make a good behavioural spec.

## 7. Alternatives for the rendering layer

| Project | License | State | Wide tables | Link positions |
|---|---|---|---|---|
| termimad 0.35.5 | MIT | Active (pushed 2026-09-23), 1,232 stars | Yes: `TblFit` shrinks columns and wraps cells; drops columns if extremely narrow (`src/tbl.rs`) | No. README lists links as unsupported. Uses its own minimad parser, not CommonMark; crossterm-based, not ratatui. |
| pulldown-cmark-mdcat 2.17.0 | MPL-2.0 AND Apache-2.0 | Original `swsnr/mdcat` archived; crates now published from `BIRSAx2/mdcat`, active | Yes per CHANGELOG 2.14.0 (proportional shrink plus word wrap). The README still lists cell wrapping as unsupported, so the two conflict. | No. Streams ANSI to a writer (`push_tty`) with OSC 8 links. Not suited to a scrolling TUI. |
| tui-markdown 0.3.10 | MIT OR Apache-2.0 | Active (2026-09-25), 117 stars; pulldown-cmark 0.13, ratatui-core, optional syntect | Yes, opt-in via `Options::table_width(w)` | No. Returns ratatui `Text`; links are rendered as `label (URL)`. About 860 lines. |
| md-tui 0.10.4 | AGPL-3.0-or-later | Active, 553 stars; pest parser, tree-sitter highlighting | Yes, wraps cells (`transform_table`, `wrap_table_cell`) | Internal link-select mode; has a `lib.rs` but is app-shaped. The license makes code reuse unattractive unless codeless is AGPL. |
| glow v3.0.0 / glamour v2.0.1 (Go) | MIT | Active, 27.5k stars | Yes: lipgloss table with `Width(width).Wrap(true)` | Could not verify a position API. Comparison only. |
| frogmouth 0.9.1 (Python/Textual) | MIT | Stale: last release 2023-11, last push 2024-08 | Could not verify | Has back/forward history and bookmarks per its README (not verified in code). UX reference only. |

None of the Rust libraries exposes link positions, so link navigation
needs an own layout pass whichever way we go. tui-markdown is the
closest permissively licensed drop-in; termimad has the best table
fitting algorithm to study.

## Sources

- https://github.com/jvanderberg/markless (issues #43, #54, #55; PRs
  #45, #57, #63, #65)
- https://crates.io/crates/markless
- https://github.com/Canop/termimad
- https://github.com/joshka/tui-markdown
- https://github.com/henriklovhaug/md-tui
- https://github.com/BIRSAx2/mdcat and https://github.com/swsnr/mdcat
- https://github.com/charmbracelet/glow and
  https://github.com/charmbracelet/glamour
- https://github.com/Textualize/frogmouth
- crates.io API for each crate's license and version
