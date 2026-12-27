#!/usr/bin/env bash
# Runs a command in another machine's checkout, in ~/$DEST, brought in line with
# this one first, uncommitted work included: to build on a faster machine, or for
# Linux from a Mac. It stops if that checkout has edits of its own.
#
# Usage: scripts/remote.sh <host> [command...], e.g. scripts/remote.sh desktop make build
#        scripts/remote.sh --pick-up [branch]
#   The second is for the other machine, to carry on there: what it was sent becomes the branch
#   (main) and uncommitted edits, as it was here. No file changes, so nothing rebuilds.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [[ "$1" == --pick-up ]]; then
  branch="${2:-main}"
  if [[ "$(git rev-parse HEAD)" != "$(git rev-parse --quiet --verify pushed/work)" ]] ||
      git symbolic-ref --quiet HEAD >/dev/null; then
    echo "error: this checkout isn't on work another machine sent" >&2; exit 1
  fi
  # Only moves the branch forward, or makes it.
  if ! git fetch --quiet . "$(git rev-parse HEAD~1):refs/heads/$branch"; then
    echo "error: $branch has commits that the work sent here doesn't; nothing was changed" >&2; exit 1
  fi
  git reset --quiet --soft HEAD~1
  git switch --quiet "$branch"
  git reset --quiet
  git status --short --branch
  exit
fi

HOST="$1"; shift
DEST="${DEST:-Developer/fiber}"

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
