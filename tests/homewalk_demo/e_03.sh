#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh \
  homewalk_import_keys_and_receipts_survive_reconnect_without_false_completion \
  homewalk_import_http_denies_model_before_polling_body \
  homewalk_unattributed_exact_retry_preserves_legacy_admission \
  homewalk_import_http_returns_correlated_receipts_and_typed_version_failures \
  homewalk_import_resume_binds_sources_to_one_producer \
  homewalk_import_permanent_keys_cannot_escape_through_purpose \
  homewalk_import_reopens_exact_evidence_before_retaining_verification
