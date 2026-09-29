# Running under the web shell runtime

As an implementer of a later story
I want codeless-web to detect whether it is running standalone or
under the web shell runtime and adapt accordingly
so that the same binary serves both, and the thin app in the web
shell's own repository has a stable surface to build against.

## Refinement

* The web shell's actual runtime API is not yet defined — it is
  planned in the web shell repository and gated on Andreas
  (see this milestone's ⚠️). This story therefore defines only the
  codeless side of the boundary: a mode flag and the local shim the
  design notes require ("web shell apps must also run standalone,
  with a local runtime shim"), not a concrete integration against an
  API that does not exist yet. Where a detail cannot be pinned down
  because the other side is unspecified, this story keeps the surface
  narrow rather than guessing at the web shell's shape.
* `codeless-web` gains a mode distinction: standalone (the milestone 1
  behaviour — its own HTTP server, its own token/cookie security) and
  embedded (running as content inside a host page, where session
  discovery, sizing and possibly authentication are supplied by the
  host instead of generated locally). The trigger for embedded mode
  is an explicit flag or environment variable, never autodetected
  from request headers, so the security posture from milestone 1
  cannot be silently weakened by a page pretending to be a host.
* In embedded mode, the security guarantees from `web-security`
  (loopback bind, Host/Origin checks, root confinement, HTML
  sanitising, CSP) still hold; only the token/cookie issuance step is
  the part that may be supplied differently by a host runtime. This
  story does not relax any of them.
* Out of scope: the actual TypeScript app in the web shell repository,
  and any wire format the future runtime API uses — those are defined
  when that project's own plan reaches this point, not invented here.

## Acceptance criteria

- [ ] `codeless-web` started with no embedded-mode flag behaves
      exactly as milestone 1 specifies: its own server, its own
      token/cookie flow.
- [ ] `codeless-web` started with the embedded-mode flag skips
      generating its own one-time URL and instead reads session
      identification from the mechanism this story defines (an
      environment variable or a supplied argument), observable in a
      test that sets it and asserts no URL is printed.
- [ ] In embedded mode, the security checks from `web-security`
      (Host allow-list, Origin check, root confinement, CSP header)
      are still enforced on every request — a regression test reuses
      the `web-security` story's fixtures against embedded mode.
- [ ] `codeless-web --help` documents both modes and states plainly
      that the embedded mode's host contract is provisional, pending
      the web shell project's own runtime API.

## Execution notes

* **Crates:** codeless-web.
* **Commands:** none.
* **Depends on:** web/milestone-1.
* **Model:** sonnet.
