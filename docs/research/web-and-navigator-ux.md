# Research: web add-on and navigator UX prior art

*Investigated 2026-09-27 by a research subagent. Method: web docs plus
crates.io / GitHub API for versions. Items that could not be confirmed
from a primary source are marked **[could not verify]**; items from
background knowledge rather than a fetched page are marked **[from
memory]**.*

## Conclusions

- **Web:** build the web interface later as a second client of the core
  command API (a separate `codeless-web` binary), not as the terminal UI
  streamed into a browser. To keep that cheap, the core must expose a
  semantic document model now; see A4.
- **Navigation:** state (history, per-directory cursor memory, marks,
  TOC, search) lives in the core. Filter and find are separate
  operations. Link hints use multi-character home-row labels.
- **Keymaps:** ordered layers base → profile → user, keyed by context.
- **Wide tables:** a cascade from natural widths through shrink-and-wrap
  to horizontal scroll, plus a record view. Never discard cell text.

---

## Part A — Web interface

### A1. Serving the TUI itself in a browser

| Option | Version / activity | License | Notes |
|---|---|---|---|
| ttyd | 1.7.7 (2024-03-30); repo pushed 2026-08 | MIT | C, xterm.js + websocket PTY bridge. No release in 2.5 years, but still committed to. |
| gotty (sorenisanerd fork) | v1.8.0 (2026-05-24) | MIT | Maintained fork of the abandoned yudai/gotty. |
| wetty | v3.3.3 (2026-09-27) | MIT | Needs Node runtime; ssh-oriented. |
| xterm.js | 6.0.0 (2025-12-22) | MIT | The component under all of the above. |
| ratzilla | 0.3.1 (2026-06-08), ~200k recent downloads | MIT OR Apache-2.0 | Official ratatui org. DOM, Canvas, WebGL2 backends; hyperlinks, mouse, selection. Pre-1.0. |
| egui_ratatui | 2.2.0 (2026-04-16), ~600 recent downloads | MIT OR Apache-2.0 | Ratatui backend as an egui widget, via soft_ratatui software rasteriser. Niche. "ratframe" as its earlier name: **[could not verify]**. |
| webatui | 0.1.1 (2024-02-26) | LGPL-2.1 | Effectively stale; avoid. |

Pros: near-zero work, identical UX. Cons: it is a character grid in a
browser — no proportional fonts, no real HTML tables or images, poor
mobile/accessibility, browser steals keys (Ctrl-W, Ctrl-T, Ctrl-N). PTY
bridges additionally expose a process, not a document. Ratzilla runs the
app in WASM, so the core would also need to compile to WASM or be
reached remotely anyway.

Verdict: acceptable as a zero-cost stopgap (`ttyd codeless file.md`),
not as the web interface.

### A2. Real web front-end as a second client

Prior art for "one core, several clients":

- **Neovim**: msgpack-RPC, `nvim_ui_attach`. Redraw events are cell-grid
  based (`grid_line`), with optional `ext_*` externalised widgets
  (popupmenu, tabline, cmdline, messages). GUIs therefore remain
  terminal-like. This is the cautionary example.
- **Kakoune**: JSON-RPC 2.0 over stdio (`-ui json`); model is Face /
  Atom / Line plus logical menu and info calls. Styled text runs rather
  than cells, but still pre-laid-out lines.
- **opencode** (v1.18.32, MIT): HTTP server with OpenAPI 3.1 spec and
  SSE event streams; TUI is a client; default `127.0.0.1:4096`;
  `opencode web`; optional basic auth via `OPENCODE_SERVER_PASSWORD`.
  Closest match to the codeless plan.
- **Zellij** (v0.45.1, MIT): web client added in 0.43; built-in server
  off by default, `127.0.0.1:8082`. It streams the terminal, so it is a
  category-1 solution with good security. Internal stack (axum /
  xterm.js): **[could not verify]**.
- **yazi**: DDS pub/sub with `ya pub` / `ya emit`; no web client
  documented.
- atuin, gitui, aerc: no web client over a shared core found — **[could
  not verify]** either way. Helix: none.

Rust stack: `axum` 0.8.9 (MIT), `tokio-tungstenite` 0.30.0, `jsonrpsee`
0.26.0 (JSON-RPC over HTTP/WS), `askama` 0.16.1 or `maud` 0.27.0 for
server-side templates, `leptos` 0.8.21 if an SPA is wanted.

Recommendation: a separate `codeless-web` binary that connects to the
core's Unix socket as an ordinary client and exposes HTTP + one
WebSocket. Server-side render the document HTML (reusing the core's
highlighter output as classed spans) with a small amount of vanilla JS
for keys, hints and pane state. An SPA buys little for a read-only
viewer.

### A3. Security (localhost + ssh port-forward)

1. Bind `127.0.0.1` only; refuse other interfaces unless TLS is
   configured (Zellij makes this non-disableable).
2. Token is mandatory even on loopback: any local user can reach a
   loopback TCP port. Generate a random token per launch, print a
   one-time URL (Jupyter pattern), exchange it for an
   `HttpOnly; SameSite=Strict` session cookie, then strip it from the
   URL. Zellij stores only hashed tokens and keeps session tokens in
   HttpOnly cookies.
3. Validate the `Host` header against an allowlist (DNS rebinding
   defence) and check `Origin` on the WebSocket upgrade; WebSockets are
   not protected by CORS. Send no permissive CORS headers.
4. Avoid tokens in WebSocket URLs (a known Jupyter complaint); use the
   cookie or a subprotocol.
5. Sanitise raw HTML embedded in markdown and set a strict CSP;
   otherwise a malicious README becomes XSS against an origin that can
   read files.
6. Confine file access to a root directory, resolving symlinks before
   the check.
7. Keep the core socket at mode 0600 in `$XDG_RUNTIME_DIR`. OpenSSH can
   forward a local TCP port to a remote Unix socket
   (`ssh -L 8080:/run/user/1000/codeless.sock`) **[from memory]**, which
   avoids a remote TCP listener entirely.

### A4. What the core must get right now

1. **Semantic document model, not cells.** Blocks (heading, paragraph,
   list, code, table, quote, image, rule) containing spans (text,
   emphasis, code, link, highlight-token class). Layout, wrapping and
   table strategy are client-side.
2. **Stable IDs and anchors** for every block and link; positions
   expressed as `(document, block id, offset)` rather than screen row.
   History entries, marks and search hits all use this, so they survive
   resize and work in both clients.
3. **Theme-independent styling**: token classes (`keyword`, `string`),
   never colours.
4. **Navigation state lives in the core**: history stack, per-directory
   cursor memory, marks, TOC, search. Clients send intents
   (`follow link`, `back`) and receive state.
5. **Viewport is client-owned**: client reports the visible block range;
   core never assumes rows and columns.
6. **Notifications plus versioning**: server-push events (file changed,
   search progress), capability negotiation, and range/paged requests
   for large files.
7. **Link hint labels are client-generated** from the core's link list
   for the visible range.
8. Tables exposed as rows, cells and alignments with natural-width
   hints.

---

## Part B — Navigator UX

### B1. Terminal file managers

| Tool | Version | License | Layout | Notable |
|---|---|---|---|---|
| yazi | v26.9.1 | MIT | Miller columns | `h`/`l` leave/enter, `H`/`L` back/forward, `f` filter, `/` find, `s`/`S` search via fd/rg, `z`/`Z` fzf/zoxide, `g<Space>` interactive cd |
| lf | r42 | MIT | Miller | `[`/`]` jumplist, `f F ; ,` find, `/ ? n N`, marks `m ' "`, `incfilter`, `incsearch`, `anchorfind` |
| ranger | no GitHub releases; active | GPL-3.0 | Miller | `H`/`L` history, `m<x>` / `'<x>` bookmarks, `f` find, `zf` filter, `[`/`]` move in parent, `yp yd yn` yank path |
| nnn | v5.3 | BSD-2 | Single pane | type-to-nav (`^N`), `/` filter, `-` previous dir, `b` bookmarks, 4 contexts |
| broot | v1.60.2 | MIT | Filtered tree | fuzzy as you type, `/regex/`, `c/` content, `Esc` = back one state |
| mc | active | GPL **[from memory]** | Dual pane | `Alt-y`/`Alt-u` history, `Alt-Shift-h` history list, `Ctrl-s` quick search, `Ctrl-\` hotlist, `Alt-c` quick cd |
| vifm | v0.14.4 | GPL-2.0 | Dual pane, optional miller | `Ctrl-O`/`Ctrl-I` directory history, `''` previous dir, `=` local filter |
| xplr | v1.1.2 | MIT | Single, scriptable | `ctrl-o`/`ctrl-i` history, `/` search, `f` filter |
| joshuto | no releases; active | LGPL-3.0 | Miller | keys **[could not verify]** |

"Go up and land where you came from": Miller-column managers get this
structurally, since the parent column already highlights the current
directory. nnn's docs state position is remembered; vifm restores
position on revisit. Yazi's docs do not state it explicitly **[could not
verify from docs]**. lf docs likewise silent.

Best ideas to adopt:

- Per-directory cursor memory held in the core, keyed by path.
- Separate **filter** (narrows, persistent) from **find** (jump,
  incremental), as yazi does.
- mc's visible history list.
- ranger's `[`/`]` to step to a sibling directory without leaving the
  file view.
- broot's `Esc` as universal "undo last navigation state".

### B2. Browser-like navigation and link hints

- **Vim**: `CTRL-O` / `CTRL-I`, `:jumps`, max 100 entries, duplicates of
  the same line removed; `jumpoptions=stack` gives browser semantics
  (forward entries discarded on new jump). `` `` `` returns to pre-jump
  position. Tag stack `CTRL-]` / `CTRL-T`.
- **Helix**: `C-o`, `C-i`, `C-s` save position, `Space j` jumplist
  picker.
- **lynx**: arrows (right follows, left back), `Backspace` history page,
  `V` visited links, `l` list links, typing digits prompts for link
  number.
- **w3m**: `RET` follow, `B` back, `TAB` next link, `[`/`]` first/last
  link, `s` buffer list.
- **Emacs Info** **[from memory; the GNU page returned HTTP 429]**: `l`
  back, `r` forward, `L` history, `u` up, `n`/`p`, `TAB` next link,
  `m`/`f` follow with completion.
- **frogmouth** (v0.9.1, 2023-11; last push 2024-08, effectively
  dormant): navigation stack, history, bookmarks, TOC. Specific keys
  **[could not verify]**.
- **markless** (v0.9.29, MIT, Rust): `t`/`T` TOC, `o` then 1-9 for
  links — the 9-link limit to exceed.

Hinting:

| Tool | Default alphabet | Scheme |
|---|---|---|
| Vimium | `sadfjklewcmpgh` | Letters; optional filtered mode uses digits for labels and typed text to filter by link text |
| qutebrowser | `a-z`, mode `number` by default | modes number / letter / word; `scatter`; `auto_follow = unique` |
| Tridactyl | `hjklasdfgyuiopqwertnmzxcvb` | `hintfiltermode` simple or vimperator; `hintdelay` 300 ms |
| kitty hints | digits + lowercase | multi-char; after first key only matching hints remain |
| tmux-thumbs | e.g. `qwerty-homerow: asdfjklgh` | `@thumbs-unique` gives identical targets one label |

Recommendation: home-row alphabet, prefix-free labels of uniform minimum
length (1 char up to alphabet size, then 2), narrowing as typed,
auto-follow on unique match, identical targets share a label, uppercase
final letter as "open in other pane". Offer filtered mode as an option.

### B3. less conventions to keep

Current less is **710** (2026-09-17). Keep: `Space`/`b`, `d`/`u`,
`g`/`G`, `N%`/`p`, `/ ? n N`, `&` filter lines, `m<x>` and `'<x>`,
`ESC-u` highlight off, `F` follow, `v` editor, `:n :p :e`, `h` help,
`q`. Newer less also has OSC 8 link commands `^O^N ^O^P ^O^O`.

CLI and environment: `+N`, `+/pattern`, `+cmd`; `-N -S -i -R -F -X -j`;
read stdin when not a TTY; `$VISUAL` / `$EDITOR`. Recommend a `CODELESS`
variable analogous to `LESS`, accepting less's common flags silently,
and when stdout is not a TTY behaving like `cat`. Honouring `LESSOPEN`
is optional and has security history; skip it. For `git` and `man` use,
`-F` and `-R` behaviour and fast startup matter most; ANSI input must be
passed through, not re-highlighted.

### B4. Two default keymaps

| Action | vi profile | emacs profile |
|---|---|---|
| Line down / up | `j` `k`, `C-e` `C-y` | `C-n` `C-p` |
| Paragraph / block | `}` `{` | `M-}` `M-{` |
| Heading next / prev | `]]` `[[` | `M-n` `M-p` |
| Half page | `d` `u`, `C-d` `C-u` | `d` `u` |
| Page | `Space` `C-f` / `b` `C-b` | `Space` `C-v` / `S-Space` `M-v` |
| Percent | `N%` | `M-g %` |
| Top / bottom | `gg` / `G` | `M-<` / `M->` |
| Search fwd / back | `/` `?` (incremental) | `C-s` `C-r` |
| Next / prev match | `n` `N` | repeat `C-s` / `C-r` |
| Link hints | `f` | `o` |
| Next / prev link, follow | `Tab` `S-Tab`, `Enter` | same |
| Back / forward | `C-o` / `C-i`, `H` / `L` | `l` / `r`, `M-,` / `C-M-,` |
| TOC pane | `t` (focus `T`) | `C-c t` |
| Directory pane | `-` | `C-x d`, `C-x C-j` |
| Cycle pane focus | `C-w w`, `C-w h/l` | `C-x o` |
| Filter in pane | `/` within pane | `C-s` within pane |
| Breadcrumbs toggle | `gb` | `C-c b` |
| History view | `gh` | `L` |
| Selection / yank | `v` `V`, `y` | `C-Space`, `M-w` |
| External editor at line | `E` | `e` |
| Command prompt | `:` | `M-x` |
| Suspend / quit | `C-z` / `q`, `ZZ` | `C-z` / `q`, `C-x C-c` |
| Help | `F1`, `g?` | `F1`, `C-h m` |

Base layer under both: arrows, PgUp/PgDn, Home/End,
`Alt-Left`/`Alt-Right`, `F1`, `q`, `Esc`.

Conflicts to decide:

- `f`: less page-forward versus hints. `v`: less editor versus visual.
  `y`: less line-up versus yank. `g`: less immediate versus vi prefix.
  `t`: less next-tag versus TOC. Suggestion: a third strict `less`
  profile for users who want exact compatibility.
- `Tab` and `C-i` are the same byte without the kitty keyboard protocol;
  bind forward to `L` as well and enable the protocol when available.
- `Enter`: less scrolls a line; here it should follow the focused link
  and scroll only when none is focused.
- `?` is backward search in vi and less, so help cannot live there.
- *Note added by the planner:* the emacs column uses several ctrl chords
  that zellij claims by default (`C-n`, `C-p`, `C-s`, `C-o`). See
  `terminal-compatibility.md` for which chords are safe.

Layering in other tools: yazi uses `prepend_keymap` / `append_keymap`
around defaults with first match winning, or `keymap` to replace a layer
wholesale, per context layer. Helix merges `[keys.normal]` onto
defaults, nested tables for prefix modes, `no_op` to unbind. VS Code
appends user rules and evaluates bottom-to-top, `-command` removes,
`when` clauses scope by context. Zellij details (`clear-defaults`,
`shared_except`) **[could not verify]** from the page fetched.

Recommendation: ordered layers base → profile → user, keyed by context
(document, toc, dir, prompt, hints), later layer wins, explicit unbind
value, and a command that prints the effective map with the origin of
each binding.

### B5. Command-line completion

- Readline `complete` inserts the longest common prefix; listing appears
  on the second Tab, or at once with `show-all-if-ambiguous`.
  `menu-complete` is the cycling style Andreas dislikes.
  `colored-completion-prefix` is a nice touch.
- Emacs minibuffer: Tab completes as far as possible, second Tab shows
  candidates **[from memory]**.
- `rustyline` 18.0.1 (MIT): `CompletionType::List` is exactly bash
  behaviour; `Circular` is the vim-like one. Default variant **[could
  not verify]**.
- `reedline` 0.52.0 (MIT): `with_partial_completions` fills the common
  prefix; menu-oriented otherwise.

Both own the terminal and do not embed inside a ratatui frame. For the
TUI prompt use `tui-input` 0.15.5, `ratatui-textarea` 0.9.2 or
`tui-prompts` 0.6.8 for editing, and implement completion in the core: a
`complete(line, cursor)` call returning common prefix plus candidates,
so the web client gets identical behaviour. `nucleo-matcher` 0.3.1
(MPL-2.0) for fuzzy pane filtering. Note `tui-textarea` 0.7.0 has had no
release since 2024-10.

### B6. Wide tables

| Tool | Behaviour |
|---|---|
| rich 15.0.0 / textual 8.2.8 | Computes optimal widths, shrinks and wraps; per-column `min_width`, `max_width`, `ratio`, `no_wrap` |
| glow 3.0.0 (glamour / lipgloss) | Wraps cells by default, ellipsis when wrap is off; open bug where a short column collapses to zero beside long unbreakable tokens (glow issue 941) |
| termimad 0.35.5 | Balances column widths to the available width and wraps |
| mdcat 2.7.1 | Limited tables, no wrapping or inline markup in cells; repository archived 2026-06 |
| pandoc | `--columns` drives plain-text table widths; pipe-table relative widths from the dash line when a source line exceeds the column width **[from memory; not found in fetched excerpt]** |
| markless | Clips: no shrinking, no wrapping (verified in source; see `markless.md`) |
| frogmouth | **[could not verify]** |

Recommendation, as a client-side cascade:

1. Natural widths if they fit.
2. Proportional shrink with wrap, with a floor per column of roughly 8
   cells or the longest unbreakable token, capped.
3. If the floor is violated or rows become very tall, switch to
   horizontal scroll with frozen header and first column.
4. A key to toggle a transposed record view for the row under the
   cursor, as in `psql \x` **[from memory]**.

Never silently discard cell text. The web client simply uses an HTML
table with `overflow-x: auto`.

---

## Sources

- https://github.com/ratatui/ratzilla , https://crates.io/crates/ratzilla
- https://github.com/gold-silver-copper/egui_ratatui ,
  https://crates.io/crates/webatui
- https://github.com/tsl0922/ttyd/releases ,
  https://github.com/sorenisanerd/gotty ,
  https://github.com/butlerx/wetty
- https://zellij.dev/documentation/web-client.html ,
  https://zellij.dev/news/web-client-multiple-pane-actions/
- https://opencode.ai/docs/server/
- https://neovim.io/doc/user/ui.html
- https://github.com/mawww/kakoune/blob/master/doc/json_ui.asciidoc
- https://yazi-rs.github.io/docs/dds/ ,
  https://yazi-rs.github.io/docs/configuration/keymap/
- https://github.com/sxyazi/yazi/blob/shipped/yazi-config/preset/keymap-default.toml
- https://github.com/gokcehan/lf/blob/master/doc.md
- https://github.com/ranger/ranger/blob/master/ranger/config/rc.conf
- https://github.com/jarun/nnn/wiki/Usage
- https://dystroy.org/broot/navigation/
- https://github.com/MidnightCommander/mc/blob/master/doc/man/mc.1.in
- https://vifm.info/vimdoc.shtml ,
  https://xplr.dev/en/default-key-bindings
- https://vimhelp.org/motion.txt.html ,
  https://docs.helix-editor.com/keymap.html ,
  https://docs.helix-editor.com/remapping.html
- https://lynx.invisible-island.net/lynx_help/keystrokes/keystroke_help.html ,
  https://w3m.sourceforge.net/MANUAL
- https://github.com/Textualize/frogmouth ,
  https://github.com/jvanderberg/markless
- https://github.com/philc/vimium (README, lib/settings.js) ,
  https://qutebrowser.org/doc/help/settings.html
- https://github.com/tridactyl/tridactyl/blob/master/src/lib/config.ts
- https://sw.kovidgoyal.net/kitty/kittens/hints/ ,
  https://github.com/fcsonline/tmux-thumbs
- https://www.greenwoodsoftware.com/less/ ,
  https://man7.org/linux/man-pages/man1/less.1.html
- https://code.visualstudio.com/docs/configure/keybindings ,
  https://zellij.dev/documentation/keybindings.html
- https://tiswww.case.edu/php/chet/readline/readline.html
- https://docs.rs/rustyline/latest/rustyline/config/enum.CompletionType.html ,
  https://docs.rs/reedline/latest/reedline/struct.Reedline.html
- https://github.com/ratatui/tui-widgets
- https://rich.readthedocs.io/en/stable/tables.html ,
  https://github.com/Canop/termimad
- https://github.com/charmbracelet/glow/issues/941 ,
  https://github.com/charmbracelet/lipgloss/pull/479
- https://github.com/swsnr/mdcat , https://pandoc.org/MANUAL.html
- https://jupyter-server.readthedocs.io/en/latest/operators/security.html ,
  https://github.com/jupyter/enhancement-proposals/issues/119
