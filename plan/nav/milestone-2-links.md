# Milestone 2 — Links

Goal: follow any link in a document to its target, including anchors
and line numbers, and come back. This turns the document model's
`Link` type into working navigation: resolving a target against the
filesystem, opening it at the right position, and reporting links
that point nowhere.

Phase: 2
Depends on: nav/milestone-1 (which needs core/milestone-2 session-state),
markdown/milestone-1.

Demo:
```
codeless ctl doc.open path=idea-review.md
codeless ctl doc.links | jq -r '.links[0].id'
codeless ctl nav.follow link=l1
codeless ctl nav.back
codeless run doc.links path=README.md check=true | jq '.links[] | select(.broken)'
```

## Design notes (apply to all stories)

* Resolution order for a relative target: relative to the document's
  directory, then relative to the project root.
* The project root is the nearest ancestor containing `.git`, else
  the directory codeless was started in.
* Anchors use the slugs from the markdown track. A target may carry a
  line: `file.md#L10`, `file.rs:12:5`.
* Targets outside the project root are allowed but reported as such
  in the result, so a client can show it.
* External URLs: in this milestone `nav.follow` returns the URL and
  does nothing else; the client shows it in its message line
  (`docs/decisions.md`, P13). Copying it and the open policy
  (`copy | command | ask`) are term 3's story `external-url-policy`,
  since they need `clip.copy` and the `config` options. Emitting the
  hyperlink escape sequence is `codeless-term`'s responsibility.
* `nav.follow` returns `{ kind, location?, url? }` (P14): `kind` is
  `location` for a target that was opened, `external` for a URL;
  milestone 3 adds `directory`, `image`.
* Ordering: resolve, then follow, then external-urls and link-check
  (link-check needs only resolve; it may run beside follow in a
  separate worktree if they touch different files, but both edit
  `commands/doc.rs` or `commands/nav.rs` registration, so run them in
  sequence).

## Stories

* [x] [Link resolution](milestone-2-links/resolve.md) — 5 pts
* [x] [Following links](milestone-2-links/follow.md) — 5 pts
* [ ] [External URLs](milestone-2-links/external-urls.md) — 2 pts
* [ ] [Broken links](milestone-2-links/link-check.md) — 3 pts

Total: 15 pts
