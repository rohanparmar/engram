#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cases=(
  world_diff::atomic_world_diff_retains_generic_homewalk_qualification_refusal
  inspector_legacy_history_writer_and_exact_retry_remain_valid
  homewalk_generic_supports_cannot_project_without_source_qualification
  generic_correction_cannot_launder_homewalk_origin_across_keys
  revoked_capture_grant_cannot_launder_ambiguous_generic_source
  expired_capture_grant_cannot_launder_ambiguous_generic_source
  canonical_lineage_cycles_terminate_without_qualifying_sources
  transitive_origin_budget_counts_claims_across_exact_keys
  hidden_anchor_cannot_be_probed_through_projection_source_check
  hidden_incoming_lineage_denies_unchanged_and_readonly_rebuild
  application_sql_cannot_downgrade_homewalk_to_legacy_belief
  wildcard_v0_output_cannot_skip_modern_homewalk_key
  multipurpose_v0_output_cannot_skip_modern_homewalk_key
  legacy_history_cannot_supply_unbound_json_provenance
  legacy_history_rejects_missing_parent_and_malformed_known_lineage
  application_cannot_disable_or_invoke_privileged_projection_guards
  unknown_permissive_policy_denies_replay_without_changing_legacy_hashes
  historical_wildcard_anchor_cannot_assert_invoker_complete_provenance
  historical_v0_claim_cannot_hide_modern_homewalk_key
  correction::real_correction_owner_retains_homewalk_origin_and_pending_state
  correction::real_correction_owner_preserves_generic_legacy_projection
  restored_unknown_permissive_policy_denies_replay_without_changing_legacy_hashes
  rc_edge_exclusion::existing_reader_locks_do_not_exclude_canonical_contradiction
  rc_edge_exclusion::existing_family_latch_excludes_canonical_support_until_reader_releases
  rc_edge_exclusion::existing_reader_locks_do_not_exclude_exact_event_derivation
  rc_edge_exclusion::scope_latch::scope_latch_excludes_public_canonical_contradiction
  rc_edge_exclusion::scope_latch::scope_latch_excludes_all_canonical_claim_and_evidence_kinds
  rc_edge_exclusion::scope_latch::sql::scope_latch_direct_sql_savepoint_and_session_unlock_cannot_bypass
  rc_edge_exclusion::scope_latch::sql::scope_latch_preserves_noncycle_isolation_and_exact_retry
  rc_edge_exclusion::scope_latch::sql::scope_latch_privilege_and_catalog_boundaries
  rc_edge_exclusion::scope_latch::sql::compatibility::scope_latch_rejects_wrong_scope_before_wait
  rc_edge_exclusion::scope_latch::sql::compatibility::scope_latch_keeps_cycle_isolation_and_hidden_parent_denial
  rc_edge_exclusion::scope_latch::sql::compatibility::scope_latch_preserves_evidence_snapshot_isolation_and_readonly_denial
  correction::scope_latch::scope_latch_real_correction_requires_reader_entity_nowait_restart
  restored_rc_edge_exclusion::scope_latch::sql::scope_latch_privilege_and_catalog_boundaries
)
build_identity_state="$(mktemp "${TMPDIR:-/tmp}/engram-projection-build-identity.XXXXXX")"
cleanup() {
  exit_status=$?
  trap - EXIT
  if ! rm -f -- "$build_identity_state"; then
    if [[ "$exit_status" == 0 ]]; then exit_status=1; fi
  fi
  exit "$exit_status"
}
trap cleanup EXIT
python3 "$repo_root/tests/site-ledger/build_identity.py" prepare "$repo_root" "$build_identity_state"
for acceptance_test in "${cases[@]}"; do
  printf 'Running projection-guard acceptance case: %s\n' "$acceptance_test"
  python3 "$repo_root/tests/site-ledger/build_identity.py" run "$repo_root" "$build_identity_state" -- \
    bash "$repo_root/tests/homewalk_demo/projection_guard_postgres.sh" "$acceptance_test"
done
printf 'Projection guard matrix passed: %s fresh-database cases.\n' "${#cases[@]}"
