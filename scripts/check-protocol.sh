#!/bin/sh
# Fails if the TypeScript in client/src/net/protocol/ isn't what
# server/src/protocol.rs generates, as staged for commit. Regenerates the
# bindings, then looks for any file there that differs from the index or
# isn't tracked yet. Run by the pre-commit hook when protocol.rs is staged.
set -e
cd "$(git rev-parse --show-toplevel)"
cargo test -q -p server export_bindings >/dev/null
stale=$(git status --porcelain -- client/src/net/protocol | grep -E '^.[^ ]' || true)
if [ -n "$stale" ]; then
  echo "client/src/net/protocol/ is out of date with server/src/protocol.rs." >&2
  echo "It has been regenerated; stage these and commit again:" >&2
  echo "$stale" >&2
  exit 1
fi
