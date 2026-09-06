#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh \
  identity_owner_transaction_rolls_back_entity_and_hypothesis \
  identity_owner_transaction_rolls_back_resolution_and_reversal \
  identity_evidence_normalization_is_exact_atomic_and_current \
  identity_evidence_normalization_rejects_partial_corrupt_and_hidden_sources \
  identity_evidence_normalization_rechecks_retained_lineage \
  identity_hypothesis_exact_retry_survives_reconnect_and_projection_change
