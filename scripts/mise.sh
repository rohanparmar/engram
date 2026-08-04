#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"

mise_version="2026.8.1"
mise_release="https://github.com/jdx/mise/releases/download/v${mise_version}"
mise_bootstrap_image="docker.io/jdxcode/mise:2026.8.1@sha256:b2297770273f71e685b8056e3b07bfda4ffc35f0fb62e0339b3cdc1e5766e2fe"
cache_root="${ENGRAM_TOOL_CACHE_DIR:-$repo_root/.cache/engram-tools}"

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)
    platform="linux-x64"
    expected_sha="961b1fcc78830e861ab887abd19d9b961478bcf252e37881fdd61c81388308d4"
    ;;
  Linux-aarch64 | Linux-arm64)
    platform="linux-arm64"
    expected_sha="54f9e0b4c4085cde1c80e107671a0058d4b234f7d2fc6bd3b61ead68df6cfcef"
    ;;
  Darwin-x86_64)
    platform="macos-x64"
    expected_sha="c24548756f58e1e61850a4a003197c0681d0207c053809f669eac354d563c4a2"
    ;;
  Darwin-arm64)
    platform="macos-arm64"
    expected_sha="d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d"
    ;;
  *)
    printf 'Unsupported host: %s/%s. See docs/supported-platforms.md.\n' \
      "$(uname -s)" "$(uname -m)" >&2
    exit 1
    ;;
esac

asset="mise-v${mise_version}-${platform}"
mise_bin="$cache_root/$asset"
mise_root="${ENGRAM_MISE_ROOT:-$repo_root/.cache/mise/$platform}"

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    printf 'A SHA-256 utility is required (sha256sum or shasum).\n' >&2
    return 1
  fi
}

download_asset() {
  destination="$1"
  url="$mise_release/$asset"

  if command -v curl >/dev/null 2>&1; then
    curl --fail --location --proto '=https' --tlsv1.2 --output "$destination" "$url"
  elif command -v docker >/dev/null 2>&1; then
    docker run --rm \
      --user "$(id -u):$(id -g)" \
      --volume "$cache_root:/output" \
      --entrypoint /usr/bin/curl \
      "$mise_bootstrap_image" \
      --fail --location --proto '=https' --tlsv1.2 \
      --output "/output/$(basename "$destination")" "$url"
  else
    printf 'Install Docker or curl to bootstrap the pinned mise binary.\n' >&2
    return 1
  fi
}

if [ ! -x "$mise_bin" ]; then
  if [ "${ENGRAM_MISE_NO_DOWNLOAD:-0}" = "1" ]; then
    printf 'Pinned mise is not cached; run ./scripts/bootstrap.sh.\n' >&2
    exit 1
  fi

  mkdir -p "$cache_root"
  temporary="$(mktemp "$mise_bin.download.XXXXXX")"
  trap 'rm -f "$temporary"' EXIT
  download_asset "$temporary"

  actual_sha="$(sha256_file "$temporary")"
  if [ "$actual_sha" != "$expected_sha" ]; then
    printf 'mise checksum mismatch: expected %s, got %s.\n' \
      "$expected_sha" "$actual_sha" >&2
    exit 1
  fi

  chmod 0755 "$temporary"
  mv "$temporary" "$mise_bin"
  trap - EXIT
fi

actual_sha="$(sha256_file "$mise_bin")"
if [ "$actual_sha" != "$expected_sha" ]; then
  printf 'Cached mise checksum mismatch: expected %s, got %s.\n' \
    "$expected_sha" "$actual_sha" >&2
  exit 1
fi

export MISE_DATA_DIR="$mise_root/data"
export MISE_CACHE_DIR="$mise_root/cache"
export MISE_STATE_DIR="$mise_root/state"
export MISE_CONFIG_DIR="$mise_root/config"
export MISE_JOBS="${MISE_JOBS:-4}"
export ENGRAM_MISE_BIN="$mise_bin"
export ENGRAM_MISE_ROOT="$mise_root"
export RUSTUP_HOME="$mise_root/rustup"
export CARGO_HOME="$mise_root/cargo"
export COREPACK_HOME="$mise_root/corepack"

if [ "${1:-}" = "--print-path" ]; then
  printf '%s\n' "$mise_bin"
  exit 0
fi

if [ "${1:-}" = "--print-root" ]; then
  printf '%s\n' "$mise_root"
  exit 0
fi

exec "$mise_bin" "$@"
