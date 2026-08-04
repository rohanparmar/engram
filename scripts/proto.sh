#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

cache_dir="${ENGRAM_PROTO_CACHE_DIR:-$repo_root/.cache/proto}"
base_ref="${ENGRAM_PROTO_BASE_REF:-origin/main}"

proto_files=()
while IFS= read -r proto_file; do
  proto_files+=("$proto_file")
done < <(find proto/engram/v1 -type f -name '*.proto' -print | LC_ALL=C sort)

if [[ ${#proto_files[@]} -eq 0 ]]; then
  printf 'No EMP Protobuf sources were found.\n' >&2
  exit 1
fi

prepare_cache() {
  mkdir -p "$cache_dir"
}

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

generate() {
  buf lint
  python3 tests/proto_contracts.py verify-source
  python3 tests/proto_contracts.py verify-generators
  buf generate
  python3 tests/proto_contracts.py write-generated-manifest
  python3 tests/proto_contracts.py verify-generated
}

lint_contracts() {
  buf lint
  python3 tests/proto_contracts.py verify-source
  python3 tests/proto_contracts.py verify-generators
}

build_contracts() {
  prepare_cache
  buf build --exclude-source-info --as-file-descriptor-set \
    --output "$cache_dir/current.buf.binpb"
  buf build --exclude-source-info --as-file-descriptor-set \
    --output "$cache_dir/current.buf.json"

  protoc_bin="$(command -v protoc)"
  protoc_root="${protoc_bin%/bin/protoc}"
  protoc \
    --proto_path=proto \
    --proto_path="$protoc_root/include" \
    --include_imports \
    --descriptor_set_out="$cache_dir/current.protoc.binpb" \
    "${proto_files[@]}"

  python3 tests/proto_contracts.py verify-descriptor-policy \
    --descriptor-json "$cache_dir/current.buf.json"
  python3 tests/proto_contracts.py verify-descriptor-binding \
    --current-descriptor "$cache_dir/current.buf.binpb"
}

breaking_contracts() {
  prepare_cache
  baseline_path="$cache_dir/accepted-base.buf.binpb"
  python3 tests/proto_contracts.py write-comparison-baseline \
    --base-ref "$base_ref" \
    --output "$baseline_path" \
    --allow-initial-baseline
  buf breaking --against "$baseline_path"
  buf build "$baseline_path" --as-file-descriptor-set \
    --output "$cache_dir/baseline.buf.json"
  buf build --exclude-source-info --as-file-descriptor-set \
    --output "$cache_dir/candidate.buf.json"
  python3 tests/proto_contracts.py verify-reservations \
    --baseline-json "$cache_dir/baseline.buf.json" \
    --candidate-json "$cache_dir/candidate.buf.json"
}

verify_manifests() {
  python3 tests/proto_contracts.py verify-baselines \
    --base-ref "$base_ref" \
    --allow-initial-baseline
  python3 tests/proto_contracts.py verify-generated
}

verify_generated_syntax() {
  while IFS= read -r rust_file; do
    rustfmt --edition 2021 --emit stdout "$rust_file" >/dev/null
  done < <(find gen/rust -type f -name '*.rs' -print | LC_ALL=C sort)
  while IFS= read -r typescript_file; do
    node --check "$typescript_file"
  done < <(find gen/typescript -type f -name '*.ts' -print | LC_ALL=C sort)
  python3 tests/proto_contracts.py verify-generated
  printf 'Dependency-free Rust, Python, and TypeScript syntax checks passed.\n'
}

idempotence() {
  generate
  first_hash="$(sha256_file gen/manifest.sha256)"
  generate
  second_hash="$(sha256_file gen/manifest.sha256)"
  if [[ "$first_hash" != "$second_hash" ]]; then
    printf 'Generated output changed between identical pinned generation runs.\n' >&2
    exit 1
  fi
  if [[ "${ENGRAM_PROTO_ALLOW_DIRTY:-0}" != "1" ]] && \
    [[ -n "$(git status --porcelain -- gen)" ]]; then
    printf 'Pinned generation changed committed files under gen/.\n' >&2
    git status --short -- gen >&2
    exit 1
  fi
  printf 'Pinned generation is byte-idempotent.\n'
}

negative_contracts() {
  ./tests/proto_negative.sh
  python3 tests/proto_contracts_selftest.py
}

check_all() {
  lint_contracts
  build_contracts
  verify_manifests
  verify_generated_syntax
  idempotence
  breaking_contracts
  negative_contracts
  printf 'EMP Protobuf contract gate completed.\n'
}

case "${1:-check}" in
  generate)
    generate
    ;;
  lint)
    lint_contracts
    ;;
  build)
    build_contracts
    ;;
  breaking)
    breaking_contracts
    ;;
  manifest)
    verify_manifests
    ;;
  idempotence)
    idempotence
    ;;
  negative)
    negative_contracts
    ;;
  check)
    check_all
    ;;
  *)
    printf 'Usage: %s {generate|lint|build|breaking|manifest|idempotence|negative|check}\n' "$0" >&2
    exit 2
    ;;
esac
