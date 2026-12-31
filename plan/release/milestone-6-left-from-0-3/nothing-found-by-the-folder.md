# No program and no settings are taken from the folder one stands in

As a reader who opens other people's projects
I want the folder I stand in never to decide what runs or what is read as mine
so that an unusual setting of mine is not a way in.

## Refinement

* **Found 2026-12-31** by two reviews; older. Both need an unusual setup of the reader's own, so they wait for 0.7.
* A relative `PATHLAMP_CONFIG` (`config.toml`) reads the file of whatever folder pathlamp is started in, with its keys and commands (seen; `crates/pathlamp-config/src/file.rs`).
* With `.` or an empty entry in `PATH`, the program of `nav.external_command` and of `clipboard = "command:…"` may be found in the project (read, not seen). Elsewhere pathlamp passes over such entries.
* **For Andreas:** shall a relative `PATHLAMP_CONFIG` be reported and not read? Recommended: yes. `--config` may still be relative.

## Acceptance criteria

- [ ] What Andreas answers for `PATHLAMP_CONFIG`, with a message that says how to write it.
- [ ] Every program is looked up in one way, which passes over `.`, relative and empty entries.

## Execution notes

* **Crates:** pathlamp-config, pathlamp-platform, pathlamp-tui
* **Depends on:** nothing
* **Points:** 2. **Model:** opus (security)
