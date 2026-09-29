# Command strings

As a script author
I want to write commands as `method key=value key2=value2` and get
the same parsing everywhere
so that a command I type at the prompt, bind to a key, or pass to
`codeless run` behaves identically.

## Refinement

* One function, `parse_command_string(&str) -> (String, Value)`,
  splits a string like `nav.back count=2` into a method name and a
  JSON object of parameters. It is the single implementation used by
  the command line (`run-cli`), key bindings and the prompt; none of
  those may re-implement parsing.
* The JSON-or-string rule for values, per `docs/command-api.md`:
  `count=3` parses as the JSON number `3`; `path=a.md` parses as the
  string `"a.md"` because it is not valid JSON; `path='"3"'` parses as
  the JSON string `3` (quoted explicitly) rather than the number.
* Quoting: a value containing whitespace must be quotable (shell-style
  single or double quotes) so `path="my file.md"` parses as one
  key/value pair, not two.
* A matching `format_command_string(&str, &Value) -> String` produces
  a string a human could type, choosing minimal quoting.
* Values that are JSON objects or arrays (`--json`-style structured
  parameters) are accepted as a value too, for commands that take
  nested parameters, not only flat key/value pairs.
* Malformed input (an unterminated quote, a key with no `=`) is a
  usage error, not a panic, and is reported with enough detail to
  point at the offending token.
* Property test: for arbitrary generated method/parameter pairs,
  `parse_command_string(format_command_string(method, params)) ==
  (method, params)`.

## Acceptance criteria

- [ ] `parse_command_string("nav.back count=2")` returns method
      `"nav.back"` and params `{"count": 2}` (a JSON number, not a
      string).
- [ ] `parse_command_string("doc.open path=a.md")` returns params
      `{"path": "a.md"}` (a JSON string, since `a.md` is not valid
      JSON).
- [ ] `parse_command_string(r#"doc.open path='"3"'"#)` returns params
      `{"path": "3"}` where `"3"` is the JSON string `"3"`, not the
      number 3.
- [ ] `parse_command_string("view.scroll lines=5")` and a value
      containing a quoted space (`path="my file.md"`) both parse to a
      single key each, verified on the quoted-space case.
- [ ] Malformed input (unterminated quote) returns an error rather
      than panicking, with a message identifying the problem.
- [ ] Property test: for randomly generated method names and JSON
      parameter objects, `parse(format(x)) == x` holds, run via
      `proptest`.

## Execution notes

* **Crates:** codeless-command.
* **Commands:** none.
* **Depends on:** command-registry.
* **Model:** sonnet.
