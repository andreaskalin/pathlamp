# Research: drawing diagrams, mathematics and images

*Investigated 2026-12-26 by a research subagent. Unlike most notes
here, this one rests on programs that were built and run: about twenty
throwaway crates, and a small test viewer in kitty 0.45.0, directly and
inside zellij 0.45.1.*

Legend: **[V]** seen or measured here. **[R]** read in a source, a
README or a specification, not tried. **[I]** inference.

## Recommendation

| What | Way | With | Falls back to |
|---|---|---|---|
| Mermaid, first | **Text**: box drawing, laid out like any block | `vt-mermaid` 0.6 | the source |
| Mermaid, later | Picture, where the terminal shows pictures | `mermaid-svg` 0.8 → `resvg`, in a child process with a time and memory limit | the text drawing, then the source |
| TeX | **Picture** | `mathra` 1.12 (strict mode) → `resvg` 0.51 without its text feature | the source |
| Images | **Picture** | `image` 0.25: PNG, JPEG, GIF (first frame), WebP | `[image: alt]` with a link |
| Terminal | kitty graphics protocol, **classic placements**, written by `pathlamp-term` itself | no crate | as above, per kind |

Build order: mermaid as text → the terminal can show a picture → block
formulas → inline formulas → image files → mermaid as pictures.

The reasons, shortest first:

1. **Text is the shorter path to mermaid, and it is good.** It needs no
   terminal support, no font, no rasteriser and no cell size. It adds
   1.8 MB and three crates. It works over mosh, in tmux and on an old
   zellij. The drawings are readable, which was not expected.
2. **Text does not work for TeX.** The one serious text renderer refused
   8 of 11 samples and drew a nested root ambiguously.
3. **ratatui-image does not work in zellij.** Its kitty output uses
   Unicode placeholders only, and zellij 0.45.1 refuses them (so does
   zellij's main branch, 2026-12-26). It also puts escape sequences in
   ratatui cells, which breaks the rule that only `pathlamp-term` writes
   them.
4. **mermaid-svg draws best for its size but has no limits.** A 71-byte
   gantt chart made it write 463 MB of SVG. A thread cannot be killed;
   a process can.

## What was seen on the screen

kitty ran under Xvfb with software OpenGL; screenshots were taken and
looked at. The test viewer drew a page with a flowchart, a block formula
and `E = mc²` within a line of text.

| Case | kitty 0.45.0 | zellij 0.45.1 in kitty |
|---|---|---|
| Diagram, block formula and inline formula shown, dark theme, transparent background | yes | yes |
| Partly scrolled off the top | yes | yes, with the rules below |
| A popup over the picture | yes, by cutting the picture round it | yes, the same way |
| Popup drawn as text over an uncut picture | not seen | the picture hides the popup |
| Suspend and quit | clean | clean, with the rules below |
| Resume | shown after sending again | shown after sending again |
| Unicode placeholders | shown | `ENOTSUPPORTED:unicode placeholders are not supported` |
| tmux 3.6 | | nothing shown, no reply, and the sequence became the pane's title |

### Rules for the protocol, each learned from a failure

1. **Send the source rectangle and the size in cells together**
   (`x,y,w,h` and `c,r`). Without `c,r` zellij 0.45.1 ignores `x,y` and
   shows the top left of the picture: a half scrolled diagram showed the
   wrong half.
2. **Pad the bitmap to whole cells**, so that `c,r` never scales it.
3. **Delete a placement before placing it anew** (`a=d,d=i,i=…,p=…`).
   Replacing it in place is allowed by the specification and works in
   kitty; zellij 0.45.1 leaves the old picture on the screen, even after
   the program has ended.
4. **Send the pictures again after the alternate screen is entered.**
   The specification clears them there [R], and both terminals answered
   `ENOENT` on resume [V]. `CSI 2 J` clears them too [R]; `Frame::clear`
   uses it.
5. **Ask for the cell size with `CSI 16 t`.** Both answered. The size in
   pixels from the operating system (`TIOCGWINSZ`) was 0×0 in zellij.
6. **Never send a graphics sequence in tmux**, not even the query: tmux
   takes it for a title. The environment tells us it is tmux.
7. **Write a cell again shortly after a frame with a new picture.** In
   kitty under Xvfb a picture placed in the last frame stayed invisible
   until some later cell was written. A write 100 ms later cured it in
   kitty; in zellij one resume of two stayed blank. *This may be an
   effect of the test setup: look at it on a real screen.*

An alternative to rules 1 to 3 was tried and works in both: cut the
picture into strips one row high, each a picture of its own, placed
whole. It cost 30 % more bytes (31 kB against 24 kB) and cannot be cut
beside a popup. It is the way out if a terminal fails on the rules.

### Detection

Send `a=q` and `CSI 16 t` before the DA1 fence. kitty and zellij both
answered `OK` before DA1. No answer means no pictures. zellij's reply
says whether the host terminal can show them [I, from its source]. Over
mosh there is no reply [I].

### Bandwidth

| Picture | On the wire |
|---|---|
| Flowchart, 315×612 px, as PNG | 24 kB |
| Block formula, 432×68 px | 7 kB |
| Inline formula, 63×17 px | 1 kB |
| Scrolling, any picture | about 100 bytes a placement |

A photograph is another matter: the protocol takes PNG or raw pixels,
not JPEG, so one that fills a pane is a megabyte or more [I]. Sending
must be spread over turns of the main loop. Text may be written between
the chunks of one picture, other graphics commands may not [R].

## Mermaid

### To pictures

Ten samples: flowchart, sequence, class, state, ER, gantt, pie, git
graph, mind map, and one with Swedish, Japanese, an emoji and `<b>`.
Size is what a stripped release program grew by, over an empty one
(0.35 MB). Build time is clean, wall clock, on a busy 32-thread machine:
compare them, do not quote them. Time is the first render in a fresh
process.

| Crate | Licence | Released | Crates | Size | Build | Samples drawn | Time |
|---|---|---|---|---|---|---|---|
| **mermaid-svg 0.8.0** | MIT | 2026-12-01 | 7 | 3.1 MB | 12 s | **10** | 0.1–6 ms |
| merman 0.14.0 | MIT OR Apache-2.0 | 2026-12-25 | 91 | 25.8 MB | 62 s | 8 (git graph not compiled in; `<b>` refused) | 2–38 ms |
| merman, six types, `opt-level = "s"`, LTO | | | | 13.9 MB | 96 s | not run | |
| oxmaid 0.7.0 | Apache-2.0 | 2026-12-22 | 1 | 22.4 MB (12.7 without Mermaid 13) | 127 s (38 s) | 4 complete: the others' labels are HTML, which resvg does not draw | 8–51 ms |
| mermaid-rs-renderer 0.3.1 | MIT | 2026-07-06 | 34 | 5.2 MB | 48 s | 9 (`->>+` in a sequence diagram refused; class diagram drawn badly) | 1–63 ms |

None has a C dependency. Looked at and left out: flowmaid
(GPL-3.0-or-later), and a dozen others younger than three months.

Input made to hurt, with 20 s and 6 GB as limits [V]:

| Input | mermaid-svg | merman | oxmaid | mermaid-rs-renderer |
|---|---|---|---|---|
| 200 nodes, 400 edges | 0.2 s | refused | 0.2 s | 16 s |
| 2 000 nodes | **over 20 s, 1 GB** | refused, 35 ms | refused | over 20 s |
| 60 nodes, all joined | 1.2 s | refused | refused | over 20 s |
| 5 000 nested groups | **over 20 s** | refused | refused | 0.4 s |
| A gantt task of 999 999 999 days | **2.5 s, 463 MB of SVG** | fine | fine | fine |
| Unknown or broken source | error | error | error | draws something for one |

merman is the serious alternative: limits on work and nesting, active
(41 releases since February), 736 stars, used by the Zed editor [R]. It
costs eight times the size and needs Rust 1.95. Its small configuration
refused a label with `<b>` and the 200-node diagram for want of a larger
feature set. If mermaid-svg stops being kept up, change to merman.

### To text

| Crate | Licence | Released | Crates | Size | Of ten samples | Limits |
|---|---|---|---|---|---|---|
| **vt-mermaid 0.6.1** | MIT | 2026-12-14 | 3 | 1.8 MB | 8 (not pie, mind map) | **all sizes; no failure** |
| mermaid-text 0.58.0 | MIT | 2026-11-05 | 7 | 1.5 MB | 7 (not class, gantt, git graph as written) | none: ran out of 6 GB, over 20 s, one panic |
| mmdflux 2.6.1 | MIT | 2026-08-09 | 33 | 4.4 MB | 5 | not tried; pulls in `cc` |

What `vt-mermaid` made of the class diagram sample:

```
     ┌───────────────────────────┐
     │         Document          │
     ├───────────────────────────┤
     │ +String id                │
     │ +Range source             │
     ├───────────────────────────┤
     │ +links() : Iterator<Link> │
     └───────────────────────────┘
                   ⬥ 1
               contains
                   │ many
          ┌────────┴────────┐
          │      Block      │
          ├─────────────────┤
          │ +BlockKind kind │
          │ -bool guarded   │
          └─────────────────┘
```

* It draws flowchart, sequence, state, class, ER, block, architecture,
  timeline, git graph and gantt. Other types are an error [R; eight
  types tried].
* It fits a given width, and lays out tighter or turned when it must.
  All six main samples fitted in 40 columns.
* It gives cells with roles (node, edge, label), never escape codes, has
  a set of ASCII glyphs, and forbids `unsafe`. It reads no file, clock
  or environment [R].
* **An ordinary diagram takes less than 1 ms (4 ms the first time); a
  hard one at its limit of 150 edges took up to 390 ms.** Lowering its
  `max_steps` did not cure that: still 105–200 ms at a thirtieth of the
  default and below. So it must run off the main loop.
* **Risk:** one author, one month old, no stars. Its code is small
  enough to take over under MIT if it is left behind.

## TeX

Eleven samples: fraction, roots, matrix, aligned equations, sums with
integrals and limits, cases, accents with braces, alphabets, `\ce`,
`\newcommand` with `\tag`, and `E = mc^2`.

| Crate | Licence | Released | Crates | Size | Samples | Time |
|---|---|---|---|---|---|---|
| **mathra 1.12.0** | (MIT OR Apache-2.0) AND OFL-1.1 | 2026-11-10 | 14 | 3.5 MB (font included) | **11** | 0.7–1.6 ms |
| ratex-svg 0.1.16 | MIT; its fonts say OFL | 2026-11-16 | 49 | 2.7 MB (fonts included) | 10 (`\ce` is a feature that was off) | 0.7–5 ms |
| latex-rust 3.1.0 | MIT OR Apache-2.0 | 2026-12-24 | 10 | 2.5 MB | 9; sums set as inline by default | 0.5–1.5 ms |
| typst 0.15.1 + mitex 0.2.4 | Apache-2.0 | 2026-07-17; 2024-06-17 | about 310, `cc` among them | 46.2 MB | none without mitex's typst package | |
| mdwright-latex 0.1.3 (text) | MIT OR Apache-2.0 | 2026-06-05 | 19 with unicodeit | 2.4 MB with unicodeit | 3 of 11, one of them ambiguous | < 0.1 ms |

* All three picture renderers set the samples they accepted well.
* **mathra** in its strict mode refuses what is wrong or unknown, says
  where, and stops at runaway macros and at 64 levels. It uses only the
  fonts it is given, so the result is the same on a server without any.
  Swedish text works; a character it lacks is an error, so the source is
  shown. Its SVG is paths only: `resvg` needs no text feature, and a
  browser can show it as it is.
* mathra has no limit on length (100 kB of source gave 15 MB of SVG) or
  on size (`\rule{1000000em}{1000000em}`). The caller must limit the
  source and the bitmap.
* **RaTeX** is far better known (1 633 stars, 30 crates depend on it)
  and is the alternative. Against it: for a character its fonts lack, it
  searches the computer for fonts, reads an environment variable for a
  path, prints to standard error, and here then left the character out
  without an error.
* latex-rust needs Rust 1.99.
* **Risk:** mathra is two months old and has one author.

### Delimiters

comrak 0.55 already reads `$…$`, `$$…$$` and `` $`…`$ `` [V]. Prices
(`$5 and $10`) and `$FOO and $BAR` stay text. **`$HOME/bin:$PATH` and
`$A$B` are taken for formulas.** One more rule cures both: the closing
dollar sign must not be followed by a letter or a digit. A ` ```math `
block is an ordinary code block to comrak. `\(…\)` is not read.

## Images and rasterising

* `resvg` 0.51 without default features is pure Rust. A diagram took
  1–5 ms to parse and draw, a formula less than 2 ms.
* **`resvg` opens local files that an SVG names, by default** [R, its
  documentation]. Both of its image resolvers must be replaced.
* `image` 0.25 with four formats adds 1.5 MB alone. A 12-megapixel JPEG
  took 96 ms to decode and 118 ms to scale down. With its limits set, a
  file claiming 2 000 000 000 pixels a side and a 256-megapixel bomb of
  1 MB were refused. A cut-off JPEG is drawn as far as it goes.

Size of the whole, over an empty program:

| Step | Adds | Crates |
|---|---|---|
| Mermaid as text | 1.8 MB | 3 |
| Formulas: mathra, resvg without text | 4.9 MB | 50 |
| and image files | 6.0 MB | 63 |
| and mermaid as pictures: mermaid-svg, resvg with text | 10.7 MB, and a font file of about 0.4 MB | 88 |

Pathlamp's own release binary, stripped, was 27.9 MB that day. Shared
dependencies make the real growth a little less [I].

### Licences

`cargo deny` with our rules rejects one thing: **OFL-1.1**, for the STIX
Two Math font inside mathra. RaTeX's fonts are under the same licence,
though its crate does not say so. OFL lets a font be bundled and sold
with software; the font itself stays under OFL and a changed one may not
use its reserved name. Two duplicate crates also need an entry:
`miniz_oxide` (0.8 and 0.9) and `roxmltree` (0.20 and 0.21).

mermaid-svg writes text as text, so pictures of diagrams need a font. A
server often has none. Bundle one sans-serif font; with Liberation Sans
the diagrams looked right, and Japanese and emoji were empty boxes.

## How it fits the code

What there is today: the markdown reader gives an `image` span; layout
draws its alt text with the class `image`; `pathlamp-fs` reads the pixel
size of PNG, JPEG and GIF from the header. A `mermaid` fence is a framed
code block. The model has an `image` block kind that nothing makes.
**There is no image renderer interface anywhere in `crates/`.** The
trait recommended in `terminal-compatibility.md`, section 7, was never
written.

### Contract changes proposed

1. **A crate `pathlamp-draw`** (pure; may depend on text). Source and
   limits in; rows of text with roles, an SVG or a bitmap out. It alone
   depends on the renderers and on `image`.
2. **Layout** takes finished drawings through its options, by block id,
   as it takes the plan of formatted data today:
   `Text { rows }` or `Picture { columns, rows }`. A picture reserves
   empty rows. The layout result lists where each picture lies. Layout
   never draws and knows no pixels.
3. **Model:** a `math` block and a `math` span, with the TeX and the
   source range. Mermaid stays a `code` block with `lang` `mermaid`.
4. **Commands:** `doc.draw path block as=text|svg width?`, so a drawing
   can be asked for and tested without a client; `view.draw enabled?`,
   which switches a block between drawing and source, as `view.wrap`
   does for wrapping. **Option:** `view.draw` (default true).
5. **`pathlamp-term`:** `Caps` gains `images` (`none` or `kitty`) and the
   cell size in pixels. A frame can send, place and delete pictures; the
   restore routine deletes them. It takes bitmaps, never sequences.
6. **Clients:** drawing runs on a worker. The client gives the width and
   the cell size, keeps the results, and shows the source until they
   come. The core still knows no rows, columns or pixels.
7. **Process model:** the binary gains a hidden mode that draws one
   mermaid diagram from standard input and ends, for mermaid as pictures
   only. `pathlamp-platform` starts it, limits it and kills it.
8. **Classes** for a text drawing's roles (`diagram.node`,
   `diagram.edge`, `diagram.label`, `diagram.group`).
9. **MSRV:** vt-mermaid needs Rust 1.92 and resvg 1.89; ours is 1.88.
10. **A cargo feature** for pictures, on by default, so a small build
    without them stays possible.

## Risks

* The ecosystem is new: most of these crates did not exist a year ago.
  Everything goes through `pathlamp-draw`, so one can be changed.
* zellij's support is one release old and had two faults here. Later
  versions were not tried.
* In-line formulas get one text row. `E = mc²` is readable in a cell of
  9×17 pixels; a fraction is not. Show such a formula's source.

## Not verified

* A real screen and graphics card (rule 7 above), and flicker.
* ssh, Eternal Terminal and mosh; a slow line; a large photograph.
* Resizing the window, changing the font size, and splitting a zellij
  pane. zellij says it handles moved and resized panes [R].
* zellij 0.46; WezTerm, Ghostty, Konsole; sixel and iTerm2; macOS and
  Windows.
* `vt-mermaid` on real documents: only samples written for this study.
* ratatui-image was built (1.9 MB with `image`, 128 crates) and its
  source read, but not run.

## Sources

- crates.io API for versions, dates, licences and dependencies; the
  sources of the crates named
- <https://sw.kovidgoyal.net/kitty/graphics-protocol/>
- <https://github.com/zellij-org/zellij> v0.45.1
  (`zellij-server/src/panes/kitty_graphics/`), and `main` 2026-12-26
- <https://zellij.dev/news/nested-sessions-kitty-graphics-new-ui/>
- <https://github.com/vmeyet/vt-mermaid>
- <https://github.com/xmiksay/mermaid> (mermaid-svg)
- <https://github.com/Latias94/merman>
- <https://github.com/oxmark/oxmaid>
- <https://github.com/1jehuang/mermaid-rs-renderer>
- <https://github.com/leboiko/markdown-reader> (mermaid-text)
- <https://github.com/kevinswiber/mmdflux>
- <https://github.com/matheusmota-dev-br/mathra>
- <https://github.com/erweixin/RaTeX>
- <https://github.com/jscarr64/latex-rust>
- <https://github.com/typst/typst>, <https://github.com/mitex-rs/mitex>
- <https://github.com/jcreinhold/mdwright>
- <https://github.com/linebender/resvg>
- <https://github.com/image-rs/image>
- <https://github.com/ratatui/ratatui-image>
