#!/usr/bin/env bash
# Demonstrates: events.subscribe with --stream. The first line is the
# response; an event line follows once a command triggers it.
. "$(dirname "$0")/lib/common.sh"
start_server

exec 3< <(ctl --stream events.subscribe 'patterns=["doc.*"]')
# Never wait for an event forever: read with a timeout.
read -r -t 20 -u 3 response
echo "subscribed: $response"

ctl doc.open path=fixtures/markdown/blocks.md >/dev/null
read -r -t 20 -u 3 event
echo "event: $(printf '%s' "$event" | sed 's/.*"name":"\([^"]*\)".*/\1/')"
