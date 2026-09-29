# Milestone 2 — Links

Goal: follow any link in a document to its target, including anchors
and line numbers, and come back. This turns the document model's
`Link` type into working navigation: resolving a target against the
filesystem, opening it at the right position, and reporting links
that point nowhere.

Phase: 2
Depends on: nav/milestone-1, markdown/milestone-1.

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
* External URLs: policy option `open = copy | command | ask`. The
  default copies the URL to the clipboard and shows it. It is also
  emitted as a terminal hyperlink where supported, so the local
  terminal can open it. Emitting the hyperlink escape sequence itself
  is `codeless-term`'s responsibility, not this track's; this
  milestone only decides the policy and copies the URL.

## Stories

* [ ] [Link resolution](milestone-2-links/resolve.md) — 5 pts
* [ ] [Following links](milestone-2-links/follow.md) — 3 pts
* [ ] [External URLs](milestone-2-links/external-urls.md) — 3 pts
* [ ] [Broken links](milestone-2-links/link-check.md) — 2 pts

Total: 13 pts
