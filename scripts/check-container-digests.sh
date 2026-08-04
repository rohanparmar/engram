#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cd "$repo_root"

if [ "${ENGRAM_VERIFY_REMOTE_DIGESTS:-0}" = "1" ]; then
  "$script_dir/mise.sh" exec -- python tests/container_digests.py --remote
else
  "$script_dir/mise.sh" exec -- python tests/container_digests.py
fi
