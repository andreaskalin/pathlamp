# A NUL in markdown is no white space

As a reader of a damaged file
I want a NUL to be a strange character and nothing else
so that it makes no heading or list of a line that is none.

## Refinement

* **Found 2026-12-30** by the review of comrak-1, older than it, and seen in a release build: `#`, NUL, `a` is a heading; `-`, NUL, `a` a list; four NULs and `a` indented code; a line of one NUL parts a paragraph. By CommonMark a NUL is U+FFFD, which is no white space.
* A NUL is read as a space before the text goes to comrak, since comrak was said to put a character of three bytes in its place and to shift the columns. It has not done so while parsing since 0.48.
* **To look at first:** whether the replacement can go, or a stand-in of one byte that is no white space and no markup is better; who relies on "a NUL is a space" (`rare_places.rs`, `formula_losses.rs`, layout's `inline.rs`). What a span holds must be safe on the screen: the replacement for display is tested as a command and on a terminal.

## Acceptance criteria

- [x] The five cases above are read as paragraphs of text, the NUL shown as in a plain text file, and its source ranges are exact.
- [x] No raw NUL reaches the terminal, a copy or the text of a sent selection unless it does today for a text file.
- [x] A property test: a NUL in the place of an ordinary letter gives the same blocks.

## Execution notes

* **Crates:** pathlamp-markdown, pathlamp-layout. Split roles (sanitising).
* **Points:** 2. **Model:** sonnet.

## As built (2026-12-31)

* The replacement is gone and there is no stand-in: comrak 1.4 keeps a NUL while it parses and reads it as U+FFFD, which is punctuation beside `*` and `_`. The layout takes a NUL for no blank any more. It is shown as `^@`.
* `reader.rs`, our own reader of addresses, ended them at a NUL, where comrak does not; a formula could have begun in one. Mended with a red commit of its own.
* `red` proven for c765e6e47, a57b4dd2b and 10319cf53.
* **Verified:** a fresh review ("join it"; four million random documents against the same with U+FFFD; no raw NUL in `pathlamp render`, in the viewer, in its messages or its title), `ci --affected` (11,311 passed).
* **Known limits:** `www.a`, NUL, `b.com` is a link where U+FFFD would end it (comrak); the viewer refuses to follow it. The `widths` of a table in `doc.blocks` count a NUL, as every control character, as no column; the layout does not use them. A formula with a NUL is not drawn.
* Not tried: `pathlamp ctl` with a NUL, implicit symbol links with an index.
