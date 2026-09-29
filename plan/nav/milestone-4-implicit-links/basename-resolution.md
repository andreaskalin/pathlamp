# Bare file names

As a reviewer of agent-written code
I want a file mentioned by name alone, without its directory, to
still become a link
so that "see command-api.md" works even though the file actually
lives in `docs/`.

## Refinement

* A candidate with no directory component (`command-api.md`, not
  `docs/command-api.md`) resolves by suffix match against the
  project's walked file list, using the same `ignore`-aware walker
  the directory stories use — but with ignore rules **on** by
  default here, since this is closer to project search than to the
  directory view, matching the milestone 3 design note that ignore
  rules default on in project search.
* Suffix match: the candidate matches any walked file whose path ends
  with it as a path suffix (`command-api.md` matches
  `docs/command-api.md`).
* Exactly one match: resolves as an ordinary `implicit-path` link, the
  same as a verified candidate in `path-detection`.
* More than one match: produces a `results` document listing the
  candidates (`docs/architecture.md`'s document kinds already include
  `results`) instead of guessing one — "only verified implicit links
  ... no guessing" applies to ambiguity as much as to non-existence.
* Zero matches: no link, same as an unverified candidate.

## Acceptance criteria

- [ ] A bare mention of a file name that exists exactly once in the
      project resolves to an `implicit-path` link at that file.
- [ ] A bare mention matching two files in the project (same name,
      different directories) produces a `results` document listing
      both candidates instead of a link.
- [ ] A bare mention matching zero files in the project produces no
      link.
- [ ] A file inside a `.gitignore`-excluded directory is not offered
      as a basename match.
- [ ] `codeless run doc.links path=notes.md | jq -r '.links[] |
      select(.kind == "implicit-path") | .target'` includes the
      resolved bare file name, matching the milestone demo.

## Execution notes

* **Crates:** codeless-nav, codeless-fs.
* **Commands:** doc.links (through the link provider).
* **Depends on:** path-detection.
* **Model:** sonnet.
