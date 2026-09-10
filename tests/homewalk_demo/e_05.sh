#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
source "$repo_root/tests/homewalk_demo/current_identity_cases.sh"
./scripts/mise.sh exec -- cargo test --locked -p engram-validators --test homewalk_demo
./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test homewalk_measurement_profiles
./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh \
  review_cases::qualification_cases::savepoint::unavailable_later_selector_commits_unknown_without_fresh_prefix \
  review_cases::qualification_cases::savepoint::corrupt_later_selector_commits_contradict_without_fresh_prefix \
  review_cases::qualification_cases::savepoint::native_member_mismatch_rolls_back_fresh_normalization_before_commit \
  review_cases::qualification_cases::retained_teaching_and_measurement_use_exact_owner_inputs \
  review_cases::qualification_cases::retained_containment_uses_verified_measurements \
  review_cases::qualification_cases::retained_support_uses_explicit_axis_and_contact_limit \
  review_cases::qualification_cases::expiry::expiry_during_real_normalization_rolls_back_all_new_segments \
  review_cases::retained_reviews_require_current_controller_and_exact_source_owners \
  homewalk_ingest_assertions_require_exact_bridge_or_model_source \
  homewalk_import_reopens_exact_evidence_before_retaining_verification \
  "${current_identity_tests[@]}"
printf 'E-05 deterministic owner regressions passed; native/empirical qualification, teaching correction, identity and projection acceptance remain pending.\n'
