# JSON formatted, with every line mapped to the file



## Refinement

As a reader of JSON a program wrote on one line
I want it shown indented, one value per line
so that I can read its structure.

## Acceptance criteria

* A pure formatter (no I/O): JSON text in, formatted text out, with a
  map from every formatted position to the source offset it shows, as
  the layout's other source mapping does. Two spaces of indent; an
  empty object or array stays `{}` / `[]`; strings are never
  re-escaped (the source bytes of a string are shown as they are,
  sanitised as all file text is).
* It plugs into the layout as a transform of a source document, the way
  wrapping does; find where in the layout crate (adjust against the
  code). Highlighting keeps working on the formatted text.
* Invalid JSON: the formatter says where it stopped; the view shows the
  original and the message.
* A property test: for any JSON value, the formatted text parses to the
  same value, and every formatted position maps to a source offset whose
  byte is the same token.

## Execution notes

* **Depends on:** - [ ] A one-line JSON document lays out indented; every line's source
      range is the part of the file it shows (property test, red first).
- [ ] Formatting changes no value (property test: parse(format(x)) =
      parse(x)).
- [ ] Invalid JSON shows the original with a message naming where it
      stopped.
* **Points:** 5.
* **Split roles:** yes (layout's source mapping).
* **Model:** opus.
