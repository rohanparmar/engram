#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
manifest="$repo_root/db/migrations/manifest.sha256"
base_ref="${1:-origin/main}"
base_manifest=""

fail() {
  printf 'Migration history error: %s\n' "$*" >&2
  exit 1
}

cleanup_base_manifest() {
  if [[ -n "$base_manifest" ]]; then
    rm -f -- "$base_manifest"
  fi
}

[[ "$#" -le 1 ]] || fail "usage: check-migration-history.sh [immutable-base-ref]"

[[ -f "$manifest" ]] || fail "missing current manifest: $manifest"
git -C "$repo_root" rev-parse --is-inside-work-tree >/dev/null 2>&1 \
  || fail "append-only verification requires a Git checkout"
base_commit="$(git -C "$repo_root" rev-parse --verify "${base_ref}^{commit}" 2>/dev/null)" \
  || fail "cannot resolve immutable base commit from $base_ref; fetch it explicitly"
[[ "$base_commit" =~ ^[0-9a-f]{40}$ ]] || fail "base did not resolve to a full commit"
git -C "$repo_root" merge-base --is-ancestor "$base_commit" HEAD \
  || fail "resolved base $base_commit is not an ancestor of HEAD"

"$repo_root/scripts/check-migration-sources.sh" "$repo_root/db/migrations" >/dev/null

current_count=0
expected_version=1
while IFS= read -r line || [[ -n "$line" ]]; do
  [[ "$line" =~ ^([0-9a-f]{64})[[:space:]][[:space:]]([0-9]{4}_[a-z0-9_]+\.sql)$ ]] \
    || fail "current manifest is malformed at line $((current_count + 1))"
  name="${BASH_REMATCH[2]}"
  printf -v expected_name '%04d' "$expected_version"
  [[ "${name%%_*}" == "$expected_name" ]] \
    || fail "current migrations are not contiguous from 0001"
  current_count=$((current_count + 1))
  expected_version=$((expected_version + 1))
done < "$manifest"
[[ "$current_count" -gt 0 ]] || fail "current manifest is empty"

base_manifest_path="db/migrations/manifest.sha256"
if ! git -C "$repo_root" cat-file -e "$base_commit:$base_manifest_path" 2>/dev/null; then
  if git -C "$repo_root" ls-tree -r --name-only "$base_commit" -- db/migrations \
      | grep -q '[.]sql$'; then
    fail "base commit has migration SQL without a manifest"
  fi
  [[ "$(sed -n '1s/^[0-9a-f]\{64\}  //p' "$manifest")" == 0001_* ]] \
    || fail "only a contiguous 0001 bootstrap may introduce migration history"
  printf 'Migration history check passed at bootstrap base %s.\n' "$base_commit"
  exit 0
fi

base_manifest="$(mktemp "${TMPDIR:-/tmp}/engram-base-manifest.XXXXXX")"
trap cleanup_base_manifest EXIT
git -C "$repo_root" show "$base_commit:$base_manifest_path" > "$base_manifest"
base_count="$(wc -l < "$base_manifest" | tr -d ' ')"
[[ "$base_count" -le "$current_count" ]] \
  || fail "current branch deleted historical manifest entries"

if ! cmp -s "$base_manifest" <(head -n "$base_count" "$manifest"); then
  fail "historical manifest prefix changed relative to $base_commit"
fi

while IFS= read -r line || [[ -n "$line" ]]; do
  [[ "$line" =~ ^[0-9a-f]{64}[[:space:]][[:space:]]([0-9]{4}_[a-z0-9_]+\.sql)$ ]] \
    || fail "base manifest is malformed"
  name="${BASH_REMATCH[1]}"
  git -C "$repo_root" cat-file -e "$base_commit:db/migrations/$name" 2>/dev/null \
    || fail "base manifest names missing migration $name"
  if ! git -C "$repo_root" show "$base_commit:db/migrations/$name" \
      | cmp -s - "$repo_root/db/migrations/$name"; then
    fail "historical migration changed: $name"
  fi
done < "$base_manifest"

printf 'Migration history is an append-only extension of %s.\n' "$base_commit"
