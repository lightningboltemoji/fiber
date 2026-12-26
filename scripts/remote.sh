#!/usr/bin/env bash
# Runs a command in another machine's checkout, in ~/$DEST, brought in line with
# this one first, uncommitted work included: to build on a faster machine, or for
# Linux from a Mac. It stops if that checkout has edits of its own.
#
# Usage: scripts/remote.sh <host> [command...], e.g. scripts/remote.sh desktop make build
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HOST="$1"; shift
DEST="${DEST:-Developer/fiber}"
cd "$ROOT"

# A commit of everything git doesn't ignore, made aside from the index and branch.
aside="$(mktemp -d)"
trap 'rm -rf "$aside"' EXIT
cp "$(git rev-parse --git-path index)" "$aside/index"
GIT_INDEX_FILE="$aside/index" git add --all
tree="$(GIT_INDEX_FILE="$aside/index" git write-tree)"
commit="$(git commit-tree -p HEAD -m "Uncommitted work" "$tree")"

ssh "$HOST" "git init --quiet '$DEST'"
git push --quiet --force "$HOST:$DEST" "$commit:refs/remotes/pushed/work"
ssh "$HOST" "cd '$DEST' &&
  if [ -n \"\$(git status --porcelain)\" ]; then
    echo 'error: $HOST:$DEST has edits of its own' >&2; exit 1
  fi &&
  git checkout --quiet --detach pushed/work && ${*:-true}"
