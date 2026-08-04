#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cd "$repo_root"

"$script_dir/mise.sh" exec -- cargo generate-lockfile --locked
"$script_dir/mise.sh" exec -- uv lock --check
"$script_dir/mise.sh" exec -- pnpm install --frozen-lockfile --lockfile-only --ignore-scripts
"$script_dir/mise.sh" exec -- buf config ls-lint-rules >/dev/null
"$script_dir/mise.sh" exec -- buf config ls-breaking-rules >/dev/null
if find proto -type f -name '*.proto' -print -quit | grep -q .; then
  "$script_dir/mise.sh" exec -- buf lint
fi
"$script_dir/mise.sh" exec -- python tests/toolchain_conformance.py --installed
"$script_dir/mise.sh" lock \
  --platform linux-x64,linux-arm64,macos-x64,macos-arm64 --yes

git diff --exit-code -- \
  Cargo.lock uv.lock pnpm-lock.yaml mise.lock versions.lock

printf 'Lockfile drift check passed.\n'
