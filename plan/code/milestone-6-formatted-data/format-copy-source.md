# A selection in a formatted view copies the original text



## Refinement

As a reader copying from a formatted file
I want the copy to be the original text
so that what I paste is what the file holds.

## Acceptance criteria

* A selection in a formatted view maps through the source map to a
  source range; yank copies those bytes (as sanitised copies are made
  today). Option `format.copy = source|shown`, default `source`.

## Execution notes

* **Depends on:** - [ ] Copying a selection of formatted JSON gives the original compact
      text; with `format.copy = shown` the indented text.
* **Points:** 2.
* **Split roles:** no.
* **Model:** sonnet.
