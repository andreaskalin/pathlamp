# A long line full of markup opens in time in proportion to its length

As a reader of files I did not write
I want one very long line of markdown not to freeze the viewer
so that no file can hang it.

## Refinement

* **Found 2026-12-23** by the second implementer of align-older-losses; older.
* Parsing the inline markup of one line costs the square of its length:
  a line of 100 kB dense with markup takes 0.5 s in release, and 8 s in a
  table cell. Text without markup is not affected. Which step it is was not
  looked into: a place is probably turned into an offset by walking the line
  from its start for every node (`offsets`, `unescape_pipes`, `line_shifts`
  and `anchor_literal` in `crates/pathlamp-markdown/src/inlines.rs`).
* Against the rule that no command blocks the main loop, and a file anyone
  can send: **do it early**.

## Acceptance criteria

- [x] What costs the time is recorded here, for a paragraph and a cell.
- [x] Twice the length takes about twice the time, from 100 kB to 1 MB, for
      emphasis, links, code spans, images with markup in the alt text, and
      escaped pipes, in a paragraph and in a table cell (a budget with a wide
      margin, as the other cost tests have).
- [x] The spans and their places are the same as before (property against
      the old way, kept in the tests or in a probe).

## Execution notes

* **Crates:** pathlamp-markdown. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

Measured in release with timers in a copy of the crates (not committed):
one `parse` of one line, total milliseconds at 50 / 100 / 200 kB. A dash
is a length not run (the one before took over 4 s).

**comrak is not quadratic for any input measured**: `parse_document`
takes 20 ms or less at 200 kB everywhere. All of the square is ours.

| input (unit repeated) | paragraph | heading | cell | what costs it (at 100 kB, ms) |
|---|---|---|---|---|
| plain words | 7/7/6 | 1/2/5 | 2/4/9 | linear |
| emphasis `*a* **b** ~~c~~` | 664/2646/10489 | 665/2634/10512 | 2756/12354/- | paragraph: `anchor_literal` 2456, `Ctx::pos` 157; cell: `unescape_pipes` 9426, `anchor_literal` 2690 |
| links `[a](u) b` | 848/2125/7338 | 460/1824/7244 | 1699/6798/- | paragraph: `anchor_literal` 2012, `pos` 94; cell: `unescape_pipes` 4944 |
| code `` `a` b `` | 668/2675/10686 | 668/2664/10598 | 1909/7552/- | paragraph: `anchor_literal` 2573, `pos` 93; cell: `unescape_pipes` 4936 |
| images `` ![*a* `b` c](u) `` | 359/1421/5653 | 359/1424/5640 | 1980/7906/- | paragraph: `anchor_literal` 1283, `pos` 121; cell: `unescape_pipes` 6492 |
| autolinks `<http://a.b> www.x.com` | 260/1013/4046 | 256/1012/4063 | 1227/4902/- | as above |
| emails `a@b.co` | 472/1868/7456 | 488/1869/7449 | 2063/8246/- | as above |
| escaped pipes with markup `a\|b *c*` | 131/515/2038 | 133/517/2040 | 1232/4905/- | paragraph: `anchor_literal` 408, `pos` 93; cell: `unescape_pipes` 4387 |
| unmatched backticks `` `a ``b `` | 285/1139/4569 | 286/1140/4556 | 992/3938/15893 | as above |
| escapes and entities `a\*b &amp;`, pipes alone `a\|b` | under 10 | under 10 | under 10 | linear: comrak gives one text node |
| unmatched `*`, unmatched `[`, undefined `[a]` | under 20 | under 20 | under 20 | linear |

Other shapes (not one line of text, the same parser):

| input | 50/100/200 kB | what costs it |
|---|---|---|
| one table row of many cells | 325/1260/4932 | `anchor_literal` 1018, `Ctx::pos` 203 (from `spans` and `rows`) |
| a paragraph of many short lines | 115/361/1377 | the lookup `shift` in `level`, a linear search of `shifts`: 322 |
| many table rows, many paragraphs | under 60 | linear |

* `anchor_literal` (`inlines.rs`): for every literal text node it looks
  for the line's start and end, and then finds every occurrence of the
  text from the previous sibling to the end of the line.
* `unescape_pipes` (`inlines.rs`): walks the cell from its first byte,
  twice per node.
* `Ctx::pos` (`blocks.rs`) is `TextStore::offset_to_pos`
  (`pathlamp-text`), which counts the column's characters from the start
  of the line, twice per span. Smaller, and quadratic too: 618 ms of
  the emphasis line at 200 kB, so about 15 s at 1 MB. The story's notes
  do not name it. It can be fixed in `Ctx`, by counting on from a known
  position, without changing `pathlamp-text`.
* `offsets`, `line_shifts` and `include_escape` cost next to nothing.

Tests:

* `tests/inline_cost_budget.rs`, `tests/inline_lines_budget.rs`: ratios
  of times, debug build. Four times the length in under eight times the
  time (today about 16); one mixed line in a paragraph and a cell also
  at 128 KiB and 1 MiB in under sixteen times. Tried against a rough fix
  in the copy: all passed, in about 6 s; today they take about 2 minutes.
* `tests/span_places.rs` (guards): expected spans for five mixed inputs,
  and properties of long generated lines.

Found on the way, **older than this story and not fixed by it**: in a
cell with both wide characters and escaped pipes a later span can be
misplaced. `| a | `` `a\|b` `` a\|b 日本 *a* |`: the emphasis starts one
byte late. `| a | a\|b [*日* a\|b](u "t") |`: a text in the link ends
past it. The property for cells therefore has lines with one or the
other, never both. "The same as before" keeps these places as they are.

## Implementer's notes (2026-12-23)

All in `crates/pathlamp-markdown`; no contract, no dependency.

* `anchor_literal`: a text that is at comrak's place is taken there. For
  the others, the texts of all siblings to come on the line are found in one
  walk over it (new `places.rs`, an Aho-Corasick automaton). A cursor was
  not enough: a text that is nowhere on the line (`&nGt;1`, or a NUL read
  as a space) is searched for to the line's end every time, and after some
  links and code spans over lines comrak's columns are off by any length.
* `unescape_pipes`: every `\|` of the text is found once, and a place is a
  binary search in them.
* `Ctx::pos`: a column is counted on, or back, from the last position asked
  for, when that is on the same line.
* `shifts` is a map by line. A break is not looked for at its parent's end,
  where its range is empty anyway (a hostile shape scanned on every time).

Release, one `parse`, milliseconds (before at 100 kB, on a loaded machine;
after at 100 kB, 200 kB, 400 kB and 1 MB):

| input | before | after |
|---|---|---|
| emphasis, paragraph | 6318 | 15 / 40 / 90 / 245 |
| emphasis, cell | 20278 | 14 / 39 / 85 / 258 |
| links, paragraph | 6473 | 8 / 23 / 39 / 128 |
| links, cell | 13811 | 9 / 20 / 46 / 143 |
| code spans, cell | 14626 | 7 / 15 / 31 / 105 |
| images with markup, cell | 13202 | 12 / 25 / 54 / 172 |
| escaped pipes, cell | 8702 | 12 / 25 / 53 / 170 |
| many cells in a row | 655 | 9 / 19 / 41 / 84 |
| many lines | 339 | 15 / 36 / 104 / 292 |
| different texts that are nowhere on the line | 1606 | 11 / 21 / 46 / 155 |
| columns off by a third of the line | 314 | 4 / 7 / 14 / 47 |
| texts that are all each other's ends | not run | 35 / 94 / 263 / 1071 |

The last one grows with the length to the power of one and a half: up to
some 800 different texts (runs of spaces after a NUL) end at the same place.

The spans are the same as before: a probe (not committed) compared the
parser of 1cf93b7e with this one over 5,000,000 random documents and the
729 markdown files of the repository, with 145,800 pieces of them changed
at random. No document differed; a tie broken the wrong way on purpose was
found within 36,000 documents.

**Verified (orchestrator, 2026-12-23):** `xtask red` 2 of 2 (16 tests); full
`xtask ci` passed. The acceptance tests are unchanged by the implementer; the
diff was read by the orchestrator. "Twice the length, twice the time" holds
for every input of the criteria; one contrived input (hundreds of texts that
are each other's ends, each after a NUL) grows as the length to the power 1.5,
1 s at 1 MB, and is left. The places of inline-places-parser are unchanged.
