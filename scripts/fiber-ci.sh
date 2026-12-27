#!/usr/bin/env bash
# Runs release.yml's builds on this machine until none are waiting: push, then run this. Each gets
# a new container, which has the internet but not the local network, and a runner registered for that
# one job. What stays is the volume `fiber-ci`, with the runner's checkout and its build.
#
# It needs podman, `gh` logged in, and the macOS SDK in this checkout (.agents/LINUX.md).
# Usage: scripts/fiber-ci.sh [command...]
#   With a command, runs that in such a container instead: `scripts/fiber-ci.sh bash` to look around.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SDK="$ROOT/chromium/src/build/mac_files"
cd "$ROOT"

fail() { echo "error: $*" >&2; exit 1; }
for tool in podman gh; do
  command -v "$tool" >/dev/null || fail "$tool isn't installed"
done
[[ -d "$SDK/xcode_binaries" ]] || fail "no macOS SDK in $SDK (see .agents/LINUX.md)"
! podman container exists fiber-ci || fail "it's already running"
REPO="$(gh repo view --json nameWithOwner --jq .nameWithOwner)"

# The ID of a build that's ready for a runner, or "later" if one may be soon.
next_build() {
  local run state later=""
  for run in $(gh api "repos/$REPO/actions/workflows/release.yml/runs?per_page=20" \
      --jq '.workflow_runs[] | select(.status != "completed") | .id'); do
    state="$(gh api "repos/$REPO/actions/runs/$run/jobs" --jq '
      (.jobs | map({ (.name): . }) | add // {}) as $job |
      if (.jobs | length) == 0 then "later"
      elif $job.guard == null then empty
      elif $job.guard.status != "completed" then "later"
      elif $job.guard.conclusion != "success" then empty
      elif $job.build == null then "later"
      elif $job.build.status == "queued" then $job.build.id
      else empty end')"
    case "$state" in
      "") ;;
      later) later=later ;;
      *) echo "$state"; return ;;
    esac
  done
  echo "$later"
}

# GitHub forgets a runner once it has done its job. This is for one that didn't.
runner=""
clean_up() {
  podman rm --force --ignore fiber-ci >/dev/null
  [[ -z "$runner" ]] ||
    gh api --silent --method DELETE "repos/$REPO/actions/runners/$runner" 2>/dev/null || true
  runner=""
}
trap clean_up EXIT

# Runs the image's command, or the one given, with podman's options before a `--`. Container users
# are this one's subordinate IDs (0:1, not 0:0), so code that got out would be nobody here. Memory
# is capped where build_chromium.sh expects it to end.
run_container() {
  local options=()
  while [[ "$1" != -- ]]; do options+=("$1"); shift; done
  shift

  systemd-inhibit --what=idle --who=fiber-ci --why="Building Fiber" \
    podman run --rm --init --name fiber-ci "${options[@]}" \
      --uidmap 0:1:65535 --gidmap 0:1:65535 \
      --cap-drop all --security-opt no-new-privileges \
      --network fiber-ci \
      --memory "$(( $(awk '/^MemTotal/ { print $2 }' /proc/meminfo) - 4 * 1024 * 1024 ))k" \
      --pids-limit 8192 --ulimit host \
      --volume fiber-ci:/ci --volume "$SDK:/sdk:ro" \
      fiber-ci "$@"
}

run_build() {
  local registration
  registration="$(gh api --method POST "repos/$REPO/actions/runners/generate-jitconfig" \
    -f name="$(uname -n)-$(date +%s)" -F runner_group_id=1 -f work_folder=_work \
    -f 'labels[]=self-hosted' -f 'labels[]=Linux' -f 'labels[]=X64' -f 'labels[]=fiber' \
    --jq '"\(.runner.id) \(.encoded_jit_config)"')"
  read -r runner ACTIONS_RUNNER_INPUT_JITCONFIG <<< "$registration"
  export ACTIONS_RUNNER_INPUT_JITCONFIG
  run_container --env ACTIONS_RUNNER_INPUT_JITCONFIG --
  clean_up
}

read -r version sha256 <<< "$(gh api repos/actions/runner/releases/latest --jq '
  (.tag_name | ltrimstr("v")) as $version | .assets[] |
  select(.name == "actions-runner-linux-x64-\($version).tar.gz") |
  "\($version) \(.digest | ltrimstr("sha256:"))"')"
echo "Building the container, with runner $version"
podman build --quiet --pull=newer --tag fiber-ci \
  --build-arg RUNNER_VERSION="$version" --build-arg RUNNER_SHA256="$sha256" \
  "$ROOT/scripts/ci" >/dev/null

# The internet, but not private networks, this machine's and Tailscale's included. A container needs
# NET_ADMIN to change its routes. Made anew each time, so it's always as it is here.
blocked=()
for range in 0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 169.254.0.0/16 172.16.0.0/12 192.168.0.0/16; do
  blocked+=(--route "$range,prohibit")
done
podman network rm --force fiber-ci >/dev/null 2>&1 || true
podman network create "${blocked[@]}" fiber-ci >/dev/null

if (( $# )); then
  options=(--interactive)
  [[ ! -t 0 ]] || options+=(--tty)
  run_container "${options[@]}" -- "$@"
  exit
fi

# A push takes GitHub a moment to act on, as does one job's end to start the next.
idle=0
while (( idle < 4 )); do
  build="$(next_build)"
  case "$build" in
    "") idle=$((idle + 1)); sleep 5 ;;
    later) idle=0; sleep 5 ;;
    *)
      idle=0
      echo "Building https://github.com/$REPO/actions/runs/$(gh api "repos/$REPO/actions/jobs/$build" --jq .run_id)"
      run_build
      result="$(gh api "repos/$REPO/actions/jobs/$build" --jq '.conclusion // .status')"
      echo "Build $result"
      [[ "$result" != queued ]] || fail "the runner stopped without taking the build" ;;
  esac
done
echo "No builds are waiting"
