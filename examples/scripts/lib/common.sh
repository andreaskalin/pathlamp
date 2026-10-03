# Shared by the example scripts; sourced, never run on its own.
#
# Gives a script its own headless server in a private runtime directory
# (`cargo xtask scripts` sets XDG_RUNTIME_DIR; run by hand, a fresh one
# is made), closes it with `session.close` when the script ends, and
# helps keep the output free of anything that differs between machines.

set -eu

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)
cd "$ROOT"

OWN_RUNTIME=
if [ -z "${XDG_RUNTIME_DIR:-}" ]; then
    XDG_RUNTIME_DIR=$(mktemp -d "${TMPDIR:-/tmp}/cl-example.XXXXXX")
    OWN_RUNTIME=$XDG_RUNTIME_DIR
fi
export XDG_RUNTIME_DIR
unset CODELESS_SOCKET
SESSION=example
SERVER_PID=

cleanup() {
    codeless ctl --session "$SESSION" session.close >/dev/null 2>&1 || true
    if [ -n "$SERVER_PID" ]; then wait "$SERVER_PID" 2>/dev/null || true; fi
    if [ -n "$OWN_RUNTIME" ]; then rm -rf "$OWN_RUNTIME"; fi
}
trap cleanup EXIT

# ctl ARGS...: `codeless ctl` against this script's session.
ctl() { codeless ctl --session "$SESSION" "$@"; }

# start_server: serve a 40x8 headless session and wait until it answers,
# polling `rpc.ping` a bounded number of times.
start_server() {
    codeless serve --headless --session "$SESSION" --size 40x8 &
    SERVER_PID=$!
    local tries=0
    until ctl rpc.ping >/dev/null 2>&1; do
        tries=$((tries + 1))
        if [ "$tries" -gt 400 ]; then
            echo "server did not come up" >&2
            exit 1
        fi
        kill -0 "$SERVER_PID" 2>/dev/null || { echo "server exited" >&2; exit 1; }
        sleep 0.05
    done
}

# plain: print stdin with the repository root replaced by <root>.
plain() { sed "s|$ROOT|<root>|g"; }
