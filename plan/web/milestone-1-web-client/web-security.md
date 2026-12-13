# Security

As a user on a remote machine
I want the web client to be safe to expose even to other local users
on the same host
so that opening it over an ssh port forward never becomes the weakest
point in my setup.

## Refinement

* Security-sensitive design: follows the execution guide's escalation
  policy (item 3) from the start, not as an afterthought.
* Loopback only: `pathlamp-web` binds `127.0.0.1` and refuses any
  other bind address unless TLS is configured, the posture research
  section A3 credits to zellij ("makes this non-disableable").
* A token is mandatory even on loopback, since — per the same section
  — "any local user can reach a loopback port." On launch,
  `pathlamp-web` prints a one-time URL with a random token (the
  Jupyter pattern); the first request exchanges it for an `HttpOnly;
  SameSite=Strict` cookie, after which the token is removed from the
  URL and rejected if reused there. Only a hash of it persists, and it
  never appears in a WebSocket URL — the cookie authenticates the
  WebSocket too, avoiding the known Jupyter complaint.
* `Host` is checked against an allow-list on every request (DNS
  rebinding defence); `Origin` is checked on the WebSocket upgrade,
  since WebSockets are not protected by CORS. No permissive CORS
  headers are sent.
* Raw HTML embedded in rendered markdown is sanitised, and a strict
  Content-Security-Policy header is set on every response, so a
  malicious README cannot become script execution against an origin
  that can read the project's files.
* File access is confined to the project root, resolving symbolic
  links before the confinement check.
* Out of scope: encrypting the loopback connection — TLS only matters
  for a non-default bind address, which this story does not enable.

## Acceptance criteria

- [ ] A non-loopback `--bind` with no TLS configured refuses to start
      and prints why.
- [ ] A request to any route, including WebSocket, without the
      one-time token or a valid session cookie is rejected (401/403).
- [ ] After the first token exchange, the response sets a cookie with
      `HttpOnly` and `SameSite=Strict`, and the token is no longer
      accepted from the URL on a second request.
- [ ] A request with a `Host` header not on the allow-list, or a
      WebSocket upgrade with an `Origin` not on it, is rejected before
      any handler logic runs.
- [ ] A fixture markdown file containing a raw `<script>` tag renders
      with the tag neutralised, and the response carries a
      Content-Security-Policy header.
- [ ] A request for a path using `../`, or a symlink resolving outside
      the project root, is rejected as not-permitted, not served.

## Execution notes

* **Crates:** pathlamp-web.
* **Commands:** none.
* **Depends on:** web-server.
* **Model:** opus.
