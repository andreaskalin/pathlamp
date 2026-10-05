# Light or dark background

As a reader
I want codeless to pick a light or dark theme automatically to match
my terminal
so that I am not staring at light text on a light background the
first time I open a file in an unfamiliar terminal.

## Refinement

* Uses the OSC 11 (background colour) query through `query-engine`'s
  batch and deadline; it does not open a second query round trip of
  its own.
* The returned RGB value's luminance decides light or dark; below a
  fixed threshold is dark, at or above is light. The threshold and
  the exact luminance formula are an implementation choice for this
  story, not specified by the research; record the choice in a code
  comment since the research does not verify it.
* If the query times out, is not answered (some terminals never
  answer OSC 11), or the terminal is not queried at all
  (`--no-query`), the fallback is dark, consistent with the design
  stance that codeless never blocks or guesses wrong in a way that
  breaks rendering.
* An override exists (`--background=light|dark`) and always wins,
  independent of any query result.
* `markless`'s `term_query.rs` is a reference implementation (MIT
  licence) for the OSC 11 parsing and can be consulted for the reply
  format, but is not copied wholesale; any code actually ported keeps
  its copyright notice per `THIRD-PARTY.md` and `architecture.md`'s
  rule on ported code.
* Selecting the theme itself (light vs. dark theme file) is a
  consumer of this result, in `codeless-theme`/`codeless-core`; this
  story's scope ends at producing `caps.background` (or an equivalent
  field) with light/dark/unknown and its source.

## Acceptance criteria

- [x] Harness test: feeding a dark-background OSC 11 reply (a low
      luminance RGB) results in the dark theme being selected.
- [x] Harness test: feeding a light-background OSC 11 reply results
      in the light theme being selected.
- [x] Harness test: no OSC 11 reply within the deadline falls back to
      dark.
- [x] `--no-query` also falls back to dark without sending an OSC 11
      query (verified by absence of the query bytes on the PTY).
- [x] A CLI override (`--background=light`) selects the light theme
      even when a dark-background reply is fed.

## Execution notes

* **Crates:** codeless-term.
* **Commands:** term.caps.
* **Depends on:** query-engine.
* **Model:** sonnet.
