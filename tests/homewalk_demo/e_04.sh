#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh \
  identity_owner_transaction_rolls_back_entity_and_hypothesis \
  identity_owner_transaction_rolls_back_resolution_and_reversal \
  identity_owner_correction_reverses_and_reresolves_in_one_transaction \
  identity_owner_correction_rejects_unlinked_human_event_at_commit \
  identity_owner_correction_rechecks_exact_deferred_lineage \
  identity_owner_correction_keeps_unresolved_target_and_confirmed_new_guards \
  identity_evidence_normalization_is_exact_atomic_and_current \
  identity_evidence_normalization_rejects_partial_corrupt_and_hidden_sources \
  identity_evidence_normalization_rechecks_retained_lineage \
  identity_evidence_normalization_rejects_stale_transaction_snapshots \
  identity_evidence_normalization_denies_each_context_mismatch_before_io \
  identity_evidence_normalization_allocates_once_after_two_observed_waiters \
  identity_evidence_normalization_binds_actual_catalog_actor_before_io \
  identity_evidence_normalization_bounds_aggregate_source_deadline \
  identity_evidence_normalization_bounds_aggregate_message_count \
  identity_evidence_catalog_reopens_numeric_message_order \
  identity_hypothesis_exact_retry_survives_reconnect_and_projection_change
