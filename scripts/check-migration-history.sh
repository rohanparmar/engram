#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
manifest="$repo_root/db/migrations/manifest.sha256"
repairs="$repo_root/db/migrations/repairs.sha256"
base_ref="${1:-origin/main}"
base_manifest=""
base_repairs=""
reviewed_repairs_sha256="66721f1182041a598d3c627cbc5978f0a27598f7e09eef340a78846ebc09a4bf"

fail() {
  printf 'Migration history error: %s\n' "$*" >&2
  exit 1
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

sha256_stdin() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum | awk '{print $1}'
  else
    shasum -a 256 | awk '{print $1}'
  fi
}

cleanup_base_manifest() {
  if [[ -n "$base_manifest" ]]; then
    rm -f -- "$base_manifest"
  fi
  if [[ -n "$base_repairs" ]]; then
    rm -f -- "$base_repairs"
  fi
}

validate_repairs() {
  local path="$1"
  local label="$2"
  local snapshot_ref="${3:-}"
  local count=0
  local line=""
  local repair_base=""
  local old_checksum=""
  local new_checksum=""
  local name=""
  local reason=""
  local seen_names=$'\n'
  local snapshot_manifest=""
  local snapshot_checksum=""

  [[ -f "$path" ]] || return 0
  [[ "$(sha256_file "$path")" == "$reviewed_repairs_sha256" ]] \
    || fail "$label repair ledger is not the fixed reviewed PostgreSQL 18 repair set"
  if [[ "$label" == current ]]; then
    snapshot_manifest="$(< "$manifest")"
  elif [[ "$label" == base && -n "$snapshot_ref" ]]; then
    snapshot_manifest="$(git -C "$repo_root" show \
      "$snapshot_ref:db/migrations/manifest.sha256")" \
      || fail "cannot read the base manifest for repair validation"
  else
    fail "internal repair validation label is invalid: $label"
  fi
  while IFS= read -r line || [[ -n "$line" ]]; do
    [[ "$line" =~ ^([0-9a-f]{40})\ \ ([0-9a-f]{64})\ \ ([0-9a-f]{64})\ \ ([0-9]{4}_[a-z0-9_]+\.sql)\ \ ([a-z0-9_]+)$ ]] \
      || fail "$label repair ledger is malformed at line $((count + 1))"
    repair_base="${BASH_REMATCH[1]}"
    old_checksum="${BASH_REMATCH[2]}"
    new_checksum="${BASH_REMATCH[3]}"
    name="${BASH_REMATCH[4]}"
    reason="${BASH_REMATCH[5]}"
    [[ "$old_checksum" != "$new_checksum" ]] \
      || fail "$label repair ledger contains a no-op receipt for $name"
    [[ "$reason" == postgresql18_parser_repair ]] \
      || fail "$label repair ledger has an unsupported reason for $name"
    [[ "$seen_names" != *$'\n'"$name"$'\n'* ]] \
      || fail "$label repair ledger names $name more than once"
    git -C "$repo_root" cat-file -e "$repair_base:db/migrations/$name" 2>/dev/null \
      || fail "$label repair ledger base does not contain $name"
    [[ "$(git -C "$repo_root" show "$repair_base:db/migrations/$name" | sha256_stdin)" == "$old_checksum" ]] \
      || fail "$label repair ledger old checksum does not match $name at $repair_base"
    git -C "$repo_root" merge-base --is-ancestor "$repair_base" HEAD \
      || fail "$label repair ledger base is not an ancestor of HEAD"
    [[ $'\n'"$snapshot_manifest"$'\n' == *$'\n'"$new_checksum  $name"$'\n'* ]] \
      || fail "$label repair ledger new checksum does not match the manifest for $name"
    if [[ "$label" == current ]]; then
      snapshot_checksum="$(sha256_file "$repo_root/db/migrations/$name")"
    else
      git -C "$repo_root" cat-file -e \
        "$snapshot_ref:db/migrations/$name" 2>/dev/null \
        || fail "$label repair ledger snapshot does not contain $name"
      snapshot_checksum="$(git -C "$repo_root" show \
        "$snapshot_ref:db/migrations/$name" | sha256_stdin)"
    fi
    [[ "$snapshot_checksum" == "$new_checksum" ]] \
      || fail "$label repair ledger new checksum does not match snapshot bytes for $name"
    seen_names+="$name"$'\n'
    count=$((count + 1))
  done < "$path"
  [[ "$count" -gt 0 ]] || fail "$label repair ledger is empty"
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
validate_repairs "$repairs" current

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

base_repairs_path="db/migrations/repairs.sha256"
base_repair_count=0
if git -C "$repo_root" cat-file -e "$base_commit:$base_repairs_path" 2>/dev/null; then
  base_repairs="$(mktemp "${TMPDIR:-/tmp}/engram-base-repairs.XXXXXX")"
  git -C "$repo_root" show "$base_commit:$base_repairs_path" > "$base_repairs"
  validate_repairs "$base_repairs" base "$base_commit"
  base_repair_count="$(wc -l < "$base_repairs" | tr -d ' ')"
  [[ -f "$repairs" ]] || fail "current branch deleted the repair ledger"
  current_repair_count="$(wc -l < "$repairs" | tr -d ' ')"
  [[ "$base_repair_count" -le "$current_repair_count" ]] \
    || fail "current branch deleted historical repair receipts"
  cmp -s "$base_repairs" <(head -n "$base_repair_count" "$repairs") \
    || fail "historical repair receipt prefix changed relative to $base_commit"
fi

line_number=0
used_repairs=$'\n'
while IFS= read -r line || [[ -n "$line" ]]; do
  line_number=$((line_number + 1))
  [[ "$line" =~ ^([0-9a-f]{64})[[:space:]][[:space:]]([0-9]{4}_[a-z0-9_]+\.sql)$ ]] \
    || fail "base manifest is malformed"
  base_checksum="${BASH_REMATCH[1]}"
  name="${BASH_REMATCH[2]}"
  git -C "$repo_root" cat-file -e "$base_commit:db/migrations/$name" 2>/dev/null \
    || fail "base manifest names missing migration $name"
  [[ "$(git -C "$repo_root" show "$base_commit:db/migrations/$name" | sha256_stdin)" == "$base_checksum" ]] \
    || fail "base manifest checksum does not match $name"
  current_line="$(sed -n "${line_number}p" "$manifest")"
  [[ "$current_line" =~ ^([0-9a-f]{64})[[:space:]][[:space:]]([0-9]{4}_[a-z0-9_]+\.sql)$ ]] \
    || fail "current manifest is malformed at line $line_number"
  current_checksum="${BASH_REMATCH[1]}"
  current_name="${BASH_REMATCH[2]}"
  [[ "$current_name" == "$name" ]] \
    || fail "historical manifest name changed at line $line_number"
  [[ "$(sha256_file "$repo_root/db/migrations/$name")" == "$current_checksum" ]] \
    || fail "current manifest checksum does not match $name"
  if [[ "$current_checksum" == "$base_checksum" ]]; then
    git -C "$repo_root" show "$base_commit:db/migrations/$name" \
      | cmp -s - "$repo_root/db/migrations/$name" \
      || fail "historical migration changed: $name"
  else
    [[ -f "$repairs" ]] \
      || fail "historical migration changed without a repair receipt: $name"
    repair_line=""
    while IFS= read -r candidate_repair || [[ -n "$candidate_repair" ]]; do
      read -r candidate_base candidate_old candidate_new candidate_name \
        candidate_reason <<< "$candidate_repair"
      if [[ "$candidate_old" == "$base_checksum" \
          && "$candidate_new" == "$current_checksum" \
          && "$candidate_name" == "$name" \
          && "$candidate_reason" == postgresql18_parser_repair ]]; then
        git -C "$repo_root" merge-base --is-ancestor \
          "$candidate_base" "$base_commit" \
          || fail "repair base for $name is not an ancestor of $base_commit"
        [[ -z "$repair_line" ]] \
          || fail "historical migration has multiple exact new repair receipts: $name"
        repair_line="$candidate_repair"
      fi
    done < <(tail -n "+$((base_repair_count + 1))" "$repairs")
    [[ -n "$repair_line" ]] \
      || fail "historical migration changed without an exact new repair receipt: $name"
    used_repairs+="$repair_line"$'\n'
  fi
done < "$base_manifest"

if [[ -f "$repairs" ]]; then
  while IFS= read -r repair_line || [[ -n "$repair_line" ]]; do
    [[ "$used_repairs" == *$'\n'"$repair_line"$'\n'* ]] \
      || fail "new repair receipt does not match a historical migration change: $repair_line"
  done < <(tail -n "+$((base_repair_count + 1))" "$repairs")
fi

printf 'Migration history is an append-only extension of %s.\n' "$base_commit"
