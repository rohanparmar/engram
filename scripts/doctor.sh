#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cd "$repo_root"

failure=0

printf 'Engram local development doctor\n\n'

if git --version >/dev/null 2>&1; then
  printf '[ok] git: %s\n' "$(git --version)"
else
  printf '[missing] Git is required. Install it with the operating-system package manager.\n' >&2
  failure=1
fi

if mise_path="$(ENGRAM_MISE_NO_DOWNLOAD=1 "$script_dir/mise.sh" --print-path 2>/dev/null)"; then
  printf '[ok] mise: %s\n' "$("$mise_path" --version | head -n 1)"
else
  printf '[missing] Pinned mise/tool cache. Run ./scripts/bootstrap.sh.\n' >&2
  failure=1
fi

if [ "$failure" -eq 0 ]; then
  mise_root="$(ENGRAM_MISE_NO_DOWNLOAD=1 "$script_dir/mise.sh" --print-root)"
  receipt="$mise_root/engram-toolchain.env"
  if [ ! -f "$receipt" ]; then
    printf '[missing] Toolchain receipt is absent; run ./scripts/bootstrap.sh.\n' >&2
    failure=1
  fi
fi

if [ "$failure" -eq 0 ]; then
  # shellcheck disable=SC1090
  source "$receipt"
  if COREPACK_ENABLE_NETWORK=0 python tests/toolchain_conformance.py --installed; then
    printf '[ok] every managed tool matches versions.lock.\n'
  else
    printf '[mismatch] Managed tools are missing or do not match; run ./scripts/bootstrap.sh.\n' >&2
    failure=1
  fi
fi

if command -v docker >/dev/null 2>&1; then
  printf '[optional] Docker: %s\n' "$(docker --version | head -n 1)"
else
  printf '[optional] Docker is absent; remote digest and container checks are unavailable.\n'
fi

if command -v colcon >/dev/null 2>&1; then
  printf '[optional] colcon is present for ROS workspace tasks.\n'
else
  printf '[optional] colcon is installed with the ROS Lyrical environment, not Python 3.12.\n'
fi

if [ "$failure" -ne 0 ]; then
  if [ "${ENGRAM_DOCTOR_STRICT:-0}" = "1" ]; then
    exit 1
  fi
  printf '\nToolchain is incomplete. Follow the messages above.\n'
else
  printf '\nExact local toolchain is ready.\n'
fi
