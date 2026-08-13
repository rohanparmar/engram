#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

fixture_root="$repo_root/tests/fixtures/proto"
temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
scratch_dir="$(mktemp -d "$temp_parent/engram-proto-negative.XXXXXX")"
trap 'python3 "$repo_root/scripts/remove_temp_dir.py" --target "$scratch_dir" --allowed-parent "$temp_parent" --required-prefix engram-proto-negative.' EXIT

expect_failure() {
  local label="$1"
  shift
  if "$@" >"$scratch_dir/$label.log" 2>&1; then
    printf 'Expected negative control to fail: %s\n' "$label" >&2
    return 1
  fi
  printf 'Negative control rejected: %s\n' "$label"
}

expect_failure lint buf lint "$fixture_root/lint"

expect_failure compile protoc \
  --proto_path="$fixture_root/compile" \
  --descriptor_set_out="$scratch_dir/invalid.binpb" \
  "$fixture_root/compile/bad/v1/bad.proto"

baseline="$fixture_root/breaking/baseline"
candidate_unreserved="$fixture_root/breaking/candidate-unreserved"
candidate_reserved="$fixture_root/breaking/candidate-reserved"
candidate_renamed="$fixture_root/breaking/candidate-renamed"
candidate_renumbered="$fixture_root/breaking/candidate-renumbered"
candidate_missing_types="$fixture_root/breaking/candidate-missing-types"
candidate_missing_file="$fixture_root/breaking/candidate-missing-file"

buf build "$baseline" --exclude-source-info --as-file-descriptor-set \
  --output "$scratch_dir/baseline.binpb"
buf build "$baseline" --exclude-source-info --as-file-descriptor-set \
  --output "$scratch_dir/baseline.json"
buf build "$candidate_unreserved" --exclude-source-info --as-file-descriptor-set \
  --output "$scratch_dir/candidate-unreserved.json"
buf build "$candidate_reserved" --exclude-source-info --as-file-descriptor-set \
  --output "$scratch_dir/candidate-reserved.json"
buf build "$candidate_renamed" --exclude-source-info --as-file-descriptor-set \
  --output "$scratch_dir/candidate-renamed.json"
buf build "$candidate_renumbered" --exclude-source-info --as-file-descriptor-set \
  --output "$scratch_dir/candidate-renumbered.json"
buf build "$candidate_missing_types" --exclude-source-info --as-file-descriptor-set \
  --output "$scratch_dir/candidate-missing-types.json"
buf build "$candidate_missing_file" --exclude-source-info --as-file-descriptor-set \
  --output "$scratch_dir/candidate-missing-file.json"

expect_failure breaking buf breaking "$candidate_unreserved" \
  --against "$scratch_dir/baseline.binpb"
expect_failure breaking-reserved-file-policy buf breaking "$candidate_reserved" \
  --against "$scratch_dir/baseline.binpb"
expect_failure reservations python3 tests/proto_contracts.py verify-reservations \
  --baseline-json "$scratch_dir/baseline.json" \
  --candidate-json "$scratch_dir/candidate-unreserved.json"
expect_failure reservation-rename-reuse python3 tests/proto_contracts.py \
  verify-reservations \
  --baseline-json "$scratch_dir/baseline.json" \
  --candidate-json "$scratch_dir/candidate-renamed.json"
expect_failure reservation-renumber python3 tests/proto_contracts.py \
  verify-reservations \
  --baseline-json "$scratch_dir/baseline.json" \
  --candidate-json "$scratch_dir/candidate-renumbered.json"
expect_failure reservation-missing-types python3 tests/proto_contracts.py \
  verify-reservations \
  --baseline-json "$scratch_dir/baseline.json" \
  --candidate-json "$scratch_dir/candidate-missing-types.json"
expect_failure reservation-missing-file python3 tests/proto_contracts.py \
  verify-reservations \
  --baseline-json "$scratch_dir/baseline.json" \
  --candidate-json "$scratch_dir/candidate-missing-file.json"

python3 tests/proto_contracts.py verify-reservations \
  --baseline-json "$scratch_dir/baseline.json" \
  --candidate-json "$scratch_dir/candidate-reserved.json"

expect_failure unpinned-generator python3 tests/proto_contracts.py verify-generators \
  --config "$fixture_root/generation/unpinned.buf.gen.yaml"
expect_failure escaped-generator-output python3 tests/proto_contracts.py \
  verify-generators \
  --config "$fixture_root/generation/escaped-output.buf.gen.yaml"
expect_failure commented-clean python3 tests/proto_contracts.py verify-generators \
  --config "$fixture_root/generation/commented-clean.buf.gen.yaml"
expect_failure rogue-plugin python3 tests/proto_contracts.py verify-generators \
  --config "$fixture_root/generation/rogue-plugin.buf.gen.yaml"
expect_failure weakened-buf-policy python3 tests/proto_contracts.py verify-buf-policy \
  --config "$fixture_root/policy/weakened-buf.yaml"

mkdir -p "$scratch_dir/generated-name/src" "$scratch_dir/generated-marker/src"
cp "$fixture_root/generated-boundary/leaked-name.py.txt" \
  "$scratch_dir/generated-name/src/leak_pb2.py"
cp "$fixture_root/generated-boundary/leaked-marker.rs.txt" \
  "$scratch_dir/generated-marker/src/renamed.rs"
expect_failure generated-name python3 tests/proto_contracts.py \
  verify-no-generated-outside --root "$scratch_dir/generated-name"
expect_failure generated-marker python3 tests/proto_contracts.py \
  verify-no-generated-outside --root "$scratch_dir/generated-marker"

printf 'EMP Protobuf negative controls passed.\n'
