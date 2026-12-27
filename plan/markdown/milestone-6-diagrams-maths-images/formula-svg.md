# A formula becomes an SVG

As a script, and as the stories that draw formulas
I want the SVG of a formula from its TeX
so that a formula can be drawn, and tested, without a terminal.

## Refinement

* Split from mathematics on 2026-12-27, after a study with programs that were run.
* `pathlamp-draw` gets a module that alone names `mathra` 1.12.0 (the newest). It calls
  `mathra::typeset` in strict mode, which gives boxes, and **writes the SVG itself**.
* `doc.draw` answers for a `math` block. The cargo feature `pictures` begins here.
* **`ttf-parser` is excepted** (P124, Andreas, 2026-12-27): mathra reads its font with it, its
  author has stopped (RUSTSEC-2026-0192, "unmaintained", no known fault), and `cargo deny` fails
  on it. The exception in `deny.toml` is for that advisory only, with the reason that it reads only
  the font built into pathlamp, never a file, as for `bincode` (P34). It goes when mathra changes,
  perhaps to `skrifa`, which the advisory names; the comment in `deny.toml` says so.
* **Measured** (release build): 11 of 12 samples and 23 of 24 everyday formulas were set, in
  under 1 ms each; the two refused had Chinese in `\text` and an `\eqref` alone. An SVG is 2 to
  12 kB. mathra and `resvg` are 50 crates, 26 new to us, without C code.
* **Limits**, since mathra has none: 4 kB of source, checked before it; then, on its boxes and
  before an SVG is written, 10 000 parts and 1000 em a side. The source alone is not enough:
  macros may add 200 000 characters. 2.2 kB of them gave 198 000 parts, which cost another
  second and 287 MB to draw.
* **A fourth limit, on the tree** (2026-12-27, found by the tests). 1 kB of macros that grow to high brackets took
  mathra 1.2 to 1.8 s, and within 30 `\binom` or `cases` 10 to 12 s and 0.5 GB: the count of the boxes comes too late.
  The time goes to the layout, not to the reading, whose growth mathra limits itself. So the two are called
  apart: `input::latex::read_with` gives the tree; its weight is each node times its depth (`Node::to_json`, the objects
  by how deep they are); over the limit it is `too_large`, before `layout::compose_list`. It weighs what the macros became, however
  they are written. The number is chosen by measuring: hostile TeX within the second with room to spare, and no
  formula of 4 kB without macros refused that takes little time.
* **mathra gets only what pathlamp has written** (2026-12-27, the orchestrator, after the first review). The reading is not bounded either: parts
  that mathra reads on their own (`\substack`, `\text{$…$}`) escape its limit, and 500 bytes took 5 GB. A scan for what is dangerous was
  built first, and a review found seven likely ways round it by reading alone (a comment that parts a command, `\xm%` and `at`; names the library itself writes,
  defined anew; commands that repeat and were in no table). So it is turned round, in one module of `pathlamp-draw` that does not name mathra:
  * The TeX is read into commands, signs and groups of our own: comments go, as TeX does it.
  * **Macros are expanded by pathlamp.** Plain ones: `\newcommand`, `\renewcommand`, `\providecommand`, `\def` with `#1#2…`,
    `\DeclareMathOperator`; no definition within a definition or an argument, and none after it is used. No other definition is known. What comes out is
    counted while it is written: over the limit it is `too_large`, and one that comes back to itself `invalid`.
  * **Only commands and environments on a list are let through**, those of ordinary mathematics that KaTeX and the MathJax of GitHub know, and `\ce`. Each on the
    list is there because the library reads its arguments a bounded number of times. All others are `invalid`: `physics`, `siunitx`, `tikzcd`, `\chemfig`.
    A command that repeats an argument, if it is wanted at all, may not hold another that does.
  * The depth of groups and environments is bounded on what comes out, `\ce` within `\ce` is refused, and so is a repeat count in a column specification.
  * The library is given a text written anew from these pieces, in one form for each, never the author's. A blank parts a command from a letter after it.
* **After the second review** (2026-12-27: no abort and no joined command in 1.4 million texts, but two texts over the second):
  * The bound on cells is for all tables of a formula together, and counts the lines between columns. A `\middle` weighs as a bracket does.
  * Also drawn, as many write them: `*{n}{…}` in a column specification, written out by pathlamp, n at most 50 and none within another; `\let` of one name to a
    command or macro; `\gdef` and `\global\def`, as `\def`; `\require{…}`, left out; the length in `\\[1em]`, as a strut; `\dots` before an operator or a
    relation, in the middle as amsmath has it. The columns of `eqnarray` stand right, centre, left.
  * Not drawn, and its source shown: `\mathchoice`, `\DeclarePairedDelimiter`, `\pmatrix{…\cr…}`, `\ref`, `$…$` in `\ce`, and what is refused above. `alignat` has a gap between its
    pairs that TeX has not, and in `x'_i` the index stands after the prime: the library's own way.
* **Decided by the orchestrator, 2026-12-27:**
  * Hostile TeX is answered within 1 second, off the main loop, and not within 100 ms: that
    text took 145 ms in mathra alone, which cannot be stopped.
  * Macros defined in one formula are not carried to the next; such a formula shows its
    source (P120: what cannot be drawn does).
  * The author's colours (`\color{red}`) are kept, as a browser does.
* **Licences** (P120). mathra embeds a subset of STIX Two Math under OFL-1.1: the copyright
  notice and licence text come with every copy, the font is not sold by itself, and a changed
  one does not use the reserved name "TM Math".
  * The exception in `deny.toml` is for `mathra` by name, not for OFL.
  * Its features `latin-modern` and `emoji` stay off: other fonts, other licences. `chem`
    is on, for `\ce`.
  * `deny.toml` needs a `skip` for `roxmltree` 0.20, beside the 0.21 that `resvg` brings.
* **Contract** (the orchestrator, before the tests):
  * `docs/architecture.md`, `pathlamp-draw`: "… ; the TeX of a formula → an SVG of outlines
    with its size in em, or the reason why not. Its feature `pictures` has formulas and
    bitmaps." The feature is in draw, core, tui and the binary, on by default in the binary
    only, as `tree-sitter` is.
  * `docs/command-signatures.md`, `doc.draw`: a parameter `as=text|svg?`, by default what the
    block can be: `text` for a diagram, `svg` for a formula; the other of the two gives the
    reason `unsupported`. For a `math` block the job's result is `{block, svg, width, height,
    depth}`: an SVG of outlines in `currentColor`, with no text, script or reference to
    anything outside it, and its size in em, `depth` the part below the baseline; or `{block,
    reason}`: `invalid` (wrong TeX, an unknown command, a character the font lacks, or nothing
    to draw), `too_large`, or `unsupported` (a build without `pictures`). `width` and
    `glyphs` do nothing to an SVG. Error 1002 (doc.not_a_diagram, the name stays) for a block
    that is neither.

Traps:

* `mathra::convert`, the documented call, is the wrong one: its SVG has a `<text>`, a
  `<title>`, a `<style>` and the TeX in its `<metadata>`, and the author's `style` and `id`
  from `\htmlStyle` and `\htmlId`. In the boxes, leave out the attributes of `Item::Group`.
* A colour in the boxes is the author's text: take letters, digits and `#`, else none.
* mathra reads what begins with `<math` as MathML, though told LaTeX. Refuse it.
* The ink passes the box: `MathBox::ink` is public and tells how far.
* **mathra can panic**: `\text{\hphantom\textcolor{blue}{x}}` does (`\vphantom` too), the only kind in
  34 million random texts. `catch_unwind` in `pathlamp-draw`, or `doc.draw` gives an error and
  no reason. The panic hook of `pathlamp-term` (`panics.rs`) still prints the message when the
  viewer ends; formula-bitmaps cures that.
* An overflow of the stack cannot be caught and ends the viewer. 30 matrices in each other
  needed more than 128 kB in a release build, and 1 MB was enough in a debug build. Call
  mathra only on a job's thread (2 MB).
* `draw_block` in the core's `commands/doc.rs` refuses all but mermaid, and `told` in
  `draw.rs` knows only rows of text. `source_of` there is for code: a formula has its `tex`.
* `notice_texts` in `xtask/src/licences.rs` reads the top folder of a package only. The font's
  licence is in mathra's `fonts/`, and the package has no licence text of its own: both go
  into `THIRD-PARTY.md` by hand, as mermaid's did. mathra's `LICENSE-MIT` is at the top of its
  repository, at the commit named in the package's `.cargo_vcs_info.json`.
* mathra names no minimum Rust: build with 1.92 first of all.

## Acceptance criteria

- [x] `doc.draw` of a fraction, roots, a matrix, aligned equations, sums, cases and `\ce` gives
      an SVG with no other elements than `svg`, `defs`, `path`, `g`, `use`, `rect`, `line` and
      `ellipse`, no reference but to a `#` id in it, and no address but SVG's namespace.
- [x] `\href`, `\url`, `\class`, `\htmlId` and `\htmlStyle` leave nothing of what they name in
      it, nor does a colour that is no name or number.
- [x] `invalid`: an unknown command, an open brace, a character the font lacks, a macro without
      end, 65 levels, an empty formula, `\phantom{x}` alone, a width below zero, `<math`.
      `too_large`: over each of the three limits.
- [x] Hostile TeX has its answer within 1 second in a release build.
- [x] Property: no text of random TeX words makes `pathlamp-draw` panic; the panic above is
      `invalid`.
- [x] `width`, `height` and `depth` hold all the ink, also of a bold italic f at the end and of
      a `\cancel`.
- [x] `--acknowledgements` holds the STIX copyright notice, the whole OFL-1.1 and mathra's MIT
      licence with its copyright line; a test looks for them.
- [x] `cargo deny check` passes, the exception being for `mathra` by name.
- [x] A build with `--no-default-features` has no mathra, and says `unsupported`.
- [x] Diagrams have the results and errors they had.

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-core, pathlamp (the feature, the licences), xtask.
* **Depends on:** formulas-in-the-model; Andreas's answer on `ttf-parser`.
* **Commands:** `doc.draw` (`as=svg`).
* **Points:** 6 (4 before the limits of mathra were known).
* **Split roles** (P100).
* **Model:** opus.

## As built

* `formula.rs` in pathlamp-draw alone names mathra: it reads, weighs the tree (`formula/load.rs`), lays out and writes the SVG. `formula/tex.rs` and `tex/` read
  the author's TeX, expand the macros and write it anew, from the commands of `tex/list.rs`. A command that is wanted goes into that list, after a look in mathra's source at what it does with its arguments.
* Limits: 4 kB of TeX, 200,000 tokens of macros, 20,000 characters written, 65 levels, 10,000 cells of all tables, a weight of 1.5 million, 10,000 parts, 1000 em.
* The SVG of a formula is not kept in the core's store: formula-bitmaps keeps the bitmap.
* Not drawn though people write it: a command defined anew by way of a copy of itself (`\let\old\vec`, then `\renewcommand{\vec}[1]{\old{#1}}`). In `eqnarray` large fractions in rows below each other touch.

**Verified** 2026-12-27 by the orchestrator: all of the guard and each diff read; 17 of the 18 red commits proven by `red`, the other by hand, as its test overflows the stack and dies (it passes after the fix); full `ci` with `main`
in it: 12,978 passed and one failed, which asked for `tree-sitter` to be the only default feature. The test was mended and run, as were the steps of `ci` after the tests, and the builds without the feature. Two opus reviews: the first turned the guard round, the second tried
1.4 million texts and found no abort; its findings are mended. After them the implementer ran 1.2 million more: at most 0.53 s and 63 MB. Not tried: the SVG in a browser; Windows and macOS.
