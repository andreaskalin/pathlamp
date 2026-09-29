# codeless — idea review

*Reviewed 2026-07-23. Moderate-effort investigation: prior-art web sweep + SWOT.*

## The idea (as understood)

A **`less` for code and markdown**: a lightweight, keyboard-driven,
read-only terminal *viewer* — not an editor — with **zero *initial* config**:
useful the moment it's installed, with sane defaults, but fully configurable
(config is wanted, just never *required* to get started). It:

- Renders markdown as well as markless, but with **first-class keyboard
  navigation**: link hints beyond 1–9, fuzzy/type-ahead filtering in file
  menus (`/text` + Enter), proper text selection for copy/paste, `ctrl-z`
  backgrounding.
- Views **source code** with syntax highlighting *plus* semantic navigation:
  go to definition, find references, symbol search — via LSP and/or a
  tree-sitter/codegraph index.
- Has **built-in git**, at least annotate/blame (per the follow-up note).
- Works **over ssh** with no server-side ceremony (unlike VS Code Remote).
- Primary target: Linux (Ubuntu, Arch, SUSE), kitty + tmux. macOS nice-to-have.

Motivating context: coding is done through Claude Code / codex CLI; the human
mostly *reads* — reviews diffs, browses docs, navigates code. Editors are
overkill and viewers are underpowered.

## Prior art

| Tool | What it covers | Where it falls short of the idea |
|---|---|---|
| [markless](https://github.com/jvanderberg/markless) | Markdown viewing, images, mermaid, TOC, directory browse. Rust, MIT, actively released (v0.9.29, May 2026) | Links limited to 1–9, no fuzzy menu filtering, no LSP/symbol nav, no in-code search, no git |
| [Frogmouth](https://github.com/textualize/frogmouth) | Markdown *browser*: history, bookmarks, TOC, keyboard nav | Markdown only; Python/Textual (slower, heavier); maintenance is low-energy (v0.9.2, mostly dependency bumps) |
| [glow](https://github.com/charmbracelet/glow), mdcat | Pretty static markdown rendering | One-shot output; no navigation model at all |
| [Helix](https://github.com/helix-editor/helix) | **Closest competitor.** Single binary, zero-config LSP + tree-sitter: goto-def, references, symbol pickers, fuzzy file picker. Works great over ssh | It's an *editor* (accidental-edit risk, editor mental model); still requires language servers installed per language; markdown is shown as source, not rendered; no git blame view |
| [bat](https://github.com/sharkdp/bat) | `less` replacement with syntax highlighting, git gutter marks | No symbol navigation, no markdown rendering, no structure awareness |
| [tig](https://github.com/jonas/tig) | Read-only git TUI: log, diff, **blame/annotate**, keyboard-driven, ssh-friendly | Git only — no markdown, no code navigation |
| lazygit / gitui | Git operations TUIs | Write-oriented; blame is not the focus |
| Sourcegraph / GitHub code nav / Sourcebot | Semantic code browsing (defs/refs at scale) | Web-based, server-side; not local/ssh/TUI |
| Warp terminal editor | LSP code intelligence in the terminal | Locked into Warp itself; not kitty/tmux/ssh composable |
| ugrep TUI, fzf+rg pipelines | Interactive text search | Text-level only; no semantic understanding, no rendering |

**Verdict on redundancy: the combination does not exist.** Every individual
capability is ~80 % covered by some existing tool, but no single tool is a
read-only, zero-config, ssh-friendly browser for *both* rendered markdown and
semantically navigable code with git annotate. The real competitor is not any
one tool — it is the **stack**: `markless + helix + tig + bat`. The project's
justification must be that one coherent, view-optimized surface beats four
tools with four keybinding schemes.

## SWOT

### Strengths
- **Genuine gap.** Read-only + zero-config + md-and-code + ssh is an empty
  quadrant; verified by search, nothing occupies it.
- **Timely niche.** Agentic coding (Claude Code, codex) shifts the human role
  from writing to *reading and reviewing* — the market for a great reading
  tool is growing, and no incumbent is positioned for it.
- **Read-only is a feature.** No accidental edits during review; simpler
  architecture (no undo, no buffers-vs-disk, no save semantics); pager-like
  ergonomics (`ctrl-z`, exit fast, stdin-friendly) are natural rather than
  bolted on.
- **Clear taste target.** One user persona (you) with concrete, enumerable
  complaints — the markless friction list is effectively a v1 spec.
- **Good name.** `codeless` = *less* for code; pipes into the mental model
  instantly.

### Weaknesses
- **The out-of-the-box promise still collides with LSP.** Language servers
  must be installed per language, per machine. With the "zero *initial*
  config" framing this is softer — installing a package is acceptable in a
  way that writing config is not — but a fresh remote box over ssh still
  won't have goto-def until servers exist there. Mitigations: tiered
  (tree-sitter bundled and always working; LSP upgrading navigation when a
  server is present), and optionally Zed-style auto-download of language
  servers on first use.
- **Scope gravity.** Markdown rendering + code nav + git blame + search is
  three products in one; each subsystem (LSP client, tree-sitter integration,
  markdown layout engine, git plumbing) is individually substantial.
- **One-person maintenance** against tools with communities (Helix ~40k
  stars, bat, tig) — long-tail language support and terminal-quirk fixing is
  where solo TUI projects die.
- **"Viewer that almost edits" temptation.** The moment small edits creep in,
  it becomes a worse Helix instead of a better less.

### Opportunities
- **Ride existing ecosystems**: tree-sitter grammars, LSP servers, `git2` /
  `libgit2`, kitty graphics protocol — all the hard parts have libraries.
- **Agent-adjacent integrations**: act as the *review surface* for Claude
  Code / codex sessions — e.g. follow the file the agent just touched, view
  its diffs with blame context. Nobody owns this yet.
- **Upstream option**: some markdown-side wishes (fuzzy menu filter, more
  link hints, ctrl-z) might land in markless via PRs — worth filing issues
  regardless, and it de-risks the md half.
- **`less` drop-in behaviors** (stdin, `+/pattern`, exit codes) would let it
  slot into existing habits and even `$PAGER`.

### Threats
- **Helix adds a read-only/pager mode**, or someone builds a thin pager on
  Helix's core — that closes most of the code-side gap overnight.
- **Claude Code and other CLIs grow richer built-in viewers** (LSP support is
  already appearing in agent CLIs), shrinking the standalone niche.
- **markless keeps improving** its navigation and absorbs the md-side
  complaints, halving the motivation.
- **Terminal fragmentation** (kitty vs sixel vs tmux passthrough for images;
  clipboard over ssh via OSC 52) eats maintenance time disproportionate to
  its value.

## Recommendation

Not redundant — but only if it stays disciplined:

1. **Stay read-only forever.** That is the moat versus Helix.
2. **Tiered code intelligence**: tree-sitter (bundled, works instantly) for
   symbols/outline/approx-references; LSP opportunistically when a server is
   found on `$PATH`, possibly with Zed-style auto-download. Config exists and
   is welcome — but the tool must be useful before any config is written.
3. **Start where the pain is sharpest**: either (a) the markdown navigator
   that fixes your markless complaints, or (b) the code browser with
   tree-sitter outline + goto-def; add git blame third. Shipping one half
   well beats shipping both halves badly.
4. **File the markless issues anyway** (link hints, menu fuzzy-filter,
   ctrl-z) — cheap, and clarifies whether the md half even needs building.
5. Rust + ratatui (or crossterm directly) is the obvious stack: matches
   markless's performance profile, single static binary for Ubuntu/Arch/SUSE,
   trivial ssh deployment.

## Sources

- https://github.com/jvanderberg/markless
- https://github.com/textualize/frogmouth
- https://github.com/helix-editor/helix
- https://github.com/charmbracelet/glow
- https://github.com/gitui-org/gitui
- https://www.terminal.guide/tools/text-editor/helix/
- https://tree-sitter.github.io/tree-sitter/4-code-navigation.html
- https://github.blog/developer-skills/github/a-better-way-to-search-navigate-and-understand-code-on-github/
- https://docs.warp.dev/code/code-editor/language-server-protocol/
- https://github.com/rothgar/awesome-tuis
