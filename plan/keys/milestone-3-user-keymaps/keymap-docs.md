# Generated cheat sheet

As a reader
I want a cheat sheet of the keys that are actually bound right now
so that I don't have to guess whether a documented key still matches
what I customised.

## Refinement

* `keys.effective format=markdown` is a new parameter on the existing
  `keys.effective` command, not a new command. It returns the
  effective map for every context as Markdown instead of the default
  JSON: one heading per context, one table per context with columns
  key notation, command and origin.
* Aliases of the same command in the same context are collapsed onto
  one row (a comma-separated key list), not repeated rows, so the
  sheet reads as documentation rather than a raw binding dump.
* A binding whose command is `unbind` is omitted from the Markdown
  output entirely — there is nothing to show a reader.
* Because the source is `keys.effective`, the cheat sheet always
  matches whichever profile and user layer are actually active; this
  is the payoff named in milestone 2's design notes ("the help screen
  and the cheat sheet are generated from the effective map, so they
  are always right").
* Out of scope: a rendered, paginated help screen inside the terminal
  UI. That is a `tui`-track story that calls this command and displays
  the result; this story only produces the Markdown text.

## Acceptance criteria

- [ ] `codeless run keys.effective context=document format=markdown`
      returns a Markdown document with a heading for the context and
      a table row per distinct command.
- [ ] Two keys bound to the same command in the same context (for
      example `H` and `ctrl-o`, both bound to `nav.back` in the vi
      profile) appear as a single row listing both keys.
- [ ] A key bound to `unbind` does not appear anywhere in the Markdown
      output.
- [ ] Running `codeless run keys.profile name=emacs` and then
      regenerating the cheat sheet reflects the emacs profile's
      bindings instead of the previous profile's.
- [ ] Omitting `format` still returns the milestone-1 JSON shape
      unchanged (no regression).

## Execution notes

* **Crates:** codeless-core (where keys.effective is implemented).
* **Commands:** keys.effective (extended with format=markdown).
* **Depends on:** keys/milestone-1 (layers).
* **Model:** haiku.
