#!/usr/bin/env bash
# Demonstrates: a job with --wait. search.tree returns a job handle at
# once; --wait waits for the job and prints its final result instead.
. "$(dirname "$0")/lib/common.sh"
start_server

# A throwaway project: two files under crates/ hold `fn main`, one not.
PROJECT=$XDG_RUNTIME_DIR/project
mkdir -p "$PROJECT/.git" "$PROJECT/crates/a" "$PROJECT/crates/b" "$PROJECT/crates/c"
printf '// a\nfn main() {}\n' >"$PROJECT/crates/a/main.rs"
printf 'fn main() {\n}\n' >"$PROJECT/crates/b/main.rs"
printf 'pub fn c() {}\n' >"$PROJECT/crates/c/lib.rs"

# Without --wait: the handle.
ctl search.tree 'pattern=fn main' path="$PROJECT/crates"

# With --wait: the result, paths relative to the project root.
result=$(ctl search.tree 'pattern=fn main' scope=subtree path="$PROJECT/crates" --wait)
echo "$result"
# $(( )) drops the padding macOS's wc puts before the number.
echo "files: $(( $(printf '%s' "$result" | grep -o '"path":' | wc -l) ))"
