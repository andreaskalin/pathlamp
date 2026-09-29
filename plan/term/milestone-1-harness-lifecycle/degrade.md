# Style degradation

As a reader
I want a heading styled in the theme's colours to still be readable
on a terminal that cannot show them
so that every document looks right on the terminal I actually have,
not only on the one the theme was designed for.

## Refinement

* One pure function, `degrade(style: theme::Style, caps: &Caps) ->
  theme::Style`, called exactly once, at the boundary between
  `codeless-theme`'s abstract styles and whatever `codeless-term`
  sends to the screen. No widget and no other crate emits raw colours
  or attributes; everything goes through this function.
* Colour cascade: RGB → nearest colour in the 256-colour cube → nearest
  of the 16 ANSI colours → mono (bold/reverse/underline only),
  stopping at whatever `caps.colour_depth` allows.
* Attribute fallbacks: undercurl → plain underline when
  `caps.underline_style` lacks undercurl; strikethrough → the text
  wrapped in `~…~` when `caps.strikethrough` is false; italic → plain
  (or underline, per theme choice) when `caps.italic` is false.
* This story only consumes `Caps`; it does not fill it. In this
  milestone `Caps` comes solely from `env-caps` (environment and
  overrides). Milestone 2's query engine upgrades the same `Caps`
  fields (for example, a `TERM=xterm-kitty` guess for colour depth
  becomes a query-confirmed one); `degrade` itself does not change
  when that lands; it keeps calling the same function with whatever
  `Caps` it is given.
* Nearest-colour matching is deterministic: same RGB input and same
  `Caps` always produce the same output, so degraded output is
  snapshot-testable.
* Out of scope: deciding *when* to re-run degradation (that is the
  caller's job, e.g. on a capability upgrade or resize); this story
  is the pure function only.

## Acceptance criteria

- [x] An RGB style degrades to the correct nearest 256-colour cell for
      a documented worked example (fixed input, fixed expected
      output).
- [x] The same RGB style degrades to the correct nearest one of the 16
      ANSI colours when `caps.colour_depth` is `ansi16`.
- [x] Undercurl degrades to plain underline when
      `caps.underline_style` does not include undercurl.
- [x] Strikethrough text degrades to `~text~` when `caps.strikethrough`
      is false.
- [x] Property test: for any style and any `Caps`, degrading twice
      gives the same result as degrading once (idempotent), and the
      result never uses a colour depth or attribute the `Caps` lacks.

## Execution notes

* **Crates:** codeless-term (consumes `codeless-theme::Style` as
  input and output; does not modify `codeless-theme`).
* **Commands:** none.
* **Depends on:** env-caps.
* **Model:** sonnet.
