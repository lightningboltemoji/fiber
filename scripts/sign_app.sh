#!/usr/bin/env bash
# Signs Fiber.app on Linux, with rcodesign and the certificate a Mac's `make sign` uses, so that to
# macOS a build from either is the same app.
# Usage: scripts/sign_app.sh <app>
#        scripts/sign_app.sh --import <p12>
#   The second keeps the certificate and its key on this machine, for this user. MACOS_CERTIFICATE
#   (a p12, in base64) and MACOS_CERTIFICATE_PASSWORD, which CI has, are used ahead of what's kept.
#   With neither, the app is signed ad hoc.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
KEPT="${XDG_CONFIG_HOME:-$HOME/.config}/credstore.encrypted/fiber-signing"

# SHA-1 of the `fiber` certificate. macOS ties the permissions people give Fiber to it, so signed
# with any other, every one of them would have to be given again.
CERTIFICATE=589a75fc37f9b45e69b1b20e15b92119c397b0da

VERSION=0.29.0
RCODESIGN="$ROOT/rcodesign/$VERSION/rcodesign"
ENTITLEMENTS="$ROOT/core/branding/Fiber.entitlements"

fail() { echo "error: $*" >&2; exit 1; }

# As PEM. `-legacy` is for the ciphers Keychain Access exports with.
read_p12() { openssl pkcs12 -legacy -noenc -in "$@"; }

check_certificate() {
  local sha1
  sha1="$(openssl x509 -outform DER <<< "$1" | sha1sum | cut -d' ' -f1)"
  [[ "$sha1" == "$CERTIFICATE" ]] ||
    fail "that's the certificate $sha1, and Fiber's is $CERTIFICATE"
  [[ "$(openssl x509 -noout -pubkey <<< "$1")" == "$(openssl pkey -pubout <<< "$1")" ]] ||
    fail "the key isn't the certificate's"
}

fetch_rcodesign() {
  local name sha256
  name="apple-codesign-$VERSION-$(uname -m)-unknown-linux-musl"
  case "$(uname -m)" in
    x86_64) sha256=dbe85cedd8ee4217b64e9a0e4c2aef92ab8bcaaa41f20bde99781ff02e600002 ;;
    aarch64) sha256=4af92c87ddf52f5f2d1258a3b4e56c7dcb8f1b2468df744976c5f139e031961f ;;
    *) fail "no rcodesign for $(uname -m)" ;;
  esac
  temp="$(mktemp -d)"
  trap 'rm -rf "$temp"' EXIT
  curl --fail --silent --show-error --location --output "$temp/$name.tar.gz" \
    "https://github.com/indygreg/apple-platform-rs/releases/download/apple-codesign%2F$VERSION/$name.tar.gz"
  sha256sum --check --quiet <<< "$sha256  $temp/$name.tar.gz"
  tar -xzf "$temp/$name.tar.gz" -C "$temp"
  install -D "$temp/$name/rcodesign" "$RCODESIGN"
}

if [[ "${1:-}" == --import ]]; then
  [[ -f "${2:-}" ]] || fail "say which p12: make import-certificate P12=<path>"
  pem="$(read_p12 "$2")"
  check_certificate "$pem"
  umask 077
  mkdir -p "$(dirname "$KEPT")"
  systemd-creds encrypt --user - "$KEPT" <<< "$pem"
  echo "kept in $KEPT, which only this user can read, on this machine"
  exit
fi

APP="${1:?say which app}"
[[ -d "$APP" ]] || fail "no app at $APP"

pem=""
if [[ -n "${MACOS_CERTIFICATE:-}" ]]; then
  pem="$(read_p12 <(base64 --decode <<< "$MACOS_CERTIFICATE") -passin env:MACOS_CERTIFICATE_PASSWORD)"
elif [[ -f "$KEPT" ]]; then
  pem="$(systemd-creds decrypt --user "$KEPT" -)" ||
    fail "couldn't open $KEPT; import the certificate again"
fi

[[ -x "$RCODESIGN" ]] || fetch_rcodesign

# What rcodesign says is only of use if it fails.
sign() {
  local log
  log="$("$RCODESIGN" sign --timestamp-url none \
    --entitlements-xml-file "$ENTITLEMENTS" "$@" "$APP" 2>&1)" || { echo "$log" >&2; exit 1; }
}

if [[ -n "$pem" ]]; then
  check_certificate "$pem"
  sign --pem-file /dev/stdin <<< "$pem"
else
  echo "warning: no certificate, so signing ad hoc: macOS will ask for every permission again" >&2
  sign
fi
