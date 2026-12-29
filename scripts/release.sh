#!/usr/bin/env bash
# Releases what's on main as a version: puts it in core/branding/VERSION, commits and tags that, and
# pushes both, which queues the build (.github/workflows/release.yml) for scripts/fiber-ci.sh.
# Usage: scripts/release.sh <version>, e.g. 0.2.0
set -euo pipefail

cd "$(dirname "$0")/.."

fail() { echo "error: $*" >&2; exit 1; }

version="${1:-}"
tag="v$version"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "say which version: make release V=0.2.0"
[[ "$(git branch --show-current)" == main ]] || fail "not on main"
[[ -z "$(git status --porcelain)" ]] || fail "there are uncommitted changes"
git fetch --quiet origin main
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] ||
  fail "main isn't what's on GitHub; push or pull first"
if git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null ||
    [[ -n "$(git ls-remote origin "refs/tags/$tag")" ]]; then
  fail "$tag is already a tag"
fi

echo "$version" > core/branding/VERSION
# Unchanged for a version that was set but never tagged.
git diff --quiet || git commit --quiet --message "$version" core/branding/VERSION
git tag "$tag"
git push --quiet --atomic origin main "$tag" ||
  fail "nothing was released. The commit and tag are here: git push --atomic origin main $tag"
echo "pushed $tag; scripts/fiber-ci.sh builds it"
