#!/bin/sh
# Install smoke test: installs the `pathlamp` binary the way a user
# would and checks that `pathlamp --version` names the workspace version.
# A build from a path may say its commit after it, `pathlamp 0.1.0
# (3f2a91c)`; the published crate says the version alone.
#
#   scripts/install-smoke.sh --registry                 cargo install pathlamp
#   scripts/install-smoke.sh --path crates/pathlamp     before the publish
#   scripts/install-smoke.sh --container podman         --registry, in a
#                                                       container without the
#                                                       repository
#
# Installs into a temporary --root, never into ~/.cargo/bin. For
# --registry the install is retried for a while: the crates.io index
# can take a few minutes to show a crate that was just published.
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
repo=$(dirname -- "$here")
mode=''
path=''
engine=''
expect=''

usage() {
    echo "usage: $0 (--registry | --path <crate dir> | --container <engine>) [--expect <version>]" >&2
    exit 2
}

while [ $# -gt 0 ]; do
    case $1 in
    --registry) mode=registry ;;
    --path) mode=path; path=${2:?}; shift ;;
    --container) mode=container; engine=${2:?}; shift ;;
    --expect) expect=${2:?}; shift ;;
    *) usage ;;
    esac
    shift
done
[ -n "$mode" ] || usage

if [ -z "$expect" ]; then
    # The version of the workspace, from the root manifest, when the
    # repository is there.
    expect=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p;}' "$repo/Cargo.toml")
fi
[ -n "$expect" ] || { echo "install-smoke: no version to expect; pass --expect" >&2; exit 2; }

if [ "$mode" = container ]; then
    exec "$engine" run --rm \
        --volume "$here/install-smoke.sh:/install-smoke.sh:ro" \
        docker.io/library/rust:1 sh /install-smoke.sh --registry --expect "$expect"
fi

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT

if [ "$mode" = path ]; then
    cargo install --locked --path "$path" --root "$root"
else
    attempt=1
    until cargo install --locked pathlamp --version "=$expect" --root "$root"; do
        [ "$attempt" -lt 10 ] || { echo "install-smoke: cargo install failed" >&2; exit 1; }
        attempt=$((attempt + 1))
        echo "install-smoke: retrying in 60 s (attempt $attempt of 10)" >&2
        sleep 60
    done
fi

actual=$("$root/bin/pathlamp" --version)
ok=''
if [ "$actual" = "pathlamp $expect" ]; then
    ok=yes
elif [ "$mode" = path ]; then
    commit=${actual#"pathlamp $expect ("}
    commit=${commit%")"}
    # Seven hexadecimal digits or more, and nothing else around them.
    if [ "$actual" = "pathlamp $expect ($commit)" ] && [ "${#commit}" -ge 7 ]; then
        case $commit in
        *[!0-9a-f]*) ;;
        *) ok=yes ;;
        esac
    fi
fi
if [ -z "$ok" ]; then
    echo "install-smoke: expected 'pathlamp $expect', got '$actual'" >&2
    exit 1
fi
echo "install-smoke: ok: $actual"
