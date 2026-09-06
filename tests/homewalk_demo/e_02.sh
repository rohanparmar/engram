#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
./scripts/mise.sh exec -- cargo test --locked -p engram-core --test homewalk_payload_admission
./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test homewalk_capabilities
./scripts/mise.sh exec -- cargo test --locked -p engram-hub --bin engram-hub-local
./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh \
  homewalk_capabilities_are_scoped_durable_expiring_and_revocable \
  homewalk_signed_sources_bind_current_grant_role_scope_and_exact_wire \
  homewalk_revocation_serializes_before_concurrent_signed_append \
  homewalk_expiry_during_append_rolls_back_all_effects \
  homewalk_capture_and_human_review_have_distinct_signed_admission \
  homewalk_ingest_assertions_require_exact_bridge_or_model_source \
  reviewed_source_cases::reviewed_source_routes_authorize_before_polling_untrusted_body \
  reviewed_source_cases::reviewed_source_admission_preserves_role_ceiling_and_original_receipts \
  reviewed_source_cases::retained_reviews_preserve_mixed_source_profiles_and_reject_changed_receipts \
  reviewed_source_cases::reviewed_source_http_round_trips_exact_v2_and_rejects_implicit_upgrade
