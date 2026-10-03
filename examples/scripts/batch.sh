#!/usr/bin/env bash
# Demonstrates: ctl --batch, one JSON-RPC request per line on stdin and
# one response per line on stdout, matched by id. An unknown command is
# an error response, not a failure of the batch.
. "$(dirname "$0")/lib/common.sh"
start_server

ctl --batch <<'REQUESTS' | plain
{"jsonrpc":"2.0","id":1,"method":"rpc.ping"}
{"jsonrpc":"2.0","id":2,"method":"doc.open","params":{"path":"fixtures/markdown/blocks.md"}}
{"jsonrpc":"2.0","id":3,"method":"no.such.command"}
REQUESTS
