#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cases=(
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
)
for acceptance_test in "${cases[@]}"; do
  printf 'Running projection-guard acceptance case: %s\n' "$acceptance_test"
  bash "$repo_root/tests/homewalk_demo/projection_guard_postgres.sh" "$acceptance_test"
done
printf 'Projection guard matrix passed: %s fresh-database cases.\n' "${#cases[@]}"
