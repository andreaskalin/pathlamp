# Architecture

Status: proposed 2026-09-27 (Claude, planning session). This document
and `command-api.md` are the project's **contracts**. Stories implement
them; they do not extend them (see `execution-guide.md`).

Evidence for the choices below is in `research/`.

## What pathlamp is

A read-only terminal viewer and navigator for markdown and source code:
`less` for the age of agentic coding, where the human mostly reads.
Useful with zero configuration, configurable when wanted, scriptable
from any language.

It is **not** an editor, a terminal, a multiplexer, an ssh client or an
IDE. It hands off to those.

## Principles

1. **Navigation first.** Every design question is settled in favour of
   moving through material quickly and getting back to where you were.
2. **Read-only.** No buffer is ever written to disk. Editing is a
   handoff to an external program (`$EDITOR`), or later a plugin.
3. **One command API for everything.** Keys, the command prompt,
   scripts, tests and the web client all call the same named commands.
   There is no embedded scripting language; scripts are external
   programs in any language.
4. **Inside-out.** Pure library → command → CLI → key binding and
   widget. A feature is tested at the command level before it has a UI.
5. **Semantic model, client-side layout.** The core knows blocks, spans
   and links. It does not know rows and columns. Each client lays out
   for its own surface.
6. **Progressive enhancement.** Every terminal capability is optional
   and has a fallback. The keymap is complete using unmodified keys.
7. **One thing well.** Each crate has one responsibility and a narrow
   interface. Where a good external tool exists (git, ctags, language
   servers, kitty remote control), invoke it; do not reimplement it.
8. **Strict licence hygiene.** Enforced by tooling, not by memory.

## Process model

One process. `pathlamp FILE` starts the core and the terminal UI
together, and opens a control socket.

```
            ┌──────────────────────── pathlamp process ───────────────────────┐
 keys  ───► │ input thread ─┐                                                 │
 socket ──► │ conn threads ─┤                       ┌────────────┐            │
 signals ─► │ signal thread ┼─► event channel ────► │ main loop  │            │
 fs watch ► │ watch thread ─┤                       │  Session   │──► TUI     │
 workers ─► │ worker pool ──┘                       │ dispatcher │   render   │
            │                                       └────────────┘            │
            └─────────────────────────────────────────────────────────────────┘
```

- The **main thread owns all state** (`Session`) and runs the
  dispatcher. The main loop lives in `pathlamp-core`; the terminal UI
  and the virtual client plug into it as front ends. Commands execute one at a time, in arrival order.
  Behaviour is therefore deterministic and testable without locks.
- Everything else is a thread that sends events into one channel:
  terminal input, socket connections, signals, file watching, workers.
- **The terminal's focus reports** are events of the loop too. The loop
  compares when the focus came with when a mouse button was pressed: a
  press within 100 ms only brought the reader back, and the front end is
  told so. Both times are those at which the terminal's bytes were read.
- **Long-running work** (project search, indexing, language servers)
  runs on workers. The command returns a job handle at once; progress
  and results arrive as events. No command may block the main loop for
  longer than a frame.
- **A search in the open document** runs on a worker that is not a job:
  nobody gets a handle. A turn of the loop waits for it a few
  milliseconds, so an ordinary search is answered in the same frame;
  otherwise the loop goes on, a key that needs the answer is put back
  until it is there, and the keys after it wait behind it. A request
  over the socket gets the finished answer, and the loop waits for it.
- **No async runtime in v1.** Standard threads and channels. Revisit
  when the LSP client arrives; it can own a runtime inside its own
  thread without changing this model.

Modes of the one binary:

| Invocation | Core | UI | Socket |
|---|---|---|---|
| `pathlamp FILE` | yes | terminal UI | yes (unless `--no-socket`) |
| `pathlamp serve --headless` | yes | virtual client | yes |
| `pathlamp run CMD …` | yes, transient | none | no |
| `pathlamp ctl CMD …` | no (client only) | none | connects |
| `pathlamp render FILE` | yes, transient | none, writes to stdout | no |
| `pathlamp caps` | no | none; prints what `term.caps` reports, readably | no |
| stdout is not a tty, or `TERM=dumb` | same as `render` | | |

## Crates

A Cargo workspace under `crates/`. Dependencies point downwards only.

| Crate | Responsibility | May depend on |
|---|---|---|
| `pathlamp-platform` | Everything that differs between operating systems: signals, the controlling terminal, clipboard programs, the local IPC endpoint (Unix socket or named pipe), runtime and state directories, the canonical path of a file in the form the system's people write, opening a file in its program (`xdg-open`, `open`; on Windows the shell's `open`, `ShellExecuteW`, with no command line) | — |
| `pathlamp-text` | Text store: lossy UTF-8, line index, offset ↔ line/col, graphemes, display width, tab expansion, control-character sanitising | — |
| `pathlamp-model` | Document model types: blocks, spans, links, anchors, token classes. Serialisable. No I/O. | text |
| `pathlamp-markdown` | Markdown → model | model |
| `pathlamp-source` | Source and plain text → model; language detection | model |
| `pathlamp-highlight` | `Highlighter` trait and the syntect implementation; produces token classes, never colours. Symbols of a text from the highlighter's scopes, by rule files (the scope tier, P50): raw scopes never leave this crate | model |
| `pathlamp-theme` | Element and token classes → abstract styles | model |
| `pathlamp-data` | Formatted data: JSON, JSON Lines and XML text into rows that each show a range of the text, the nesting depth of every line, and the keys and elements for an outline. Pure: no I/O, no model, no width (code 6, P97) | — |
| `pathlamp-draw` | The source of a diagram, a width and a glyph set → rows of text whose runs have a role (node, edge, label, group), or the reason why not; the TeX of a formula → an SVG of outlines with its size in em, or the reason why not; such an SVG, the size of a cell, a colour and the columns there are → a PNG padded to whole cells, or for a line of text one that is a row high with the formula on the line's baseline; the bytes of an image file (PNG, JPEG, GIF, WebP), its turn of EXIF and a box in pixels → a PNG that fits the box, within limits of size and memory, or the reason why not. Its cargo feature `pictures` has the formulas, the bitmaps and the images; without it they are `unsupported`. The only crate that names a drawing library or a decoder of images. Pure: no I/O, no model, no colours (P120) | text |
| `pathlamp-layout` | Model + width + glyph set → laid-out lines with a position map; wrapping, lists, code frames, tables, formatted data, drawings | model, text, data, draw (the rows of a drawing) |
| `pathlamp-fs` | Directory listing, file classification, ignore rules, watching, resolving a link target to a file and the project root | platform (the canonical path in the form the system's people write) |
| `pathlamp-nav` | Locations, history, marks, link resolution, per-directory cursor memory, breadcrumbs | model, fs, text |
| `pathlamp-search` | In-document matching, project search, fuzzy matching | text, fs, platform (to write its history privately) |
| `pathlamp-command` | Command registry, dispatcher, parameter schemas, errors, event bus | — |
| `pathlamp-config` | Options registry, TOML loading, profile layering | command |
| `pathlamp-keymap` | Key notation, sequences, contexts, layered resolution | `pathlamp-command` (the nearest known name, for a misspelt context, key or modifier) |
| `pathlamp-core` | `Session`: wires the libraries above into registered commands | all of the above, and ext (P69) |
| `pathlamp-rpc` | Wire framing, socket server, client | command, platform, text |
| `pathlamp-ext` | User commands as external programs, hooks, the editor table, the open-with rules, and the calls and templates of a send | command, text |
| `pathlamp-term` | Capabilities, queries, style degradation, terminal lifecycle, clipboard and hyperlink output | theme, platform, text |
| `pathlamp-tui` | The terminal front-end | core, keymap, term, layout, theme, nav, text (to sanitise what a pane draws itself, tui 12 pane-rows), data (the text a copy of a formatted view shows, code 6), platform (to start the program the reader configured for external URLs; P44) |
| `pathlamp` | The binary: argument parsing and mode selection | everything |
| `xtask` | Developer tasks (`cargo xtask ci`) | — |

Later tracks add four crates without changing the ones above:

| Crate | Responsibility | May depend on |
|---|---|---|
| `pathlamp-index` | The symbol index and its cache; the symbol source interface (the scope tier through `pathlamp-highlight`; tree-sitter grammars and queries behind the cargo feature `tree-sitter`); ranking; the provider interface; readers for external indexes | model, text, fs, highlight, platform (to write its cache privately) |
| `pathlamp-lsp` | The language server client, as one more symbol provider | index |
| `pathlamp-git` | Parsing git's output into `blame` and `diff` documents, and the argument list of each git call as data. Pure: it starts no program; `pathlamp-core` runs git through `pathlamp-platform`'s spawn (P82) | model, text |
| `pathlamp-web` | The web client: a separate program that talks to a session over the socket | rpc |

`pathlamp-core` gains a dependency on index, lsp and git. It never
depends on `pathlamp-web`, and `pathlamp-web` depends on nothing of the
core but the wire protocol.

Rules:

- **Client-side commands are registered by the client.** `term.*`
  (and later client-owned `view.*`) need the terminal crate, which
  `pathlamp-core` may not depend on. The client registers them into
  the session through `Session::with_extensions`, before the
  self-description is built, so they are commands like any other.
- **Socket traffic reaches the main loop as lines.** `pathlamp-rpc`
  hands each received line, with a reply channel, to a sink the binary
  supplies; the main loop runs it through the core's wire layer. So
  `pathlamp-rpc` depends on neither the core nor the terminal UI.
- **Composition across domains happens in `pathlamp-core`.** A domain
  crate never reaches into another domain. When search results must
  become a document, or a search scope needs the list of visited files,
  the command handler in `pathlamp-core` fetches from one crate and
  hands to the other. Domain crates exchange plain data: paths, text,
  ranges.
- **Pure crates do no I/O**: text, model, markdown, source, highlight,
  theme, layout, keymap, git, data, draw. They take data and return data.
- **Only `pathlamp-term` writes escape sequences.**
- **Only `pathlamp-platform` contains `cfg(unix)` / `cfg(windows)`.**
  It is a separate crate so that `pathlamp ctl`, which needs the IPC
  endpoint, does not pull in the terminal stack. Its modules have
  owners: `ipc` and `dirs` belong to the core track; `signals`, `tty`
  and `clipboard` to the terminal track.
- **Only `pathlamp-tui` depends on ratatui**, and only `pathlamp-tui`
  and `pathlamp-term` on crossterm. A ratatui breaking release touches one
  crate.
- **No C dependencies** in the build without default features
  (`--no-default-features`), so a static musl binary stays trivial.
  The one exception is the cargo feature `tree-sitter`, which compiles
  generated C grammars (D7, P50, P81). It is a default feature, so
  `cargo install` and the release binaries have it; nothing the build
  without it does depends on it.
- **The cargo feature `pictures`** has what draws formulas and pictures, in
  Rust without C. It is in `pathlamp-draw`, `-core`, `-tui` and the binary,
  and a default feature of the binary only, as `tree-sitter` is. Without it
  a formula is shown as its source.

## Document model

A document is a tree of **blocks** containing **spans**.

```
Document
├─ id, kind, path, revision, front_matter?  (source range of a leading --- block; never a block)
├─ language?                      (a `source` document's detected language, a lower-case name; absent when none was detected)
├─ tab_width?                     (the tab width the file's `.editorconfig` gives it, 1 to 16; absent when none does, and the client then uses the option `tabs.width`; P49)
├─ parse_failed?                  (true when the markdown parser panicked on the text: the document is then of the kind `text`)
├─ text: TextStore                 (the file's content; escaped in JSON, sanitised as raw text)
└─ blocks: [Block]
     Block { id, kind, source: Range, children | spans | rows, entry? }
        kind: heading(level) | paragraph | list(ordered, start, tight)
            | item(task?) | quote | alert(kind) | code(lang, fence)
            | table(alignments, widths) | rule | image | html | footnote(label) | line
            | math(tex, fence?)
     Span  { kind, source: Range, text, class?, style?, link?, tex?, children }
        style: { fg?, bg?, bold, dim, italic, underline, strike, reverse }   (only from input that carried colour, P58)
        kind: text | emphasis | strong | strike | code | link | image
            | break | token | math
     Link  { id, target, title, kind }
        kind: explicit | reference | autolink | footnote | anchor
            | implicit-path | implicit-symbol
```

- **Document kinds**: `markdown`, `source`, `text`, `table`,
  `directory`, `results`, `help` (generated, markdown blocks; P43; a `results` document's line links take the element class `results.link`, which the built-in themes draw without underline), `blame` (a file with its blame gutter, one `line` block a line; git 1), `diff` (a unified diff, one `line` block a diff line: a hunk line is a marker span `diff.added.marker`, `diff.removed.marker` or `diff.context.marker` and a code span `diff.added`, `diff.removed` or `diff.context`; a header line one `diff.meta` span, an `@@` line one `diff.hunk` span; `git.diff` and `git.show`; git 2). A `table` document
  is a delimited file (CSV, TSV): one table block. A directory listing and a search
  result list are documents, so history, marks, search and selection
  work in them without special cases.
- **No text ends the program.** `pathlamp_markdown::parse` catches a panic of the
  parser and gives the text as a document of the kind `text`, with
  `parse_failed`; a client says so on its message line. While a thread parses,
  `pathlamp_markdown::is_parsing` is true there, and the program's panic hooks
  neither print nor keep the message. So it is with a formula:
  `pathlamp_draw::is_drawing` is true while a library draws it.
- **Every block and link has a stable id** within a revision. Ids are
  index paths (`b3.1.2`, `l17`), so they are reproducible.
- **A formula is `math`.** The span kind `math`, class `math.inline`, is a
  formula within text: `$…$`, `` $`…`$ ``, or a `$$…$$` with something beside it.
  The block kind `math`, class `math.block`, is a `$$…$$` alone in its paragraph,
  or a `math` fence, which has its `fence`. Both carry the formula in `tex`,
  without its marks. What is written, the marks included, is in leaf spans
  (`text`, `break`), the span's `children` or the block's `spans`: nothing within
  a formula is markdown. Layout shows a formula that is not drawn as it is
  written.
- **Nesting has a limit on a line, and no text is lost by it.** At most 16 marks of a
  line (`>`, a list item's, `[^a]:`) open or go on with blocks, and at most 48
  levels, where two columns of indent before a mark count as one. The first mark
  past either is text, and so is the rest of the line, shown as it is written; as any
  text, it can be part of a link definition, which is not shown.
  Layout leaves text at least 8 columns, or half of the width if that is less: what
  the outermost blocks would draw before it is left out where there is no room.
- **TeX has its colours where it is shown as source.** The TeX of a formula has the
  token classes of LaTeX, by the document's highlighting job, over `math.block`
  and `math.inline`, which its marks keep.
- **Which dollar signs are a formula's.** An opening one does not follow a letter
  or a digit, and a closing one is not followed by a letter, a digit, `{` or `(`,
  so prices and shell variables are none. A letter or a digit two cells wide does
  not count, since Chinese, Japanese and Korean set no space there. What stands
  beside a sign is a whole grapheme, a letter with its marks. What is within a
  formula does not begin with `)`, `}`, `"` or `'`, nor end with `(`, `{` or `"`
  that no backslash escapes, or with a `'` after a blank: a sign in quotes or
  brackets is meant as a sign (`"$@" or "$*"`, `($) and ($)`). A
  `$…$` has no blank or line end just inside its signs. A `$$…$$` has one only when
  it begins a line and ends one, or fills its heading or table cell: `kill $$ and
  $$` is none. What fails this is ordinary text, as is any formula in code, and as
  is what cannot be read as a formula without a loss of text round it.
- **Spans nest.** `emphasis`, `strong`, `strike`, `link` and `image` are
  containers: their `children` hold the spans inside them and their
  own `text` is empty. An image's children are its alt text as leaf spans
  (`text`, `code`, `break`), without the markup in it: no container and no
  link among them; the whole alt text is its link's `title`. Leaf spans (`text`, `code`, `break`, `token`)
  carry the text. A `break` says whether it is `hard`; a soft break is
  a line ending that layout joins as a space unless `view.join_lines`
  is off (tui 8, join-soft-breaks), except in an image's alt text, where
  it always ends the line.
- **Every block and span carries its source range.** Layout keeps a map
  in both directions between source ranges and screen cells. This is
  what markless lacks, and what makes precise link hit-testing,
  character-level selection, table reflow and search highlighting
  possible.
- **Styling is by class** (`heading.1`, `code.inline`, `token.keyword`).
  Colours exist only in themes, and in input that carried them: a
  span's `style` holds the SGR colours and attributes of coloured
  input, merged over its class's theme style by the client and
  degraded by `pathlamp-term` like any other (P58).
- **A source file is not a fenced code block.** It is a document of
  `line` blocks with `token` spans, with line numbers as a layout
  option. A `line` block longer than the option
  `source.long_line_threshold` (bytes) has `guarded: true`, absent
  otherwise: it is never given to the highlighter, and a client can
  say so without measuring the line (P49).
  A `token` span carries a `link` only in a markdown document shown as it is
  written (Layout).
- **A directory entry says what it is.** Each `line` block of a
  `directory` document (one entry; an expanded folder's entries are
  its `children`) carries `entry`: `{ role, depth, expanded?,
  hidden?, error? }`. `role` is `directory` (a directory or a link to
  one: it sorts and expands as one), `symlink` (any other link,
  dangling ones included) or `file` (everything else); `depth` is 0
  for the listed directory's own entries; `expanded` is true for an
  open folder and absent otherwise; `hidden` is true for a dotfile
  (what `dir.toggle_hidden` hides) and absent otherwise; `error` is the message of an
  entry that could not be read or listed, absent otherwise. The
  block's link span covers the name only, with a folder's trailing
  `/`; the indent and the error message are plain spans, and the
  document's text is as before (P89, tui 12). A client draws the
  entry from `entry`, never from its text, which a file name can
  imitate.

### Links come from providers

`doc.links` does not know where links come from. It collects them from
registered **link providers** and, when asked to check them, passes
each to the registered **link resolver**.

| Extension point | Registered by | Gives |
|---|---|---|
| Link provider | markdown | The links written in the document |
| Link provider | navigation | File names and `path:line` in prose, verified |
| Link provider | code | Identifiers verified against the symbol index |
| Link resolver | navigation | Whether a target exists, and where it is |

So a track adds a kind of link by registering a provider, not by
editing another track's command.

The implicit links (`implicit-path`, `implicit-symbol`) are found off
the main loop, by a detection job per document and revision. The job
weaves what it found into its own copy of that revision, and the
session keeps the woven document beside the links and shares it with
the client, which shows it without copying it; a session without a
loop finds and weaves them in the calling thread. The document model
is the same with or without them: a woven link is the `link` of a
span (a text span cut around the name, or the inline code span that
is the name), numbered after the links written in the document.

### Positions

| Name | Meaning |
|---|---|
| `offset` | Byte offset into the decoded text, which is the file for valid UTF-8. The canonical internal position. Each invalid UTF-8 sequence becomes one U+FFFD, and the text store records its original byte offset and length. |
| `line`, `col` | 1-based line; 1-based column counted in Unicode scalar values. What users and other tools use (`file:12:5`). |
| `Pos` | `{ offset, line, col }`. The API always returns all three and accepts either form. |
| `Range` | `{ start: Pos, end: Pos }`, end exclusive. |
| `Location` | `{ path, pos, anchor?, view? }`. What history, marks, search hits and links point at. |

`anchor` is a hint for finding the place again after the file changed:
the nearest heading's slug and a short text snippet. Files change under
the viewer all the time in agentic work, so a location is re-anchored on
reload instead of trusted blindly.

`view` records what the client showed, `{ top_line, hscroll }`, so
"back" restores the screen and not just the cursor. `top_line` is a
1-based source line, not a screen row, so a location survives a resize.
`Location` lives in `pathlamp-model`.
Two optional numbers say where within that: `top_row`, the rows of
`top_line` above the screen (0 when left out), and `cursor_row`, the
cursor's row on the screen. They are of the client's layout: the core keeps
them and never reads them, and in a layout of another size or text they are
hints only, `pos` deciding the line (P107).

### Symbols

A symbol is a named thing a source file defines or uses. Every symbol
source (the scope tier, tree-sitter, an external index, a language
server) produces the one type, in `pathlamp-model` (P50):

```
Symbol { name, kind, role, location, extent?, level, stale? }
   kind:  module | class | interface | type | function | method
        | constant | variable | macro | section
   role:  definition | reference
```

- `kind` is one closed vocabulary for every source. `class` also
  covers struct, enum and union; `interface` also trait and protocol;
  `type` aliases and other named types; `module` also namespace and
  package; `section` a table of a TOML file or a section of an ini
  file. A source whose own kinds are richer maps them here (a
  tree-sitter `@definition.X` capture, LSP's `SymbolKind`); a kind
  outside the list is rejected, never passed through.
- `name` is the name as written. A Rust `impl` block is the one
  definition whose `name` is a label instead: `impl Point`,
  `impl Display for Point` (generics kept, comments left out), of
  kind `class`, its methods nested under it. Its type's name is not
  its `name`, so it is never a definition of that type (P80).
- `location.pos` is the start of the name, so a jump lands on it.
- `extent` is the range of the whole definition when the source knows
  it (tree-sitter, a language server); absent at the scope tier.
- `level` is 1 for a definition at the top of its file and the
  enclosing definition's level plus one when the source knows nesting;
  the scope tier gives 1 throughout. It is what the contents pane
  indents by, as it indents headings.
- `stale` is set only on a candidate from an external index (tier 2):
  true when the candidate's file was modified after the index recorded
  it, false when not, and absent when the index gives no time. It is
  computed per candidate, never once for an index; it flags an answer
  and never hides or re-ranks it. A results line of a stale candidate
  ends in ` (stale)`. Tier 1 candidates have no `stale`.

## Views and clients

- A **client** is a front-end attached to a session: the terminal UI,
  the virtual client in headless mode, later the web client.
- **View state belongs to a client**: size, scroll position, which panes
  are open, focus. The core never assumes rows and columns.
- **Navigation state belongs to the session**: open documents, the
  current location, history, marks, search state, per-directory cursor
  memory.
- **The current location** is the current document with the cursor
  `pos` and the `view`, in source terms. The client moves the cursor
  and reports it with `nav.update` (as a byte `offset`, exact even on
  a wrapped row), which pushes no history. Commands
  that move (`nav.*`, `mark.jump`, `dir.enter`, `dir.up`, `doc.open`)
  set it and raise its generation. After every dispatched command the
  client compares the generation and, if it changed, shows the current
  document at the location. So a jump made from a script moves the
  screen, and "the entry under the cursor" of a directory is the
  session's cursor. With several clients, the last report wins; two
  readers who want their own positions use two sessions, as with
  screen, tmux and zellij.
  `nav.update` itself does not raise the generation, so a client's own
  report never makes it redraw.
- The client draws the current document in the document area, except
  that a `directory` document is drawn in the directory pane while that
  pane is open; the document area then keeps showing the last file. A
  directory is current exactly while the directory pane has focus
  (`docs/decisions.md`, P29).
- The terminal UI is client 0, in-process. It registers its view
  commands in the same dispatcher, so `view.scroll` from a script and
  the `j` key take the same path.
- **Headless mode has a virtual client** with a configurable size. View
  commands work against it, and `view.render` returns the screen as
  text. This is what makes UI behaviour testable without a terminal.

## Layout

`pathlamp-layout` is a pure function:

```
layout(document, width, options, glyphs) -> Layout
Layout { lines: [Line], map: PositionMap }
Line   { runs: [Run { text, class, style?, link? }], source: Range, block: BlockId, picture? }
```

- The rows of a block share the runs that its containers draw before them;
  `Line::runs` is read as one list.
- A `line` block of a source or text document is laid out as the rows
  of formatted data when the options carry a plan
  (`LayoutOptions::format`, made by `pathlamp-data`): one value to a
  row, indented by depth, each row mapping to the part of the line it
  shows; a row never spans two source lines (code 6).
- `LayoutOptions::drawings` has by `DrawnId` (a block, and for a formula
  or an image within a paragraph the place of its span in the block) a drawing: `Text`,
  the rows of a diagram, or `Picture`, a size in cells and nothing else.
- A block with a picture is laid out as a room: as many rows as the picture
  has, with no frame and no fence, and one blank column at each side. Each such
  `Line` has `picture`: whose it is, the column the picture begins at, and which
  of its rows this is. The room's source is the whole block with its marks.
  Layout knows no pixels, bitmap or colour, so a picture that only looks
  different is no new layout.
- A `$$…$$` span of a paragraph that begins its line and ends one may have a
  picture too: the paragraph's text ends above the room and begins again below
  it, with no blank row between. The room's source is the formula's with its
  marks, not the paragraph's. Where no text is before it, its first row begins
  where the paragraph does, so that a link definition above it has a row, and
  a task's box is beside the picture; what is selected, copied or clicked there
  is the formula alone. Its `DrawnId` has the place of the span. What is
  said of a drawn block, of its selection, its source and its search, holds for
  such a formula alone and not for the paragraph round it.
- An image of a file may have a picture in the same way, when it is alone on its
  line in a paragraph (from its start or a break, to a break or its end), or all
  that a link there is of; the room's source is then the whole link. Any other
  image is its text, `[image: alt]`, whose added part has no source.
- Any other `math` span may have a picture one row high, in a paragraph, a
  heading, a table cell, a link or emphasis: it is then one unit of its line, blank, as
  wide as the picture, with no blank column of its own beside it, and never
  broken. `Line::inline` lists the pictures within a line: whose, the column and
  the width; `Line::picture` is for the rows of a room alone. One that is wider than a whole
  line there is laid out as its source. A table's column is never narrower than
  its widest picture, so a table may have to scroll sideways for it.
- A `code` block with rows of text in `LayoutOptions::drawings` (made by
  `pathlamp-draw`) is laid out as the rows of the drawing in the
  block's own frame; every row's source is the whole code of the block.
  Layout never draws: without an entry the block is laid out as its
  source. A drawing depends on the width, so the client asks for it again
  when the width changes, and shows the source until it has come.
  A block that a search has led into is left out of the entries, so its
  source shows the match, until the search is cleared.
- A markdown document is shown as it is written (`view.format`) by laying
  out another document of the same text, id, path and revision: kind
  `source`, language `markdown`, one `line` block to a source line. The core
  makes it and only the view holds it: outline, links, anchors, history and
  marks go on reading the session's document. Its `token` spans may carry a
  `link`, with the id the link has in the markdown document, and layout
  gives the id to the runs of that text.
  Its colours are those of the rendered view: the client paints the theme
  class of each heading, span and block by its place in the file, from the
  markdown document, and the tokens of the fences over them. No job colours
  markdown as it is written.
- A source line longer than 16 KiB is cut into pieces at grapheme
  boundaries (P98); a piece is laid out on its own, so a window inside
  a very long line costs what one piece does.
- A long table at the top level is cut between its rows. It is measured
  and planned once for a width (its columns are as wide as the whole
  table asks for), and its rows are laid out some at a time by that plan.
  `pathlamp render` and the viewer both do so: the viewer holds the rows
  near the screen, and plans the table again for another width.
- The look matches markless (see `research/markless.md`, section 5):
  heading prefixes and colours, framed code blocks, borderless tables.
- **Wide tables** use a cascade: natural widths → proportional shrink
  with wrapped cells → horizontal scroll with a frozen first column,
  its columns capped where the padding would be out of proportion to
  the file → record view for one row. Cell text is never discarded.
  The header scrolls away with the rows.
- Layout is incremental by block. A resize re-lays-out visible blocks
  first.

## Terminal

All terminal knowledge lives in `pathlamp-term`.

- Panics: `pathlamp-term` owns the panic hook. A panic message is
  sanitised like any text shown on one row; a panic on another thread
  while the terminal is entered writes nothing then, and its message is
  written after the terminal is left. Code that must run on a panic
  registers with `lifecycle::on_panic` instead of chaining a hook.
- One `Caps` struct: colour depth, italic, underline style,
  strikethrough, mouse, alternate screen, bracketed paste, OSC 52,
  OSC 8, unicode level, keyboard protocol, synchronised output, window
  title, pictures (`images`: `none` or `kitty`, the kitty graphics
  protocol) and the size of a cell in pixels (`cell_size`).
- Filled in order: user override → environment → terminal queries. The
  first frame renders from the environment; query replies upgrade it.
- `images` is `kitty` only when the terminal answered the graphics query
  and gave its cell size, both before the DA1 fence; no environment
  variable decides it. Nothing about pictures is asked in tmux or GNU
  screen, which show such a sequence as a title. The cell size is asked
  for again after a resize, since a new font size changes it.
- Styles are degraded once, where a theme style meets `Caps`.
- One restore routine serves quit, panic, suspend and the signals that
  end the process (SIGTERM, SIGHUP, SIGINT, SIGQUIT), and on Windows the
  console's events, which come to the signal thread as the signals they
  stand for. An end by a signal waits for a frame the terminal does not
  take: on a Unix until the terminal has taken nothing for 1.5 seconds,
  on Windows for two seconds in all, after which it gives the terminal
  back past the locks and nothing else is written. A terminal that takes
  less than about 700 bytes in a second counts as one that takes nothing.
- The window title (OSC 2) is an output of the terminal layer: written
  when it changes, never every frame; its text is sanitised (no control
  character, nothing that could end the sequence) and bounded. The
  reader's own title is pushed on xterm's title stack at start and
  popped by the restore routine, pushed again on resume. A tier without
  title support, or `view.title = false`, gets no title and no stack
  sequence.
- Pictures are written by `pathlamp-term` alone, with the kitty graphics
  protocol (`pathlamp_term::pictures`). A `Picture` is a PNG and its size
  in pixels, padded to whole cells by who made it; only base64 of it is
  written. A `Placement` is a picture, the cell of its top left corner and
  the part of it that is shown, in cells; a popup is cut out of a picture
  by placing the parts round it. A frame takes the whole list
  (`Frame::pictures`) and the difference from the frame before is written;
  a frame that does not give a list shows none. With `images` at `none`
  or no cell size nothing is written.
- A picture is sent over many turns of the loop: `pictures::send` writes
  for a few milliseconds at most, says whether more waits and when it wants
  to be called again. A frame that must change what is placed cuts off a
  picture half sent, which is sent again later. The restore routine deletes
  every picture; so does taking the terminal over again, before the
  alternate screen is entered.
- A rendered screen has beside its cells the rooms of the pictures that are
  seen; what is drawn over a room (a prompt, a finder, a message) is cut out of
  the picture, and no overlay knows of pictures. The virtual client has an engine
  of its own, so what a terminal would be sent can be tested.
- A drawn formula, as a drawn diagram, is selected and copied whole as its
  source, and shown as its source while a search has it open and by `=`. The
  selection and the cursor are shown at the room's two edge columns, not under
  the picture, whose ink would not be seen there. So is the focus of the link
  of an image: the edge columns are reversed on every row of the room, with the
  picture there or not yet.
- A picture within a line has no edge columns: where the selection or the cursor
  covers it, or it is in the link that has the focus, its cells are underlined.
- A formula within a line is set in TeX's text style, `$$x$$` too, and its picture
  is one row high. No terminal tells where the baseline of its letters is, so it
  is taken to be at one part of the cell's height, the same for every formula. One that
  does not fit above and below it stands up to an eighth of a cell higher, by as few pixels as
  give it the largest size, and is then made smaller if it must be; one that would have less than 0.7 of the
  size of the text has no picture and is its source. The picture does not depend on the width
  of the window or of a column: only the layout decides whether it has a place.
- The same TeX in a room and within a line are two pictures, of one colour. Those within the
  lines on the screen come together, with those in rooms, so the text moves once for them.
- Pictures are made for the size of a cell and for a colour, both the
  client's to tell the session; with another of either the old ones are not
  shown. The default foreground colour is asked for with the background
  (OSC 10): it is a formula's ink where the theme gives none or a named
  colour. With no answer the ink is a grey that suits the background. A
  colour that the theme gives in RGB is used as it is.
- After `fg` a terminal that shows pictures is asked with its cell size for its
  text colour and its background too, the background only where it was learnt by
  asking: they may have been changed meanwhile. A resize asks for the cell size alone.
- What a terminal answers is taken before the turn asks for drawings, so the
  turn of the answer starts the pictures: none waits for a key.
- The rows kept of a document's diagrams have a limit in bytes: 16 MB for one,
  32 MB for all, those on the screen first. A diagram past it is laid out as its
  source. `pathlamp render` has the same limits, in the order of the document,
  and passes over each that does not fit.
  `doc.draw` draws whatever the client had room for, and its job tells the rows;
  the viewer's own job tells none.
- The pictures kept for a document are at most 32 MB, beside those on the
  screen. Over that, the ones farthest from the screen are dropped and no more
  are made beforehand. The size of a dropped one is still known, so nothing
  moves: its room is empty until it is made again, which begins when it comes
  on the screen.
- The images of a document are read and decoded by one worker of their own,
  never on the loop, one at a time, and have 32 MB of their own. First the size
  is read from the header, and the image has its room; then the picture is made
  for it. A file that does not answer in 5 seconds leaves its thread behind,
  three of them at most: its image is text, and the others go on with a new
  one. Which files may be opened is judged by `pathlamp_fs::ImageRoot` at each
  open (P126), and a file is read from that one handle. A reload looks
  at each again and reads those that have changed. With `view.images` or
  `view.draw` off, or a client that shows no images, none is looked at.
- A client with something to send between frames does it in
  `FrontEnd::between_frames`, called after each turn and after the first frame.
  It writes for a few milliseconds at most and says when it wants to be called
  again: now, at a time, or not until another frame. The loop does not sleep past
  that. Such a call is no turn of the session: no job is collected, no key times
  out, nothing is presented.
- File content is sanitised before output. A viewed file must never be
  able to send an escape sequence to the terminal.

Test builds have a hidden flag `--debug-panic`, which panics after
entering the terminal. It exists to test the restore routine and is
compiled only with the `debug-hooks` feature.
In debug builds the variable `PATHLAMP_DEBUG_PICTURE` puts one picture on the
screen, for the tests of the real program.

Support tiers:

| Tier | Terminals | Gets |
|---|---|---|
| A | kitty and other modern terminals, direct or over ssh / et | Everything |
| B | xterm-256color, tmux, zellij, mosh | 256 or true colour as detected, mouse, clipboard where permitted |
| C | Linux console, vt100 / vt220, 16-colour | 16 colours or mono, ASCII glyphs, keyboard only |
| D | dumb, or output is not a tty | Plain output like `cat` |

**Primary acceptance target: kitty → Eternal Terminal → zellij → bash.**
Secondary: tmux, mosh, plain ssh.

Platforms:

| Platform | Level |
|---|---|
| Linux x86_64 and aarch64 (glibc and static musl) | First-class, tested in CI |
| macOS x86_64 | First-class, tested in CI before each release |
| macOS aarch64 | First-class, tested in CI when GitHub has a machine |
| Windows (Windows Terminal) | Best-effort: the viewer and the command API, tested in CI; no suspend |
| FreeBSD, OpenBSD | Best-effort: builds |

## Keys

- A binding maps a key sequence, in a **context**, to a **command
  string** in the same syntax `pathlamp ctl` accepts.
- Contexts: `document`, `toc`, `dir`, `results`, `prompt`, `hints`,
  `ask`, `select`, `help` (the document area showing the `help` document;
  falls through to `document`; P43), `cursor` (the column cursor is
  on; P45), `pick` (above `prompt` while a finder with a candidate
  list is open; falls through to `prompt`; P68), `record` (the record
  view is on: a line step moves a table row; under `select` while a
  selection stands without the column cursor; release 2,
  record-row-step, record-selection), `link` (the document area while
  `view.follow` has something to follow there: a focused link that is on
  the screen, or the entry on the cursor's line of a `results` or
  `directory` document; P121). `toc`, `dir`, `results`, `help`, `select`,
  `cursor`, `record` and `link` fall through to `document`,
  so motions work in them; `select` right above `record` or `help` falls
  through to that one first, so that its keys still work while something
  is selected. `prompt`, `hints` and `ask` (a yes/no question is open;
  P44) fall through nowhere.
- **The innermost context wins** (P48): keys typed are looked up in the
  context in effect first, and its fallback is asked only for a key
  sequence that the nearer context neither binds nor begins. So in
  `cursor`, `f` begins `f <char>` and waits for the character; the
  `f` of `document` is not a candidate there.
- **A bound `esc` that also begins sequences of a shipped profile** (the
  document of the less profile) runs at once when pressed and stays
  their start. A key after it that goes on with none of them is resolved
  anew, from the start (P134). Where only the user's own sequences begin
  with it, it waits for the key timeout as any such key.
- Layers, later wins: `base` → profile (`vi`, `emacs`, `less`) → user.
- **A shipped key that is new gives way to a sequence of the user's.** A
  profile lists such keys per context (`give_way`). Where the `user`
  layer binds a longer sequence that begins with a listed key and says
  nothing about the key itself, the shipped binding of that key alone
  gives way, and the sequence is waited for without a time limit. The
  lists hold the keys first bound after 0.2.2, `esc` excepted. Every
  other key runs after the key timeout.
- Profiles are data: TOML files in `crates/pathlamp-keymap/profiles/`,
  embedded in the binary.
- A binding may end in the pseudo-key `<char>`, which matches any
  printable key; `{char}` in its command is replaced by that key
  (`m <char>` → `mark.set name={char}`). A binding for a specific key
  wins over `<char>` at the same place in a sequence.
- Panes use the existing contexts: the directory pane `dir`, the table
  of contents `toc`, the history pane `results`. The help is a
  document with its own context `help`.
- The base layer uses only safe keys: unmodified printable keys, arrows,
  PgUp/PgDn, Home/End, Enter, Esc, Tab, Space, Backspace.
- Every command bound in a profile is reachable with unmodified keys.
  Ctrl and Alt chords are aliases. A test enforces this, and rejects the
  chords listed as unreliable in `research/terminal-compatibility.md`.

## Extension

- **User commands** are external programs declared in config. Context
  arrives in environment variables and on stdin; results return as
  commands on stdout or through `pathlamp ctl`.
- **Hooks** are user commands bound to events.
- **Plugins** (later) are long-lived clients that register commands over
  the socket. Any language that can write JSON to a socket can extend
  pathlamp.
- **Editing** is an extension: `$EDITOR` at the current line, then
  reload.

## Code intelligence tiers

| Tier | Source | Available |
|---|---|---|
| 0 | No index: markdown outline, highlighting, text search, paths verified against the filesystem | Always |
| 1 | The files themselves. **Scopes**: symbols from the highlighter's scopes, driven by a rule file per language (every bundled syntax with a rule file; a user adds or overrides one in the configuration directory without rebuilding). **Tree-sitter**: grammars and `tags.scm` queries compiled in behind the cargo feature `tree-sitter`, winning per language they cover, adding nesting and extents. Code outline, the project symbol index, name-based definition and reference pickers | Scopes always; tree-sitter when compiled in (release binaries), for its languages |
| 2 | External index found in the project: `tags`, `.codegraph/`, SCIP | When present |
| 3 | Language server found on `$PATH` | When installed |

Answers from a lower tier are shown at once and upgraded when a higher
tier responds; the event `sym.upgraded` carries the better answer.
A list that is shown is replaced in place, one revision higher, and the
reader stays on the entry they were on.
Within tier 1 there is no upgrade: for one language one source answers,
tree-sitter when it is compiled in and has a query for the language,
else the scopes. A source document's outline is the tier-0 answer
(empty, `complete: false`) until its highlighting job has run, which
extracts the symbols in the same pass; then `sym.upgraded` carries the
tier-1 outline (P50). Nothing is downloaded automatically.

## Stack

| Concern | Choice | Licence |
|---|---|---|
| Language | Rust, edition 2024, stable toolchain pinned in `rust-toolchain.toml`, MSRV 1.92 | |
| Terminal UI | ratatui 0.30, crossterm 0.29 | MIT |
| Markdown | comrak | BSD-2-Clause |
| Highlighting | syntect (`default-fancy`) + two-face | MIT; MIT OR Apache-2.0 |
| Symbols, scope tier | The highlighter's scopes and TOML rule files in `crates/pathlamp-highlight/rules/` | — |
| Symbols, tree-sitter (feature `tree-sitter`) | tree-sitter, tree-sitter-tags, the grammar crates of the covered languages and their `tags.scm`; queries of our own for Bash and TOML. Never Helix's queries (MPL-2.0, D2) | MIT |
| Search | `regex`, `grep-*`, `ignore` | MIT OR Apache-2.0; Unlicense OR MIT |
| Fuzzy matching | in-house (`pathlamp-search::fuzzy`, fzf-v1 style); frizbee the fallback | — |
| Serialisation | serde, serde_json, schemars | MIT OR Apache-2.0; MIT |
| Arguments | clap | MIT OR Apache-2.0 |
| Config | toml | MIT OR Apache-2.0 |
| Delimited files | csv-core | Unlicense OR MIT |
| EditorConfig | in-house (`pathlamp-fs`); ec4rs in its tests only, to compare with | —; Apache-2.0 |
| Signals | signal-hook | MIT OR Apache-2.0 |
| File watching | notify | CC0-1.0 |
| Width and graphemes | unicode-width, unicode-segmentation | MIT OR Apache-2.0 |
| Snapshot tests | insta | Apache-2.0 |
| PTY tests | portable-pty, vt100 | MIT |
| Licence enforcement | cargo-deny | |

pathlamp itself: **MIT** (decided 2026-09-27; see `decisions.md`).

Code ported from markless (MIT) keeps its copyright notice in
`THIRD-PARTY.md` and in a comment at the top of the ported function.
