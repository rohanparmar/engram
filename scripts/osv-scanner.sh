#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cache_root="${ENGRAM_SECURITY_TOOL_CACHE_DIR:-$repo_root/.cache/engram-tools/security/osv}"

if [[ "${1:-}" == "scan" && "${2:-}" == "source" ]]; then
  for argument in "$@"; do
    case "$argument" in
      --config | --config=*)
        printf 'OSV source scans reject caller-supplied config overrides.\n' >&2
        exit 2
        ;;
    esac
  done
  set -- scan source --config "$repo_root/config/osv-scanner.toml" "${@:3}"
fi

read_lock() {
  python3 - "$repo_root/versions.lock" "$1" <<'PY'
import pathlib
import sys
import tomllib

with pathlib.Path(sys.argv[1]).open("rb") as handle:
    value = tomllib.load(handle)
for component in sys.argv[2].split("."):
    value = value[component]
print(value)
PY
}

case "$(uname -s)-$(uname -m)" in
  Darwin-x86_64)
    platform="darwin_amd64"
    ;;
  Darwin-arm64)
    platform="darwin_arm64"
    ;;
  Linux-x86_64)
    platform="linux_amd64"
    ;;
  Linux-aarch64 | Linux-arm64)
    platform="linux_arm64"
    ;;
  *)
    printf 'OSV-Scanner does not have a locked asset for %s/%s.\n' \
      "$(uname -s)" "$(uname -m)" >&2
    exit 1
    ;;
esac

version="$(read_lock security.osv_scanner.version)"
asset="$(read_lock "security.osv_scanner.assets.$platform.name")"
expected_sha="$(read_lock "security.osv_scanner.assets.$platform.sha256")"
expected_bytes="$(read_lock "security.osv_scanner.assets.$platform.bytes")"
binary="$cache_root/v$version/$asset"

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

file_bytes() {
  if stat -f '%z' "$1" >/dev/null 2>&1; then
    stat -f '%z' "$1"
  else
    stat -c '%s' "$1"
  fi
}

verify_binary() {
  actual_bytes="$(file_bytes "$1")"
  if [[ "$actual_bytes" != "$expected_bytes" ]]; then
    printf 'OSV-Scanner size mismatch: expected %s, got %s.\n' \
      "$expected_bytes" "$actual_bytes" >&2
    return 1
  fi
  actual_sha="$(sha256_file "$1")"
  if [[ "$actual_sha" != "$expected_sha" ]]; then
    printf 'OSV-Scanner checksum mismatch: expected %s, got %s.\n' \
      "$expected_sha" "$actual_sha" >&2
    return 1
  fi
}

if [[ ! -x "$binary" ]]; then
  if [[ "${ENGRAM_OSV_NO_DOWNLOAD:-0}" == "1" ]]; then
    printf 'Pinned OSV-Scanner is not cached; run just dependency-scan online once.\n' >&2
    exit 1
  fi
  mkdir -p "$(dirname "$binary")"
  temporary="$(mktemp "$binary.download.XXXXXX")"
  trap 'rm -f "$temporary"' EXIT
  curl --fail --location --proto '=https' --tlsv1.2 \
    --connect-timeout 20 --max-time 300 --retry 2 --retry-all-errors \
    --output "$temporary" \
    "https://github.com/google/osv-scanner/releases/download/v$version/$asset"
  verify_binary "$temporary"
  chmod 0755 "$temporary"
  mv "$temporary" "$binary"
  trap - EXIT
fi

verify_binary "$binary"

if [[ "${1:-}" == "--print-path" ]]; then
  printf '%s\n' "$binary"
  exit 0
fi

exec "$binary" "$@"
