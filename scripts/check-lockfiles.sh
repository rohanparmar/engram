#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cd "$repo_root"

lock_paths=(Cargo.lock uv.lock pnpm-lock.yaml mise.lock versions.lock)
# mise core:python maps an exact semantic Python version to the newest dated
# python-build-standalone release. Refreshing that entry would silently replace
# reviewed URLs and checksums whenever Astral publishes another build. Keep the
# Python artifact immutable here; toolchain_conformance.py binds it to the
# separately reviewed release authority in versions.lock.
mise_regenerated_tools=(rust node uv protoc buf cmake just shellcheck)
before_hashes=()
for path in "${lock_paths[@]}"; do
  before_hashes+=("$(git hash-object --no-filters -- "$path")")
done

"$script_dir/mise.sh" exec -- cargo metadata --locked --format-version 1 >/dev/null
"$script_dir/mise.sh" exec -- "$script_dir/hub-fuzz.sh" lock
"$script_dir/mise.sh" exec -- uv lock --check
"$script_dir/mise.sh" exec -- pnpm install --frozen-lockfile --lockfile-only --ignore-scripts
"$script_dir/mise.sh" exec -- buf config ls-lint-rules >/dev/null
"$script_dir/mise.sh" exec -- buf config ls-breaking-rules >/dev/null
if find proto -type f -name '*.proto' -print -quit | grep -q .; then
  "$script_dir/mise.sh" exec -- buf lint
fi
"$script_dir/mise.sh" exec -- python tests/toolchain_conformance.py --installed
"$script_dir/mise.sh" lock "${mise_regenerated_tools[@]}" \
  --platform linux-x64,linux-arm64,macos-x64,macos-arm64 --yes

failure=0
for index in "${!lock_paths[@]}"; do
  path="${lock_paths[$index]}"
  after_hash="$(git hash-object --no-filters -- "$path")"
  if [[ "$after_hash" != "${before_hashes[$index]}" ]]; then
    printf 'lockfile regeneration changed candidate bytes: %s\n' "$path" >&2
    failure=1
  fi
done
if [[ "$failure" != "0" ]]; then
  exit 1
fi

printf 'Lockfile drift check passed.\n'
