#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-m1-004-red-$PPID-$$"

fail() {
  printf 'Site-ledger PostgreSQL test failed: %s\n' "$*" >&2
  exit 1
}

restart_selector="native_startup::cold_client::native_installed_client_reconciles_after_database_process_restart"
image_restart_selector="native_startup::source_import::image_teaching::original_image_teaching_survives_database_process_restart"
personal_restart_selector="native_startup::source_import::image_teaching::personal::personal_original_teaching_survives_database_process_restart"
personal_b830_restart_selector="native_startup::source_import::image_teaching::personal::b830c82::personal_b830_original_teaching_survives_database_process_restart"
personal_b830_history_restart_selector="native_startup::source_import::image_teaching::personal::b830c82::personal_b830_history_survives_database_process_restart"
personal_bounded_restart_selector="native_startup::source_import::image_teaching::personal::bounded::personal_bounded_teaching_survives_database_process_restart"
image_identity_restart_selector="native_startup::source_import::image_teaching::personal::identity::personal_image_identity_preserves_teaching_after_database_restart"
personal_bounded_history_restart_selector="native_startup::source_import::image_teaching::personal::bounded::personal_bounded_history_survives_database_process_restart"
correction_restart_selector="native_startup::source_import::image_teaching::personal::correction::personal_image_correction_survives_database_process_restart"
native_identity_restart_selector="native_startup::memory::identity_correction::native_identity_sdk_reconciles_after_committed_loss_and_database_restart"
native_same_restart_selector="native_startup::memory::identity_correction::native_identity_corrected_same_sdk_reconciles_after_committed_loss_and_database_restart"
restart_owner=""
restart_descriptor=""
build_identity_state=""
restart_volume=""
unset ENGRAM_NATIVE_DB_RESTART_DESCRIPTOR
for selected in "$@"; do
  if [[ "$selected" == "$restart_selector" || "$selected" == "$image_restart_selector" || "$selected" == "$image_identity_restart_selector" || "$selected" == "$personal_restart_selector" || "$selected" == "$personal_b830_restart_selector" || "$selected" == "$personal_b830_history_restart_selector" || "$selected" == "$personal_bounded_restart_selector" || "$selected" == "$personal_bounded_history_restart_selector" || "$selected" == "$correction_restart_selector" || "$selected" == "$native_identity_restart_selector" || "$selected" == "$native_same_restart_selector" ]]; then
    (( $# == 1 )) || fail "database restart requires a dedicated single-selector invocation"
    restart_owner="engram-native-db-$(python3 -c 'import uuid; print(uuid.uuid4().hex)')"
    restart_volume="${restart_owner}-data"
    restart_endpoint="${DOCKER_HOST:-}"
    if [[ -z "$restart_endpoint" ]]; then
      restart_context="$(docker context show)"
      restart_endpoint="$(docker context inspect "$restart_context" --format '{{.Endpoints.docker.Host}}')"
    fi
    [[ "$restart_endpoint" == unix:///* && "$restart_endpoint" != *$'\n'* && "$restart_endpoint" != *$'\r'* ]] \
      || fail "restart requires a pinned local Docker endpoint"
    docker() { command docker --host "$restart_endpoint" "$@"; }
  fi
done

source "$repo_root/tests/homewalk_demo/current_identity_cases.sh"

test_target_for() {
  case "$1" in
    native_import_python_cli_reconciles_lost_response_and_current_authority)
      printf 'homewalk_import_client_postgres\n'
      ;;
    native_mapping::current_identity::*)
      printf 'homewalk_native_import\n'
      ;;
    image_teaching_cases::image_teaching_source_preserves_exact_human_intent_and_retry \
      |image_teaching_cases::image_correction_source_uses_explicit_policy_and_current_review \
      |human_teaching_cases::human_teaching_exact_zero_is_admitted_once_and_reopens \
      |human_teaching_cases::human_teaching_nested_scope_cannot_escape_receiving_context \
      |human_teaching_cases::human_teaching_http_is_explicit_and_preserves_old_routes \
      |human_teaching_cases::human_teaching_changed_event_identity_is_a_conflict \
      |human_teaching_cases::human_teaching_http_authorizes_before_body_and_rechecks_after_body \
      |human_teaching_cases::human_teaching_rejects_roles_keys_source_spoofing_and_revoked_retry \
      |human_teaching_cases::human_teaching_signed_malformed_payloads_do_not_append \
      |human_teaching_cases::human_teaching_does_not_upgrade_installed_policy_or_old_teaching \
      |human_teaching_cases::human_teaching_expiry_at_final_write_rolls_back_every_effect \
      |human_teaching_cases::human_teaching_http_bounds_body_deadline_and_conflicts)
      printf 'homewalk_admission_postgres\n'
      ;;
    current_consent_receiver \
      |current_consent_original_history_requires_independent_current_grant \
      |current_consent_original_attestations_are_closed_and_bound \
      |current_consent_historical_withdrawal_survives_new_current_grant \
      |current_consent_original_resealed_substitutions_are_denied \
      |current_consent_historical_selection_cannot_authorize_current_use \
      |current_consent_original_current_withdrawal_survives_retry_and_reopen \
      |operator::current_consent_original_public_operator \
      |current_consent_manifest_scope \
      |current_consent_transaction_controls \
      |current_consent_suspension \
      |current_consent_source_kind \
      |current_consent_source_key_reference \
      |current_consent_enrollment_expiry \
      |current_consent_effect_expiry \
      |current_consent_ticket_binding \
      |current_consent_effect_wins_lock \
      |current_consent_withdrawal_wins_lock \
      |current_consent_append_history \
      |current_consent_exact_corpus_limit \
      |current_consent_authority_bindings \
      |current_consent_empty_baseline \
      |current_consent_empty_baseline_unknown_basis \
      |current_consent_empty_baseline_unknown_method \
      |current_consent_empty_baseline_malformed_authority \
      |operator::current_consent_public_operator \
      |operator::current_consent_public_operator_aa9 \
      |operator::current_consent_public_operator_app_2271d48 \
      |operator::current_consent_public_operator_app \
      |source_scope::current_consent_source_reader_has_only_scoped_select)
      printf 'homewalk_current_consent\n'
      ;;
    native_import_retains_verified_stage_across_retry_and_reopen \
      |native_import_rechecks_every_original_file_after_verified_staging \
      |native_import_observes_withdrawal_committed_during_document_io \
      |native_import_rechecks_external_policy_after_final_original_read \
      |native_import_preflights_declared_member_against_decoded_archive_budget \
      |native_import_preflights_declared_member_against_tree_member_budget \
      |native_import_keeps_historical_capture_but_requires_current_controller \
      |native_import_terminal_retry_requires_current_consent \
      |native_import_negative_receipt_serializes_with_withdrawal \
      |native_import_quarantines_changed_archive \
      |native_import_quarantines_changed_session_manifest \
      |native_import_quarantines_changed_package_index \
      |native_import_quarantines_changed_seal_receipt \
      |native_import_quarantines_changed_package_verification_receipt \
      |native_import_quarantines_changed_hash_tree \
      |native_import_quarantines_changed_tree_projection \
      |native_import_quarantines_changed_manifest_validation_receipt \
      |native_import_quarantines_changed_consent_receipt \
      |native_import_quarantines_changed_export_receipt \
      |native_import_quarantines_changed_original_member \
      |native_http::image_teaching_http_deadline_includes_waiting_for_shared_owners \
      |native_startup::image_teaching_startup_rejects_unsupported_native_image_profiles \
      |native_startup::source_import::image_teaching::original_image_teaching_creates_both_canonical_endpoints_once \
      |native_startup::source_import::image_teaching::original_image_teaching_is_queried_by_name_after_cold_restart \
      |native_startup::source_import::image_teaching::original_image_teaching_reads_refuse_missing_originals_and_withdrawn_consent \
      |native_startup::source_import::image_teaching::original_image_teaching_preserves_same_name_identities_and_explicit_selection_history \
      |native_startup::source_import::image_teaching::original_image_teaching_query_rechecks_consent_after_entity_lock_wait \
      |native_startup::source_import::image_teaching::original_image_teaching_survives_database_process_restart \
      |native_startup::source_import::image_teaching::personal::personal_original_source_and_human_teaching_need_no_participant_journal \
      |native_startup::source_import::image_teaching::personal::personal_bounded_original_teaching_reopens_after_receiver_restart \
      |native_startup::source_import::image_teaching::personal::identity::refusals::personal_image_identity_refuses_substitutions_and_revoked_review_without_effects \
      |native_startup::source_import::image_teaching::personal::identity::refusals::personal_image_identity_is_explicit_and_legacy_receivers_stay_closed \
      |native_startup::source_import::image_teaching::personal::identity::personal_image_identity_preserves_teaching_after_database_restart \
      |native_startup::source_import::image_teaching::personal::bounded::personal_bounded_teaching_survives_database_process_restart \
      |native_startup::source_import::image_teaching::personal::bounded::personal_bounded_history_survives_database_process_restart \
      |native_startup::source_import::image_teaching::personal::bounded::personal_bounded_receiver_rejects_mixed_profiles_without_writes \
      |native_startup::source_import::image_teaching::personal::bounded::personal_bounded_receiver_preserves_declared_and_operator_byte_limits \
      |native_startup::source_import::image_teaching::personal::correction::personal_image_correction_preserves_original_history_after_cold_restart \
      |native_startup::source_import::image_teaching::personal::correction::personal_image_correction_rechecks_controller_and_rolls_back_failed_append \
      |native_startup::source_import::image_teaching::personal::correction::personal_image_correction_survives_database_process_restart \
      |native_startup::source_import::image_teaching::personal::correction::personal_image_correction_waits_for_frozen_reader_before_commit \
      |native_startup::source_import::image_teaching::personal::correction::personal_image_correction_fences_frozen_reader_after_commit \
      |native_startup::source_import::image_teaching::personal::personal_original_teaching_survives_database_process_restart \
      |native_startup::source_import::image_teaching::personal::b830c82::personal_b830_original_teaching_survives_database_process_restart \
      |native_startup::source_import::image_teaching::personal::b830c82::personal_b830_history_survives_database_process_restart \
      |native_startup::source_import::image_teaching::personal::b830c82::personal_b830_receiver_rejects_old_pair_and_participant_configuration \
      |native_startup::source_import::image_teaching::personal::personal_startup_rejects_participant_fields_and_missing_policy_without_writes \
      |native_startup::source_import::image_teaching::personal::personal_documents_exceeding_policy_limits_stop_before_material_reads \
      |native_http::native_http_explicit_owner_verifies_originals_and_retries_exactly \
      |native_http::native_http_default_router_does_not_implicitly_install_native_owner \
      |native_http::native_http_reopens_missing_and_tampered_originals \
      |native_http::native_http_withdrawal_denies_use_but_not_authorized_metadata \
      |native_http::native_http_authorizes_and_validates_headers_before_polling_body \
      |native_http::native_http_rechecks_controller_after_body_read \
      |native_mcap_members::evidence_read::native_evidence_read_reverifies_missing_and_changed_originals \
      |native_mcap_members::source_evidence::source_only_evidence_returns_exact_selected_messages_after_store_reopen \
      |native_mcap_members::source_evidence::source_only_evidence_http_returns_correlated_metadata_and_selected_mcap \
      |native_mcap_members::source_evidence::authorization::source_only_evidence_http_checks_both_current_grants_and_policy_before_input \
      |native_mcap_members::source_evidence::authorization::source_only_evidence_http_rejects_unsupported_or_unbounded_input_and_nonmembers \
      |native_mcap_members::source_evidence::lifecycle::source_only_evidence_reopens_every_original_and_never_repairs_missing_binding \
      |native_mcap_members::source_evidence::lifecycle::source_only_evidence_refuses_catalog_revocation_during_original_io \
      |native_mcap_members::source_evidence::lifecycle::source_only_evidence_refuses_signed_withdrawal_during_original_io \
      |native_mcap_members::source_evidence::lifecycle::source_only_evidence_serializes_evidence_revocation_during_original_io \
      |native_startup::source_import::evidence::source_only_installed_evidence_reads_after_cold_restart_and_refuses_missing_or_revoked \
      |native_startup::source_import::evidence::original_2271d48_installed_evidence_survives_restart_and_refuses_missing_or_revoked \
      |native_mcap_members::evidence_read::native_evidence_read_observes_signed_withdrawal_during_original_io \
      |native_mcap_members::evidence_read::native_evidence_read_refuses_wrong_kind_and_revoked_memory_grants \
      |native_mcap_members::evidence_read::native_evidence_read_serializes_memory_revocation_during_original_io \
      |native_mcap_members::evidence_read::native_evidence_read_preserves_selected_original_metadata \
      |native_mcap_members::evidence_read::native_evidence_read_refuses_mismatched_import_and_non_member \
      |native_mcap_members::evidence_read::native_evidence_read_refuses_current_native_withdrawal \
      |native_mcap_members::evidence_read::native_evidence_read_refuses_catalog_revocation_during_original_io \
      |native_mcap_members::native_mcap_member_keeps_signed_selector_through_retry_and_reopen \
      |native_mcap_members::native_mcap_member_rechecks_catalog_policy_after_selector_io \
      |native_mcap_members::native_mcap_member_rechecks_catalog_policy_at_final_stage \
      |native_mcap_members::native_mcap_member_reopens_missing_original_and_resumes_exact_import \
      |native_mcap_members::native_mcap_member_quarantines_changed_raw_file_permanently \
      |native_mcap_members::native_mcap_member_preserves_conjunctive_time_and_frame_selector \
      |native_mcap_members::native_mcap_member_quarantines_unknown_signed_topic \
      |native_mcap_members::native_mcap_member_quarantines_unresolvable_signed_frame \
      |native_mcap_members::native_mcap_member_retains_capture_but_requires_current_controller \
      |native_mcap_members::native_mcap_member_rechecks_current_privacy_after_selector_io \
      |native_mcap_members::native_mcap_member_rechecks_source_visibility_after_selector_io \
      |native_mcap_members::native_mcap_member_observes_signed_withdrawal_during_selector_io \
      |native_mcap_members::native_mcap_member_charges_extra_catalog_read_before_protected_io \
      |native_mcap_members::native_mcap_member_without_catalog_stores_retryable_pending \
      |native_mapping::native_mapping_confirm_new_writes_real_source_bound_identity_effect \
      |native_mapping::native_mapping_reject_retains_open_hypothesis_without_resolution \
      |native_mapping::native_mapping_unresolved_records_only_canonical_unresolved_review \
      |native_mapping::native_mapping_retry_reopens_ancillary_original \
      |native_mapping::native_mapping_retry_denies_current_native_withdrawal \
      |native_mapping::native_mapping_post_effect_policy_denial_rolls_back_every_canonical_effect \
      |native_mapping::native_mapping_denies_current_expired_signer_despite_historical_inputs \
      |native_mapping::native_mapping_denies_unconfigured_native_privacy_pair \
      |native_mapping::proposed_claims::native_import_creates_real_proposed_claim_for_explicit_canonical_place \
      |native_mapping::proposed_claims::native_proposed_claim_is_refused_by_actual_generic_projection_owner \
      |native_mapping::proposed_claims::native_proposed_claim_allows_actual_human_same_with_immutable_original_subject \
      |native_mapping::proposed_claims::negative::native_proposed_claim_denies_missing_canonical_place \
      |native_mapping::proposed_claims::negative::native_proposed_claim_denies_wrong_canonical_endpoint_type \
      |native_mapping::proposed_claims::negative::native_proposed_claim_denies_wrong_canonical_endpoint_privacy_scope \
      |native_mapping::proposed_claims::negative::native_proposed_claim_denies_original_unmapped_external_shelf \
      |native_mapping::proposed_claims::negative::native_proposed_claim_post_effect_denial_rolls_back_claim_edges_and_mapping \
      |native_mapping::proposed_claims::negative::native_proposed_claim_retry_reopens_original_and_denies_withdrawal \
      |native_mapping::proposed_claims::negative::native_proposed_claim_denies_wrong_current_world_profile_pin \
      |native_mapping::proposed_claims::negative::native_proposed_claim_denies_wrong_model_binding_pin \
      |native_mapping::proposed_claims::negative::native_proposed_claim_denies_current_expired_effect_signer \
      |native_mapping::proposed_claims::negative::native_proposed_claim_rejected_identity_retains_mapping_without_claim \
      |native_mapping::proposed_claims::negative::native_proposed_claim_unresolved_identity_retains_mapping_without_claim \
      |native_mapping::proposed_claims::negative::native_proposed_claim_exact_aggregate_read_budget_succeeds \
      |native_mapping::proposed_claims::negative::native_proposed_claim_one_byte_below_aggregate_read_budget_denies_before_mapping_io \
      |native_mapping::proposed_claims::multiselector::native_proposed_claim_retains_two_disjoint_exact_selector_edges \
      |native_mapping::proposed_claims::multiselector::native_multiselector_exact_extra_read_budget_succeeds \
      |native_mapping::proposed_claims::multiselector::native_multiselector_one_byte_below_extra_read_budget_denies_before_mapping_io \
      |native_mapping::proposed_claims::multiselector::native_multiselector_denied_extra_mapping_source_rolls_back_parent_segment \
      |native_mapping::proposed_claims::multiselector::native_multiselector_missing_extra_original_has_no_canonical_effects \
      |native_mapping::proposed_claims::multiselector::native_multiselector_tampered_extra_original_has_no_canonical_effects \
      |native_mapping::proposed_claims::multiselector::native_multiselector_post_effect_denial_rolls_back_claim_identity_and_segments \
      |native_mapping::proposed_claims::multiselector::cold_owner::native_claim_cold_owners_recover_exact_receipt_and_two_derivations \
      |native_mapping::proposed_claims::multiselector::cold_owner::denials::native_claim_cold_missing_extra_original_preserves_history_and_recovers \
      |native_mapping::proposed_claims::multiselector::cold_owner::denials::native_claim_cold_tampered_extra_original_quarantines_without_mutating_history \
      |native_mapping::proposed_claims::multiselector::cold_owner::denials::native_claim_cold_missing_ancillary_document_denies_without_new_effects \
      |native_mapping::proposed_claims::multiselector::cold_owner::denials::native_claim_cold_current_withdrawal_denies_without_rewriting_history \
      |native_mapping::proposed_claims::multiselector::cold_owner::expiry::native_claim_cold_expired_participant_controller_key_denies_retry \
      |native_mapping::proposed_claims::multiselector::cold_owner::expiry::native_claim_cold_expired_import_capability_denies_retry \
      |controller_revocation::direct_app_revocation_rejects_hidden_purpose_and_retains_exact_retry \
      |controller_revocation::direct_app_revocation_waits_for_native_controller_transaction \
      |controller_revocation::latch::keys::revocation_latch_preserves_expired_grant_revocation \
      |controller_revocation::latch::keys::revocation_latch_signed_big_endian_sql_vectors \
      |controller_revocation::latch::keys::revocation_latch_uses_real_high_bit_controller_fingerprint \
      |controller_revocation::latch::privileges::revocation_latch_keeps_existing_isolation_retry_and_db_record_time \
      |controller_revocation::latch::privileges::revocation_latch_keeps_invoker_privileges_and_copy_denial \
      |controller_revocation::latch::privileges::revocation_latch_savepoint_rollback_releases_but_session_unlock_cannot \
      |controller_revocation::latch::revocation_latch_denies_hidden_grant_and_absent_context \
      |controller_revocation::latch::revocation_latch_denies_wrong_and_null_scope_before_wait \
      |controller_revocation::public_revoke_waits_for_native_controller_transaction_then_denies_retry \
      |native_mapping::human_teaching_claims::currentness::human_denies_hidden_current_source_policy_before_native_lookup \
      |native_mapping::human_teaching_claims::currentness::human_rejects_actual_reject_mapping \
      |native_mapping::human_teaching_claims::currentness::human_rejects_actual_unresolved_mapping \
      |native_mapping::human_teaching_claims::currentness::human_with_new_model_opt_in_never_creates_first_model_claim \
      |native_mapping::human_teaching_claims::http::native_human_teaching_public_append_preserves_attribution_and_exact_retry \
      |native_mapping::human_teaching_claims::exact_human_zero_prior_creates_independent_proposed_claim \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_batch_event \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_batch_hash \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_candidate_hash \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_candidate_id \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_event_selection \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_ordinal \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_package \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_predicate \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_revision \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_session \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_valid_time \
      |native_mapping::human_teaching_claims::hostile::human_rejects_other_value \
      |native_mapping::human_teaching_claims::hostile::human_rejects_rewritten_subject \
      |native_mapping::human_teaching_claims::hostile::human_rejects_scope_dimension \
      |native_mapping::human_teaching_claims::hostile::human_rejects_superseding_source \
      |native_mapping::human_teaching_claims::human_claim_with_model_opt_in_preserves_model_and_mapping_on_exact_retry \
      |native_mapping::human_teaching_claims::read_only::native_read_only_owner_refuses_import_and_human_claim_mutations \
      |native_mapping::human_teaching_claims::human_negative_zero_is_preserved_by_canonical_postgres_and_retry \
      |native_mapping::human_teaching_claims::multiselector::human_missing_extra_event_association_is_not_repaired \
      |native_mapping::human_teaching_claims::multiselector::human_missing_extra_normalization_index_is_not_repaired \
      |native_mapping::human_teaching_claims::multiselector::human_multiselector_denied_extra_source_has_no_side_effects \
      |native_mapping::human_teaching_claims::multiselector::human_multiselector_exact_budget_appends_two_edges_without_other_effects \
      |native_mapping::human_teaching_claims::multiselector::human_multiselector_one_byte_below_budget_denies_before_ancillary_io \
      |native_mapping::human_teaching_claims::multiselector::human_multiselector_retry_reopens_exact_extra_original \
      |native_mapping::human_teaching_claims::races::human_claim_write_holds_current_consent_until_commit \
      |native_mapping::human_teaching_claims::races::human_import_expiry_during_real_claim_write_rolls_back_every_effect \
      |native_mapping::human_teaching_claims::retry_state::human_retry_refuses_changed_canonical_append_content \
      |native_mapping::human_teaching_claims::retry_state::human_retry_refuses_missing_derived_from_without_repair \
      |native_mapping::human_teaching_claims::retry_state::human_retry_refuses_multiple_canonical_claims_for_one_assertion \
      |native_mapping::human_teaching_claims::transactions::human_denies_ambiguous_separate_assertion_without_rewriting_prior_claim \
      |native_mapping::human_teaching_claims::transactions::human_edge_failure_rolls_back_real_claim_without_orphan_id \
      |native_mapping::human_teaching_claims::transactions::human_missing_event_segment_association_is_not_repaired \
      |native_mapping::human_teaching_claims::transactions::human_missing_evidence_index_is_not_repaired \
      |native_mapping::human_teaching_claims::transactions::human_post_claim_policy_denial_rolls_back_and_allows_clean_retry \
      |native_mapping::human_teaching_claims::transactions::human_rejects_object_in_place_slot \
      |native_mapping::human_teaching_claims::transactions::human_rejects_other_place_privacy_scope \
      |native_mapping::human_teaching_claims::transactions::human_requires_actual_place \
      |native_mapping::human_teaching_claims::transactions::human_requires_current_import_grant_after_source_admission \
      |native_mapping::human_teaching_claims::transactions::human_retry_reopens_original_bytes_and_current_consent \
      |native_mapping::human_teaching_claims::transactions::human_review_source_does_not_authorize_import_controller \
      |native_mapping::human_teaching_claims::transactions::human_source_prior_must_be_present_finite_and_in_range \
      |native_startup::memory::configured_native_receiver_creates_mapping_and_human_teaching_after_restart \
      |native_startup::memory::identity_correction::native_identity_sdk_reconciles_after_committed_loss_and_receiver_restart \
      |native_startup::memory::identity_correction::native_identity_sdk_reconciles_after_committed_loss_and_database_restart \
      |native_startup::memory::identity_correction::native_identity_corrected_same_sdk_reconciles_after_committed_loss_and_database_restart \
      |native_startup::memory::configured_native_writer_rejects_unpinned_keys_scope_and_implicit_dependencies \
      |native_startup::operator::operator_registers_explicit_local_scope_without_policy_or_consent \
      |native_startup::native_startup_process_preserves_review_pending_across_restart \
      |native_startup::cold_client::native_installed_client_reconciles_after_receiver_process_restart \
      |native_startup::cold_client::native_installed_client_reconciles_after_database_process_restart \
      |native_startup::native_startup_process_opens_actual_mcap_and_preserves_selector \
      |native_startup::native_startup_default_process_keeps_native_owner_uninstalled \
      |native_startup::native_startup_rejects_ambiguous_receiver_endpoint \
      |native_startup::native_startup_rejects_changed_closed_or_unbounded_configuration \
      |native_startup::native_startup_rejects_nonregular_or_readable_private_files \
      |native_startup::native_startup_rejects_broad_or_shared_database_credentials \
      |native_startup::aa9::aa9_source_route_requires_its_explicit_receiving_profile \
      |native_startup::app::app_2271d48_source_route_requires_its_explicit_receiving_profile \
      |native_startup::app::app_source_route_requires_its_explicit_receiving_profile \
      |native_startup::app::app_2271d48_source_import_rechecks_exact_profiles_before_missing_original_io \
      |native_startup::app::app_source_import_rechecks_exact_profiles_before_missing_original_io \
      |native_startup::source_import::source_only_installed_client_reconciles_after_cold_receiver_restart \
      |native_startup::source_import::original_2271d48_installed_client_reconciles_after_cold_receiver_restart \
      |native_startup::source_import::source_only_startup_refuses_legacy_and_mixed_native_profiles \
      |source_import::source_only_import_verifies_without_model_and_survives_retry_reopen_and_revocation \
      |source_import::source_only_import_reopens_missing_and_corrupt_material_and_denies_withdrawal \
      |source_import::personal_command_cannot_select_an_exemption_on_a_participant_owner \
      |source_import::policy::source_only_current_policy_denial_precedes_body_and_key_or_command_decoding \
      |native_startup::native_startup_human_route_requires_separate_explicit_opt_in \
      |native_startup::native_startup_keeps_current_consent_live_after_configuration_is_loaded \
      |native_startup::native_startup_never_installs_missing_source_policy \
      |native_mapping::second_view::native_mapping_lookalike_second_anchor_remains_distinct_when_human_confirms_new \
      |native_mapping::second_view::native_mapping_lookalike_second_anchor_remains_unresolved_when_human_abstains)
      printf 'homewalk_native_import\n'
      ;;
    identity_evidence_normalization_is_exact_atomic_and_current \
      |identity_evidence_normalization_rejects_partial_corrupt_and_hidden_sources \
      |identity_evidence_normalization_rechecks_retained_lineage \
      |identity_evidence_normalization_rejects_stale_transaction_snapshots \
      |identity_evidence_normalization_denies_each_context_mismatch_before_io \
      |identity_evidence_normalization_allocates_once_after_two_observed_waiters \
      |identity_evidence_normalization_binds_actual_catalog_actor_before_io \
      |identity_evidence_normalization_bounds_aggregate_source_deadline \
      |identity_evidence_normalization_bounds_aggregate_message_count \
      |identity_evidence_catalog_reopens_numeric_message_order)
      printf 'identity_evidence_lib\n'
      ;;
    native_document_reads_exact_signed_whole_objects_without_effects \
      |native_document_rejects_changed_sources_scope_and_revoked_policy \
      |native_document_rechecks_relational_visibility_after_read)
      printf 'native_document_lib\n'
      ;;
    identity_owner_transaction_rolls_back_entity_and_hypothesis \
      |identity_owner_transaction_rolls_back_resolution_and_reversal \
      |identity_owner_correction_reverses_and_reresolves_in_one_transaction \
      |identity_owner_correction_rejects_unlinked_human_event_at_commit \
      |identity_owner_correction_rechecks_exact_deferred_lineage \
      |identity_owner_correction_keeps_unresolved_target_and_confirmed_new_guards)
      printf 'identity_owner_lib\n'
      ;;
    review_cases::qualification_cases::savepoint::unavailable_later_selector_commits_unknown_without_fresh_prefix \
      |review_cases::qualification_cases::savepoint::corrupt_later_selector_commits_contradict_without_fresh_prefix \
      |review_cases::qualification_cases::savepoint::native_member_mismatch_rolls_back_fresh_normalization_before_commit \
      |review_cases::qualification_cases::retained_teaching_and_measurement_use_exact_owner_inputs \
      |review_cases::qualification_cases::expiry::expiry_during_real_normalization_rolls_back_all_new_segments \
      |review_cases::qualification_cases::retained_containment_uses_verified_measurements \
      |review_cases::qualification_cases::retained_support_uses_explicit_axis_and_contact_limit \
      |review_cases::retained_reviews_require_current_controller_and_exact_source_owners \
      |verified_import_cases::verified_import_http_denies_model_before_polling_body)
      printf 'homewalk_admission_postgres\n'
      ;;
    verified_import_cases::verified_import_retains_outer_command_across_restart_and_version_collisions \
      |reviewed_source_cases::reviewed_source_routes_authorize_before_polling_untrusted_body \
      |aa9_sources::aa9_source_admission_retains_exact_receipts_and_current_authorization \
      |app_sources::app_2271d48_source_admission_retains_exact_signed_bytes_and_rechecks_current_authorization \
      |app_sources::app_source_admission_retains_exact_signed_bytes_and_rechecks_current_authorization \
      |reviewed_source_cases::reviewed_source_admission_preserves_role_ceiling_and_original_receipts \
      |reviewed_source_cases::retained_reviews_preserve_mixed_source_profiles_and_reject_changed_receipts \
      |reviewed_source_cases::reviewed_source_http_round_trips_exact_v2_and_rejects_implicit_upgrade \
      |verified_import_cases::verified_import_http_round_trips_and_rejects_implicit_upgrades)
      printf 'homewalk_admission_postgres\n'
      ;;
    model_binding_is_exact_immutable_and_cold_retryable_without_claims \
      |model_binding_resolves_exact_admitted_model_provenance_without_effects \
      |model_binding_concurrent_exact_retry_ignores_restrictive_session_defaults \
      |model_binding_configured_service_cannot_mask_immutable_model_actor)
      printf 'model_bindings_postgres\n'
      ;;
    homewalk_import_keys_and_receipts_survive_reconnect_without_false_completion \
      |homewalk_import_http_denies_model_before_polling_body \
      |homewalk_import_resume_binds_sources_to_one_producer \
      |homewalk_import_permanent_keys_cannot_escape_through_purpose \
      |homewalk_import_reopens_exact_evidence_before_retaining_verification \
      |homewalk_unattributed_exact_retry_preserves_legacy_admission \
      |homewalk_import_http_returns_correlated_receipts_and_typed_version_failures \
      |homewalk_capabilities_are_scoped_durable_expiring_and_revocable \
      |homewalk_signed_sources_bind_current_grant_role_scope_and_exact_wire \
      |homewalk_revocation_serializes_before_concurrent_signed_append \
      |homewalk_expiry_during_append_rolls_back_all_effects \
      |homewalk_capture_and_human_review_have_distinct_signed_admission \
      |homewalk_ingest_assertions_require_exact_bridge_or_model_source)
      printf 'homewalk_admission_postgres\n'
      ;;
    identity_hypothesis_exact_retry_survives_reconnect_and_projection_change)
      printf 'identity_retry_postgres\n'
      ;;
    world_profiles_persist_reopen_and_rebuild_without_duplicate_revisions \
      |atomic_diff::world_memory_diff_preserves_exact_cuts_and_readonly_state \
      |atomic_diff::world_memory_diff_keeps_one_snapshot_across_concurrent_projection \
      |atomic_diff::world_memory_diff_fails_wholly_and_preserves_historical_pointer_independence)
      printf 'world_postgres\n'
      ;;
    local_candidate_batch_commits_event_and_outbox_once_and_replays_as_duplicate \
      |replay_fixed_set_collapses_missing_parents_and_hidden_sidecars \
      |batch_preserves_accepted_duplicate_rejected_and_quarantined_order \
      |identity_conflict_is_rejected_without_admission_or_outbox \
      |rls_blocks_tenant_site_and_purpose_escape \
      |outbox_failure_rolls_back_event_and_admission \
      |production_append_fails_closed_without_policy_authority \
      |local_candidate_is_append_once_and_rejects_rotation)
      printf 'site_event_ledger\n'
      ;;
    generated_grpc_client_appends_exact_golden_wire_to_postgresql_hub)
      printf 'append_events_hub_grpc\n'
      ;;
    postgres_sync_replays_exact_operation_and_conflicts_on_digest \
      |postgres_sync_supersedes_concurrent_streams_before_effects \
      |postgres_sync_failure_rolls_back_event_receipt_and_cursor \
      |postgres_runtime_observations_are_append_only_and_forward_ordered \
      |postgres_runtime_replay_rejects_malformed_stored_canonical_body \
      |postgres_runtime_replay_rejects_tampered_stored_indexed_field \
      |postgres_runtime_goodbye_and_heartbeat_race_is_serialized \
      |postgres_runtime_direct_goodbye_inserts_serialize_before_close_check \
      |postgres_runtime_direct_inserts_require_heartbeat_first_and_contiguous_revision \
      |postgres_runtime_direct_insert_recorded_at_is_server_stamped \
      |postgres_runtime_writer_enforces_robot_boot_row_budget \
      |postgres_runtime_writer_enforces_robot_boot_byte_budget \
      |postgres_runtime_rejects_wildcard_purpose_rows \
      |postgres_runtime_rejects_concrete_rows_on_wildcard_sessions \
      |postgres_runtime_rejects_rows_with_mismatched_session_purpose \
      |postgres_inspector_rejects_runtime_body_column_and_digest_mismatch \
      |postgres_inspector_rejects_malformed_goodbye_before_offline_projection)
      printf 'sync_postgres\n'
      ;;
    evidence_ticket_requires_exact_parent_and_replays_exact_issue \
      |evidence_ticket_rejects_current_scope_event_with_mismatched_descriptor \
      |evidence_upload_observation_and_durability_are_distinct_and_idempotent \
      |concurrent_exact_upload_observations_converge_on_one_row \
      |evidence_transfer_facts_are_bound_to_one_robot_boot_scope)
      printf 'sync_evidence_postgres\n'
      ;;
    registration_is_idempotent_and_versions_activate_monotonically)
      printf 'robot_manifest_postgres\n'
      ;;
    durable_local_evidence_reopens_after_service_reconnect_and_rejects_changed_bytes \
      |running_local_hub_reopens_exact_evidence_after_restart_and_rejects_changed_bytes \
      |running_local_hub_opens_presigned_evidence_without_disclosing_bearer)
      printf 'evidence_catalog_postgres\n'
      ;;
    inspector::world_tests::inspector_world_missing_projection_still_requires_current_memory_owner \
      |inspector::world_tests::populated::inspector_world_populated_legacy_projection_allows_current_model_subject \
      |inspector::world_tests::populated::inspector_world_populated_modes_preserve_exact_history_and_halfopen_time \
      |inspector::world_tests::populated::inspector_world_populated_read_rejects_subject_operator_scope_and_registry_substitution \
      |inspector::world_tests::populated::inspector_world_reopens_exact_source_integrity_before_releasing_populated_read \
      |inspector::world_tests::populated::inspector_world_grant_expiry_during_canonical_read_discards_buffered_projection)
      printf 'inspector_world\n'
      ;;
    inspector::world_tests::native::inspector_world_native_candidate_requires_current_consent_for_missing_projection \
      |inspector::world_tests::native::shared_session::inspector_world_shared_session_imports_preflight_before_consent_locks \
      |inspector::world_tests::native::measured::inspector_world_native_measurement_explanation_uses_retained_source_and_current_consent \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_wrong_profile_stays_unknown \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_wrong_actor_stays_unknown \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_candidate_substitution_refuses_whole_read \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_selector_substitution_refuses_whole_read \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_missing_profile_is_not_configured \
      |inspector::world_tests::native::measured::inspector_native_measurement_pinned_startup_consumes_current_owner \
      |inspector::world_tests::native::measured::inspector_native_measurement_cli_pinned_startup_consumes_current_owner \
      |inspector::world_tests::native::measured::inspector_native_evidence_cli_pinned_startup_consumes_current_owner \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_preserves_equal_payload_distinct_events \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_missing_input_stays_unknown \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_accepts_bounded_large_fields \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_refuses_oversized_retained_response \
      |inspector::world_tests::native::measured::inspector_native_measurement_http_preserves_retained_coordinates_and_unknown_uncertainty \
      |inspector::world_tests::native::measured::inspector_world_native_measurement_coordinates_preserve_absent_uncertainty \
      |inspector::world_tests::native::measured::inspector_world_native_measurement_wrong_service_stays_unknown \
      |inspector::world_tests::native::measured::inspector_world_native_measurement_wrong_profile_stays_unknown \
      |inspector::world_tests::native::measured::inspector_world_native_measurement_unselected_time_stays_unknown \
      |inspector::world_tests::native::measured::inspector_world_native_measurement_candidate_hash_substitution_denies_read \
      |inspector::world_tests::native::measured::inspector_world_native_measurement_source_selector_substitution_denies_read \
      |inspector::world_tests::native::measured::inspector_world_native_measurement_missing_normalization_stays_missing \
      |inspector::world_tests::native::measured::inspector_world_native_measured_read_serializes_concurrent_withdrawal \
      |inspector::world_tests::native::identity::inspector_world_native_identity_consumes_current_mapping_without_measurement_config \
      |inspector::world_tests::native::identity::inspector_native_identity_unresolved_retains_review_navigation \
      |inspector::world_tests::native::identity::inspector_native_identity_rejected_retains_review_navigation \
      |inspector::world_tests::native::identity::inspector_native_identity_lookalike_second_view_preserves_distinct_review \
      |inspector::world_tests::native::native_teaching::inspector_native_teaching_reads_canonical_human_claim_with_current_access \
      |inspector::world_tests::native::native_identity_startup::inspector_native_identity_pinned_startup_consumes_current_owner \
      |inspector::world_tests::native::identity::inspector_world_native_identity_reversal_is_current_at_historical_cut \
      |inspector::world_tests::native::identity::inspector_world_native_identity_hidden_declaration_cannot_bypass_retained_mapping)
      printf 'inspector_native_world\n'
      ;;
    postgres_registered_robot_is_visible_through_route \
      |postgres_sync_index_preserves_exact_head_and_unknowns)
      printf 'inspector_api\n'
      ;;
    generated_sync_client_replays_exact_batch_and_closes_cleanly)
      printf 'sync_local_service\n'
      ;;
    edge_client_replays_pending_batch_after_lost_ack_without_duplicate_effect \
      |edge_client_applies_committed_pause_and_persists_ack \
      |legacy_sync_version_leaves_pause_pending_without_dispatch \
      |edge_client_transfers_exact_mcap_and_reconnects_without_duplicate_effect \
      |wildcard_sync_client_transfers_event_and_evidence_without_runtime_observation)
      printf 'edge_sync_local_service\n'
      ;;
    workload_certificate_rotation_preserves_edge_and_hub_sync_state)
      printf 'edge_sync_local_service\n'
      ;;
    model_proposal_ingest_atomically_appends_event_claim_and_exact_evidence \
      |out_of_domain_proposal_persists_quarantine_event_without_claim_or_belief \
      |proposal_rejects_evidence_object_outside_the_trusted_privacy_domain \
      |proposal_rejects_non_model_actor_without_durable_effect \
      |proposal_store_rejects_a_conflicting_caller_domain_policy \
      |proposal_rejects_a_missing_exact_evidence_reference \
      |proposal_receipt_reports_partial_event_completion_as_accepted)
      printf 'proposal_ingestion_postgres\n'
      ;;
    *)
      return 1
      ;;
  esac
}

cleanup() {
  status=$?
  trap - EXIT
  if (( status != 0 )) && docker inspect "$container" >/dev/null 2>&1; then
    printf '\nPostgreSQL container state after failure:\n' >&2
    docker inspect \
      --format 'status={{.State.Status}} exit_code={{.State.ExitCode}} error={{.State.Error}}' \
      "$container" >&2 || true
    printf '\nPostgreSQL container log tail:\n' >&2
    docker logs --tail 200 "$container" >&2 || true
  fi
  if [[ -z "$restart_owner" ]]; then
    docker rm --force --volumes "$container" >/dev/null 2>&1 || true
  else
    cleanup_id="$(docker inspect --format '{{.Id}}' "$container" 2>/dev/null || true)"
    cleanup_label="$(docker inspect --format '{{index .Config.Labels "org.engram.native-db-restart"}}' "$container" 2>/dev/null || true)"
    if [[ -n "$cleanup_id" && "$cleanup_label" == "$restart_owner" && ( -z "${restart_id:-}" || "$cleanup_id" == "$restart_id" ) ]]; then
      if docker rm --force --volumes "$cleanup_id" >/dev/null 2>&1; then
        printf 'Removed owned restart container: %s\n' "$cleanup_id"
      else
        printf 'Owned restart container removal failed\n' >&2
        status=1
      fi
    else
      printf 'Owned restart container cleanup unresolved: inspection or ownership mismatch\n' >&2
      status=1
    fi
  fi
  if [[ -n "$restart_volume" ]]; then
    if [[ "$(docker volume inspect --format '{{index .Labels "org.engram.native-db-restart"}}' "$restart_volume" 2>/dev/null || true)" == "$restart_owner" ]]; then
      if docker volume rm "$restart_volume" >/dev/null 2>&1; then
        printf 'Removed owned restart volume: %s\n' "$restart_volume"
      else
        printf 'Owned restart volume removal failed\n' >&2
        status=1
      fi
    else
      printf 'Owned restart volume cleanup unresolved: inspection or ownership mismatch\n' >&2
      status=1
    fi
  fi
  if [[ -n "$restart_descriptor" ]]; then rm -f "$restart_descriptor"; fi
  if [[ -n "$build_identity_state" ]]; then rm -f "$build_identity_state"; fi
  exit "$status"
}
trap cleanup EXIT

command -v docker >/dev/null 2>&1 || fail "Docker is required"

if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build --tag "$image" "$repo_root/db/container"
fi

restart_options=(--detach --name "$container")
published_database="127.0.0.1::5432"
if [[ -n "$restart_owner" ]]; then
  if docker volume inspect "$restart_volume" >/dev/null 2>&1; then
    fail "restart volume already exists; refusing reuse"
  fi
  docker volume create --label "org.engram.native-db-restart=$restart_owner" "$restart_volume" >/dev/null
  [[ "$(docker volume inspect --format '{{index .Labels "org.engram.native-db-restart"}}' "$restart_volume")" == "$restart_owner" ]] \
    || fail "new restart volume ownership does not match"
  # Docker's empty host-port allocation may change on stop/start. Select once;
  # the subsequent explicit bind fails closed if another process wins the race.
  restart_port="$(python3 - <<'PYPORT'
import socket
with socket.socket() as listener:
    listener.bind(("127.0.0.1", 0))
    print(listener.getsockname()[1])
PYPORT
)"
  published_database="127.0.0.1:${restart_port}:5432"
  printf 'Owned restart PostgreSQL fixed endpoint: 127.0.0.1:%s\n' "$restart_port"
  restart_options+=(--label "org.engram.native-db-restart=$restart_owner" --mount "type=volume,src=$restart_volume,dst=/var/lib/postgresql")
fi
docker run "${restart_options[@]}" \
  --env POSTGRES_DB=engram \
  --env POSTGRES_PASSWORD=postgres \
  --publish "$published_database" \
  "$image" >/dev/null

if [[ -n "$restart_owner" ]]; then
  restart_descriptor="$(mktemp "${TMPDIR:-/tmp}/engram-native-db-restart.XXXXXX")"
  restart_id="$(docker inspect --format '{{.Id}}' "$container")"
  python3 - "$restart_descriptor" "$restart_id" "$restart_owner" "$restart_volume" "$restart_endpoint" <<'PYDESC'
import json, sys
from pathlib import Path
Path(sys.argv[1]).write_text(json.dumps(dict(zip(("container", "owner", "volume", "endpoint"), sys.argv[2:], strict=True))))
PYDESC
  python3 "$repo_root/tests/site-ledger/owned_restart.py" --verify-only "$restart_descriptor"
  export ENGRAM_NATIVE_DB_RESTART_DESCRIPTOR="$restart_descriptor"
fi

ready=false
for ((attempt = 1; attempt <= 600; attempt += 1)); do
  # The entrypoint's temporary initialization server accepts only Unix sockets.
  # Require the final TCP server before applying migrations.
  if docker exec "$container" psql \
      --no-psqlrc --host=127.0.0.1 --username postgres --dbname engram \
      --command 'SELECT 1' >/dev/null 2>&1; then
    ready=true
    break
  fi
  state="$(docker inspect --format '{{.State.Status}}' "$container" 2>/dev/null || true)"
  [[ "$state" == "running" ]] \
    || fail "PostgreSQL container stopped during startup (state: ${state:-missing})"
  if (( attempt % 100 == 0 )); then
    printf 'Waiting for PostgreSQL readiness (%s/600)\n' "$attempt" >&2
  fi
  sleep 0.1
done
[[ "$ready" == "true" ]] || fail "PostgreSQL did not become ready within 60 seconds"

docker exec "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --command "
    CREATE SCHEMA engram_meta;
    CREATE TABLE engram_meta.schema_migrations (
      version integer PRIMARY KEY CHECK (version > 0),
      name text NOT NULL UNIQUE,
      checksum text NOT NULL,
      applied_at timestamptz NOT NULL DEFAULT clock_timestamp(),
      applied_by name NOT NULL DEFAULT session_user,
      server_version integer NOT NULL
        DEFAULT current_setting('server_version_num')::integer
    );
  " >/dev/null

for migration in "$repo_root"/db/migrations/*.sql; do
  docker exec --interactive "$container" psql \
    --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
    --single-transaction --file - < "$migration" >/dev/null
done

docker exec "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --command "
    CREATE ROLE engram_hub_test LOGIN PASSWORD 'engram-hub-test'
      NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
    GRANT engram_app TO engram_hub_test;

    CREATE ROLE engram_consent_test LOGIN PASSWORD 'synthetic-receiver-only'
      NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
    CREATE ROLE engram_consent_import_test LOGIN PASSWORD 'synthetic-import-only'
      NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
    GRANT engram_consent_receiver TO engram_consent_test;
    GRANT engram_app TO engram_consent_import_test;
    ALTER ROLE engram_consent_import_test SET default_transaction_isolation='repeatable read';

    INSERT INTO engram.tenants (tenant_id, display_name)
    VALUES ('01989abc-0000-7000-8000-000000000002', 'Golden fixture tenant');
    INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope)
    VALUES (
      '01989abc-0000-7000-8000-000000000003',
      '01989abc-0000-7000-8000-000000000002',
      'Golden fixture site',
      ARRAY['fixture']
    );
    INSERT INTO engram.actors (
      actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
    ) VALUES
      (
        '01989abc-0000-7000-8000-000000000004',
        '01989abc-0000-7000-8000-000000000002',
        '01989abc-0000-7000-8000-000000000003',
        'ADAPTER',
        'Golden fixture source',
        ARRAY['fixture']
      ),
      (
        '01989abc-0000-7000-8000-000000000005',
        '01989abc-0000-7000-8000-000000000002',
        '01989abc-0000-7000-8000-000000000003',
        'ROBOT',
        'Golden fixture robot',
        ARRAY['fixture']
      );
  " >/dev/null

host_port="$(docker inspect \
  --format '{{(index (index .NetworkSettings.Ports "5432/tcp") 0).HostPort}}' \
  "$container")"
[[ "$host_port" =~ ^[0-9]+$ ]] || fail "could not resolve the PostgreSQL host port"

cd "$repo_root"

default_tests=(
  native_import_python_cli_reconciles_lost_response_and_current_authority
  native_startup::cold_client::native_installed_client_reconciles_after_receiver_process_restart
  inspector::world_tests::inspector_world_missing_projection_still_requires_current_memory_owner
  inspector::world_tests::populated::inspector_world_populated_legacy_projection_allows_current_model_subject
  inspector::world_tests::populated::inspector_world_populated_modes_preserve_exact_history_and_halfopen_time
  inspector::world_tests::populated::inspector_world_populated_read_rejects_subject_operator_scope_and_registry_substitution
  inspector::world_tests::populated::inspector_world_reopens_exact_source_integrity_before_releasing_populated_read
  inspector::world_tests::populated::inspector_world_grant_expiry_during_canonical_read_discards_buffered_projection
  inspector::world_tests::native::inspector_world_native_candidate_requires_current_consent_for_missing_projection
  inspector::world_tests::native::shared_session::inspector_world_shared_session_imports_preflight_before_consent_locks
  inspector::world_tests::native::measured::inspector_world_native_measurement_explanation_uses_retained_source_and_current_consent
  inspector::world_tests::native::measured::inspector_native_measurement_http_wrong_profile_stays_unknown
  inspector::world_tests::native::measured::inspector_native_measurement_http_wrong_actor_stays_unknown
  inspector::world_tests::native::measured::inspector_native_measurement_http_candidate_substitution_refuses_whole_read
  inspector::world_tests::native::measured::inspector_native_measurement_http_selector_substitution_refuses_whole_read
  inspector::world_tests::native::measured::inspector_native_measurement_http_missing_profile_is_not_configured
  inspector::world_tests::native::measured::inspector_native_measurement_pinned_startup_consumes_current_owner
  inspector::world_tests::native::measured::inspector_native_measurement_cli_pinned_startup_consumes_current_owner
  inspector::world_tests::native::measured::inspector_native_evidence_cli_pinned_startup_consumes_current_owner
  inspector::world_tests::native::measured::inspector_native_measurement_http_preserves_equal_payload_distinct_events
  inspector::world_tests::native::measured::inspector_native_measurement_http_missing_input_stays_unknown
  inspector::world_tests::native::measured::inspector_native_measurement_http_accepts_bounded_large_fields
  inspector::world_tests::native::measured::inspector_native_measurement_http_refuses_oversized_retained_response
  inspector::world_tests::native::measured::inspector_native_measurement_http_preserves_retained_coordinates_and_unknown_uncertainty
  inspector::world_tests::native::measured::inspector_world_native_measurement_coordinates_preserve_absent_uncertainty
  inspector::world_tests::native::measured::inspector_world_native_measurement_wrong_service_stays_unknown
  inspector::world_tests::native::measured::inspector_world_native_measurement_wrong_profile_stays_unknown
  inspector::world_tests::native::measured::inspector_world_native_measurement_unselected_time_stays_unknown
  inspector::world_tests::native::measured::inspector_world_native_measurement_candidate_hash_substitution_denies_read
  inspector::world_tests::native::measured::inspector_world_native_measurement_source_selector_substitution_denies_read
  inspector::world_tests::native::measured::inspector_world_native_measurement_missing_normalization_stays_missing
  inspector::world_tests::native::measured::inspector_world_native_measured_read_serializes_concurrent_withdrawal
  inspector::world_tests::native::identity::inspector_world_native_identity_consumes_current_mapping_without_measurement_config
  inspector::world_tests::native::identity::inspector_native_identity_unresolved_retains_review_navigation
  inspector::world_tests::native::identity::inspector_native_identity_rejected_retains_review_navigation
  inspector::world_tests::native::identity::inspector_native_identity_lookalike_second_view_preserves_distinct_review
  inspector::world_tests::native::native_teaching::inspector_native_teaching_reads_canonical_human_claim_with_current_access
  inspector::world_tests::native::native_identity_startup::inspector_native_identity_pinned_startup_consumes_current_owner
  inspector::world_tests::native::identity::inspector_world_native_identity_reversal_is_current_at_historical_cut
  inspector::world_tests::native::identity::inspector_world_native_identity_hidden_declaration_cannot_bypass_retained_mapping
  image_teaching_cases::image_teaching_source_preserves_exact_human_intent_and_retry
  image_teaching_cases::image_correction_source_uses_explicit_policy_and_current_review
  human_teaching_cases::human_teaching_exact_zero_is_admitted_once_and_reopens
  human_teaching_cases::human_teaching_nested_scope_cannot_escape_receiving_context
  human_teaching_cases::human_teaching_http_is_explicit_and_preserves_old_routes
  human_teaching_cases::human_teaching_changed_event_identity_is_a_conflict
  human_teaching_cases::human_teaching_http_authorizes_before_body_and_rechecks_after_body
  human_teaching_cases::human_teaching_rejects_roles_keys_source_spoofing_and_revoked_retry
  human_teaching_cases::human_teaching_signed_malformed_payloads_do_not_append
  human_teaching_cases::human_teaching_does_not_upgrade_installed_policy_or_old_teaching
  human_teaching_cases::human_teaching_expiry_at_final_write_rolls_back_every_effect
  human_teaching_cases::human_teaching_http_bounds_body_deadline_and_conflicts
  current_consent_receiver
  current_consent_original_history_requires_independent_current_grant
  current_consent_original_attestations_are_closed_and_bound
  current_consent_historical_withdrawal_survives_new_current_grant
  current_consent_original_resealed_substitutions_are_denied
  current_consent_historical_selection_cannot_authorize_current_use
  current_consent_original_current_withdrawal_survives_retry_and_reopen
  operator::current_consent_original_public_operator
  current_consent_manifest_scope
  current_consent_transaction_controls
  current_consent_suspension
  current_consent_source_kind
  current_consent_source_key_reference
  current_consent_enrollment_expiry
  current_consent_effect_expiry
  current_consent_ticket_binding
  current_consent_effect_wins_lock
  current_consent_withdrawal_wins_lock
  current_consent_append_history
  current_consent_exact_corpus_limit
  current_consent_authority_bindings
  current_consent_empty_baseline
  current_consent_empty_baseline_unknown_basis
  current_consent_empty_baseline_unknown_method
  current_consent_empty_baseline_malformed_authority
  operator::current_consent_public_operator
  operator::current_consent_public_operator_aa9
  operator::current_consent_public_operator_app_2271d48
  operator::current_consent_public_operator_app
  source_scope::current_consent_source_reader_has_only_scoped_select
  native_import_retains_verified_stage_across_retry_and_reopen
  native_import_rechecks_every_original_file_after_verified_staging
  native_import_observes_withdrawal_committed_during_document_io
  native_import_rechecks_external_policy_after_final_original_read
  native_import_preflights_declared_member_against_decoded_archive_budget
  native_import_preflights_declared_member_against_tree_member_budget
  native_import_keeps_historical_capture_but_requires_current_controller
  native_import_terminal_retry_requires_current_consent
  native_import_negative_receipt_serializes_with_withdrawal
  native_import_quarantines_changed_archive
  native_import_quarantines_changed_session_manifest
  native_import_quarantines_changed_package_index
  native_import_quarantines_changed_seal_receipt
  native_import_quarantines_changed_package_verification_receipt
  native_import_quarantines_changed_hash_tree
  native_import_quarantines_changed_tree_projection
  native_import_quarantines_changed_manifest_validation_receipt
  native_import_quarantines_changed_consent_receipt
  native_import_quarantines_changed_export_receipt
  native_import_quarantines_changed_original_member
  native_http::image_teaching_http_deadline_includes_waiting_for_shared_owners
  native_startup::image_teaching_startup_rejects_unsupported_native_image_profiles
  native_startup::source_import::image_teaching::original_image_teaching_creates_both_canonical_endpoints_once
  native_startup::source_import::image_teaching::original_image_teaching_is_queried_by_name_after_cold_restart
  native_startup::source_import::image_teaching::original_image_teaching_reads_refuse_missing_originals_and_withdrawn_consent
  native_startup::source_import::image_teaching::original_image_teaching_preserves_same_name_identities_and_explicit_selection_history
  native_startup::source_import::image_teaching::original_image_teaching_query_rechecks_consent_after_entity_lock_wait
  native_http::native_http_explicit_owner_verifies_originals_and_retries_exactly
  native_http::native_http_default_router_does_not_implicitly_install_native_owner
  native_http::native_http_reopens_missing_and_tampered_originals
  native_http::native_http_withdrawal_denies_use_but_not_authorized_metadata
  native_http::native_http_authorizes_and_validates_headers_before_polling_body
  native_http::native_http_rechecks_controller_after_body_read
  native_mcap_members::evidence_read::native_evidence_read_reverifies_missing_and_changed_originals
  native_mcap_members::source_evidence::source_only_evidence_returns_exact_selected_messages_after_store_reopen
  native_mcap_members::source_evidence::source_only_evidence_http_returns_correlated_metadata_and_selected_mcap
  native_mcap_members::source_evidence::authorization::source_only_evidence_http_checks_both_current_grants_and_policy_before_input
  native_mcap_members::source_evidence::authorization::source_only_evidence_http_rejects_unsupported_or_unbounded_input_and_nonmembers
  native_mcap_members::source_evidence::lifecycle::source_only_evidence_reopens_every_original_and_never_repairs_missing_binding
  native_mcap_members::source_evidence::lifecycle::source_only_evidence_refuses_catalog_revocation_during_original_io
  native_mcap_members::source_evidence::lifecycle::source_only_evidence_refuses_signed_withdrawal_during_original_io
  native_mcap_members::source_evidence::lifecycle::source_only_evidence_serializes_evidence_revocation_during_original_io
  native_startup::source_import::evidence::source_only_installed_evidence_reads_after_cold_restart_and_refuses_missing_or_revoked
  native_startup::source_import::evidence::original_2271d48_installed_evidence_survives_restart_and_refuses_missing_or_revoked
  native_mcap_members::evidence_read::native_evidence_read_observes_signed_withdrawal_during_original_io
  native_mcap_members::evidence_read::native_evidence_read_refuses_wrong_kind_and_revoked_memory_grants
  native_mcap_members::evidence_read::native_evidence_read_serializes_memory_revocation_during_original_io
  native_mcap_members::evidence_read::native_evidence_read_preserves_selected_original_metadata
  native_mcap_members::evidence_read::native_evidence_read_refuses_mismatched_import_and_non_member
  native_mcap_members::evidence_read::native_evidence_read_refuses_current_native_withdrawal
  native_mcap_members::evidence_read::native_evidence_read_refuses_catalog_revocation_during_original_io
  native_mcap_members::native_mcap_member_keeps_signed_selector_through_retry_and_reopen
  native_mcap_members::native_mcap_member_rechecks_catalog_policy_after_selector_io
  native_mcap_members::native_mcap_member_rechecks_catalog_policy_at_final_stage
  native_mcap_members::native_mcap_member_reopens_missing_original_and_resumes_exact_import
  native_mcap_members::native_mcap_member_quarantines_changed_raw_file_permanently
  native_mcap_members::native_mcap_member_preserves_conjunctive_time_and_frame_selector
  native_mcap_members::native_mcap_member_quarantines_unknown_signed_topic
  native_mcap_members::native_mcap_member_quarantines_unresolvable_signed_frame
  native_mcap_members::native_mcap_member_retains_capture_but_requires_current_controller
  native_mcap_members::native_mcap_member_rechecks_current_privacy_after_selector_io
  native_mcap_members::native_mcap_member_observes_signed_withdrawal_during_selector_io
  native_mcap_members::native_mcap_member_rechecks_source_visibility_after_selector_io
  native_mcap_members::native_mcap_member_charges_extra_catalog_read_before_protected_io
  native_mcap_members::native_mcap_member_without_catalog_stores_retryable_pending
  native_mapping::native_mapping_confirm_new_writes_real_source_bound_identity_effect
  native_mapping::native_mapping_reject_retains_open_hypothesis_without_resolution
  native_mapping::native_mapping_unresolved_records_only_canonical_unresolved_review
  native_mapping::native_mapping_retry_reopens_ancillary_original
  native_mapping::native_mapping_retry_denies_current_native_withdrawal
  native_mapping::native_mapping_post_effect_policy_denial_rolls_back_every_canonical_effect
  native_mapping::native_mapping_denies_current_expired_signer_despite_historical_inputs
  native_mapping::native_mapping_denies_unconfigured_native_privacy_pair
  native_mapping::proposed_claims::native_import_creates_real_proposed_claim_for_explicit_canonical_place
  native_mapping::proposed_claims::native_proposed_claim_is_refused_by_actual_generic_projection_owner
  native_mapping::proposed_claims::native_proposed_claim_allows_actual_human_same_with_immutable_original_subject
  native_mapping::proposed_claims::negative::native_proposed_claim_denies_missing_canonical_place
  native_mapping::proposed_claims::negative::native_proposed_claim_denies_wrong_canonical_endpoint_type
  native_mapping::proposed_claims::negative::native_proposed_claim_denies_wrong_canonical_endpoint_privacy_scope
  native_mapping::proposed_claims::negative::native_proposed_claim_denies_original_unmapped_external_shelf
  native_mapping::proposed_claims::negative::native_proposed_claim_post_effect_denial_rolls_back_claim_edges_and_mapping
  native_mapping::proposed_claims::negative::native_proposed_claim_retry_reopens_original_and_denies_withdrawal
  native_mapping::proposed_claims::negative::native_proposed_claim_denies_wrong_current_world_profile_pin
  native_mapping::proposed_claims::negative::native_proposed_claim_denies_wrong_model_binding_pin
  native_mapping::proposed_claims::negative::native_proposed_claim_denies_current_expired_effect_signer
  native_mapping::proposed_claims::negative::native_proposed_claim_rejected_identity_retains_mapping_without_claim
  native_mapping::proposed_claims::negative::native_proposed_claim_unresolved_identity_retains_mapping_without_claim
  native_mapping::proposed_claims::negative::native_proposed_claim_exact_aggregate_read_budget_succeeds
  native_mapping::proposed_claims::negative::native_proposed_claim_one_byte_below_aggregate_read_budget_denies_before_mapping_io
  native_mapping::proposed_claims::multiselector::native_proposed_claim_retains_two_disjoint_exact_selector_edges
  native_mapping::proposed_claims::multiselector::native_multiselector_exact_extra_read_budget_succeeds
  native_mapping::proposed_claims::multiselector::native_multiselector_one_byte_below_extra_read_budget_denies_before_mapping_io
  native_mapping::proposed_claims::multiselector::native_multiselector_denied_extra_mapping_source_rolls_back_parent_segment
  native_mapping::proposed_claims::multiselector::native_multiselector_missing_extra_original_has_no_canonical_effects
  native_mapping::proposed_claims::multiselector::native_multiselector_tampered_extra_original_has_no_canonical_effects
  native_mapping::proposed_claims::multiselector::native_multiselector_post_effect_denial_rolls_back_claim_identity_and_segments
  native_mapping::proposed_claims::multiselector::cold_owner::native_claim_cold_owners_recover_exact_receipt_and_two_derivations
  native_mapping::proposed_claims::multiselector::cold_owner::denials::native_claim_cold_missing_extra_original_preserves_history_and_recovers
  native_mapping::proposed_claims::multiselector::cold_owner::denials::native_claim_cold_tampered_extra_original_quarantines_without_mutating_history
  native_mapping::proposed_claims::multiselector::cold_owner::denials::native_claim_cold_missing_ancillary_document_denies_without_new_effects
  native_mapping::proposed_claims::multiselector::cold_owner::denials::native_claim_cold_current_withdrawal_denies_without_rewriting_history
  native_mapping::proposed_claims::multiselector::cold_owner::expiry::native_claim_cold_expired_participant_controller_key_denies_retry
  native_mapping::proposed_claims::multiselector::cold_owner::expiry::native_claim_cold_expired_import_capability_denies_retry
  controller_revocation::direct_app_revocation_rejects_hidden_purpose_and_retains_exact_retry
  controller_revocation::direct_app_revocation_waits_for_native_controller_transaction
  controller_revocation::latch::keys::revocation_latch_preserves_expired_grant_revocation
  controller_revocation::latch::keys::revocation_latch_signed_big_endian_sql_vectors
  controller_revocation::latch::keys::revocation_latch_uses_real_high_bit_controller_fingerprint
  controller_revocation::latch::privileges::revocation_latch_keeps_existing_isolation_retry_and_db_record_time
  controller_revocation::latch::privileges::revocation_latch_keeps_invoker_privileges_and_copy_denial
  controller_revocation::latch::privileges::revocation_latch_savepoint_rollback_releases_but_session_unlock_cannot
  controller_revocation::latch::revocation_latch_denies_hidden_grant_and_absent_context
  controller_revocation::latch::revocation_latch_denies_wrong_and_null_scope_before_wait
  controller_revocation::public_revoke_waits_for_native_controller_transaction_then_denies_retry
  native_mapping::human_teaching_claims::currentness::human_denies_hidden_current_source_policy_before_native_lookup
  native_mapping::human_teaching_claims::currentness::human_rejects_actual_reject_mapping
  native_mapping::human_teaching_claims::currentness::human_rejects_actual_unresolved_mapping
  native_mapping::human_teaching_claims::currentness::human_with_new_model_opt_in_never_creates_first_model_claim
  native_mapping::human_teaching_claims::http::native_human_teaching_public_append_preserves_attribution_and_exact_retry
  native_mapping::human_teaching_claims::exact_human_zero_prior_creates_independent_proposed_claim
  native_mapping::human_teaching_claims::hostile::human_rejects_other_batch_event
  native_mapping::human_teaching_claims::hostile::human_rejects_other_batch_hash
  native_mapping::human_teaching_claims::hostile::human_rejects_other_candidate_hash
  native_mapping::human_teaching_claims::hostile::human_rejects_other_candidate_id
  native_mapping::human_teaching_claims::hostile::human_rejects_other_event_selection
  native_mapping::human_teaching_claims::hostile::human_rejects_other_ordinal
  native_mapping::human_teaching_claims::hostile::human_rejects_other_package
  native_mapping::human_teaching_claims::hostile::human_rejects_other_predicate
  native_mapping::human_teaching_claims::hostile::human_rejects_other_revision
  native_mapping::human_teaching_claims::hostile::human_rejects_other_session
  native_mapping::human_teaching_claims::hostile::human_rejects_other_valid_time
  native_mapping::human_teaching_claims::hostile::human_rejects_other_value
  native_mapping::human_teaching_claims::hostile::human_rejects_rewritten_subject
  native_mapping::human_teaching_claims::hostile::human_rejects_scope_dimension
  native_mapping::human_teaching_claims::hostile::human_rejects_superseding_source
  native_mapping::human_teaching_claims::human_claim_with_model_opt_in_preserves_model_and_mapping_on_exact_retry
  native_mapping::human_teaching_claims::read_only::native_read_only_owner_refuses_import_and_human_claim_mutations
  native_mapping::human_teaching_claims::human_negative_zero_is_preserved_by_canonical_postgres_and_retry
  native_mapping::human_teaching_claims::multiselector::human_missing_extra_event_association_is_not_repaired
  native_mapping::human_teaching_claims::multiselector::human_missing_extra_normalization_index_is_not_repaired
  native_mapping::human_teaching_claims::multiselector::human_multiselector_denied_extra_source_has_no_side_effects
  native_mapping::human_teaching_claims::multiselector::human_multiselector_exact_budget_appends_two_edges_without_other_effects
  native_mapping::human_teaching_claims::multiselector::human_multiselector_one_byte_below_budget_denies_before_ancillary_io
  native_mapping::human_teaching_claims::multiselector::human_multiselector_retry_reopens_exact_extra_original
  native_mapping::human_teaching_claims::races::human_claim_write_holds_current_consent_until_commit
  native_mapping::human_teaching_claims::races::human_import_expiry_during_real_claim_write_rolls_back_every_effect
  native_mapping::human_teaching_claims::retry_state::human_retry_refuses_changed_canonical_append_content
  native_mapping::human_teaching_claims::retry_state::human_retry_refuses_missing_derived_from_without_repair
  native_mapping::human_teaching_claims::retry_state::human_retry_refuses_multiple_canonical_claims_for_one_assertion
  native_mapping::human_teaching_claims::transactions::human_denies_ambiguous_separate_assertion_without_rewriting_prior_claim
  native_mapping::human_teaching_claims::transactions::human_edge_failure_rolls_back_real_claim_without_orphan_id
  native_mapping::human_teaching_claims::transactions::human_missing_event_segment_association_is_not_repaired
  native_mapping::human_teaching_claims::transactions::human_missing_evidence_index_is_not_repaired
  native_mapping::human_teaching_claims::transactions::human_post_claim_policy_denial_rolls_back_and_allows_clean_retry
  native_mapping::human_teaching_claims::transactions::human_rejects_object_in_place_slot
  native_mapping::human_teaching_claims::transactions::human_rejects_other_place_privacy_scope
  native_mapping::human_teaching_claims::transactions::human_requires_actual_place
  native_mapping::human_teaching_claims::transactions::human_requires_current_import_grant_after_source_admission
  native_mapping::human_teaching_claims::transactions::human_retry_reopens_original_bytes_and_current_consent
  native_mapping::human_teaching_claims::transactions::human_review_source_does_not_authorize_import_controller
  native_mapping::human_teaching_claims::transactions::human_source_prior_must_be_present_finite_and_in_range
  native_startup::memory::configured_native_receiver_creates_mapping_and_human_teaching_after_restart
  native_startup::memory::identity_correction::native_identity_sdk_reconciles_after_committed_loss_and_receiver_restart
  native_startup::memory::configured_native_writer_rejects_unpinned_keys_scope_and_implicit_dependencies
  native_startup::operator::operator_registers_explicit_local_scope_without_policy_or_consent
  native_startup::native_startup_process_preserves_review_pending_across_restart
  native_startup::native_startup_process_opens_actual_mcap_and_preserves_selector
  native_startup::native_startup_default_process_keeps_native_owner_uninstalled
  native_startup::native_startup_rejects_ambiguous_receiver_endpoint
  native_startup::native_startup_rejects_changed_closed_or_unbounded_configuration
  native_startup::native_startup_rejects_nonregular_or_readable_private_files
  native_startup::native_startup_rejects_broad_or_shared_database_credentials
  native_startup::aa9::aa9_source_route_requires_its_explicit_receiving_profile
  native_startup::app::app_2271d48_source_route_requires_its_explicit_receiving_profile
  native_startup::app::app_source_route_requires_its_explicit_receiving_profile
  native_startup::app::app_2271d48_source_import_rechecks_exact_profiles_before_missing_original_io
  native_startup::app::app_source_import_rechecks_exact_profiles_before_missing_original_io
  native_startup::source_import::source_only_installed_client_reconciles_after_cold_receiver_restart
  native_startup::source_import::original_2271d48_installed_client_reconciles_after_cold_receiver_restart
  native_startup::source_import::source_only_startup_refuses_legacy_and_mixed_native_profiles
  source_import::source_only_import_verifies_without_model_and_survives_retry_reopen_and_revocation
  source_import::source_only_import_reopens_missing_and_corrupt_material_and_denies_withdrawal
  source_import::personal_command_cannot_select_an_exemption_on_a_participant_owner
  source_import::policy::source_only_current_policy_denial_precedes_body_and_key_or_command_decoding
  native_startup::native_startup_human_route_requires_separate_explicit_opt_in
  native_startup::native_startup_keeps_current_consent_live_after_configuration_is_loaded
  native_startup::native_startup_never_installs_missing_source_policy
  native_mapping::second_view::native_mapping_lookalike_second_anchor_remains_distinct_when_human_confirms_new
  native_mapping::second_view::native_mapping_lookalike_second_anchor_remains_unresolved_when_human_abstains
  native_document_reads_exact_signed_whole_objects_without_effects
  native_document_rejects_changed_sources_scope_and_revoked_policy
  native_document_rechecks_relational_visibility_after_read
  reviewed_source_cases::reviewed_source_routes_authorize_before_polling_untrusted_body
  identity_owner_transaction_rolls_back_entity_and_hypothesis
  identity_owner_transaction_rolls_back_resolution_and_reversal
  identity_owner_correction_reverses_and_reresolves_in_one_transaction
  identity_owner_correction_rejects_unlinked_human_event_at_commit
  identity_owner_correction_rechecks_exact_deferred_lineage
  identity_owner_correction_keeps_unresolved_target_and_confirmed_new_guards
  identity_evidence_normalization_is_exact_atomic_and_current
  identity_evidence_normalization_rejects_partial_corrupt_and_hidden_sources
  identity_evidence_normalization_rechecks_retained_lineage
  identity_evidence_normalization_rejects_stale_transaction_snapshots
  identity_evidence_normalization_denies_each_context_mismatch_before_io
  identity_evidence_normalization_allocates_once_after_two_observed_waiters
  identity_evidence_normalization_binds_actual_catalog_actor_before_io
  identity_evidence_normalization_bounds_aggregate_source_deadline
  identity_evidence_normalization_bounds_aggregate_message_count
  identity_evidence_catalog_reopens_numeric_message_order
  review_cases::retained_reviews_require_current_controller_and_exact_source_owners
  review_cases::qualification_cases::retained_teaching_and_measurement_use_exact_owner_inputs
  review_cases::qualification_cases::savepoint::unavailable_later_selector_commits_unknown_without_fresh_prefix
  review_cases::qualification_cases::savepoint::corrupt_later_selector_commits_contradict_without_fresh_prefix
  review_cases::qualification_cases::savepoint::native_member_mismatch_rolls_back_fresh_normalization_before_commit
  review_cases::qualification_cases::expiry::expiry_during_real_normalization_rolls_back_all_new_segments
  review_cases::qualification_cases::retained_containment_uses_verified_measurements
  review_cases::qualification_cases::retained_support_uses_explicit_axis_and_contact_limit
  aa9_sources::aa9_source_admission_retains_exact_receipts_and_current_authorization
  app_sources::app_2271d48_source_admission_retains_exact_signed_bytes_and_rechecks_current_authorization
  app_sources::app_source_admission_retains_exact_signed_bytes_and_rechecks_current_authorization
  reviewed_source_cases::reviewed_source_admission_preserves_role_ceiling_and_original_receipts
  reviewed_source_cases::retained_reviews_preserve_mixed_source_profiles_and_reject_changed_receipts
  reviewed_source_cases::reviewed_source_http_round_trips_exact_v2_and_rejects_implicit_upgrade
  verified_import_cases::verified_import_http_denies_model_before_polling_body
  verified_import_cases::verified_import_retains_outer_command_across_restart_and_version_collisions
  verified_import_cases::verified_import_http_round_trips_and_rejects_implicit_upgrades
  model_binding_is_exact_immutable_and_cold_retryable_without_claims
  model_binding_resolves_exact_admitted_model_provenance_without_effects
  model_binding_concurrent_exact_retry_ignores_restrictive_session_defaults
  model_binding_configured_service_cannot_mask_immutable_model_actor
  homewalk_import_keys_and_receipts_survive_reconnect_without_false_completion
  homewalk_import_http_denies_model_before_polling_body
  homewalk_import_resume_binds_sources_to_one_producer
  homewalk_import_permanent_keys_cannot_escape_through_purpose
  homewalk_import_reopens_exact_evidence_before_retaining_verification
  homewalk_unattributed_exact_retry_preserves_legacy_admission
  homewalk_import_http_returns_correlated_receipts_and_typed_version_failures
  homewalk_capabilities_are_scoped_durable_expiring_and_revocable
  homewalk_signed_sources_bind_current_grant_role_scope_and_exact_wire
  homewalk_revocation_serializes_before_concurrent_signed_append
  homewalk_expiry_during_append_rolls_back_all_effects
  homewalk_capture_and_human_review_have_distinct_signed_admission
  homewalk_ingest_assertions_require_exact_bridge_or_model_source
  world_profiles_persist_reopen_and_rebuild_without_duplicate_revisions
  atomic_diff::world_memory_diff_preserves_exact_cuts_and_readonly_state
  atomic_diff::world_memory_diff_keeps_one_snapshot_across_concurrent_projection
  atomic_diff::world_memory_diff_fails_wholly_and_preserves_historical_pointer_independence
  identity_hypothesis_exact_retry_survives_reconnect_and_projection_change
  local_candidate_batch_commits_event_and_outbox_once_and_replays_as_duplicate
  replay_fixed_set_collapses_missing_parents_and_hidden_sidecars
  batch_preserves_accepted_duplicate_rejected_and_quarantined_order
  identity_conflict_is_rejected_without_admission_or_outbox
  rls_blocks_tenant_site_and_purpose_escape
  outbox_failure_rolls_back_event_and_admission
  production_append_fails_closed_without_policy_authority
  local_candidate_is_append_once_and_rejects_rotation
  generated_grpc_client_appends_exact_golden_wire_to_postgresql_hub
  postgres_sync_replays_exact_operation_and_conflicts_on_digest
  postgres_sync_supersedes_concurrent_streams_before_effects
  postgres_sync_failure_rolls_back_event_receipt_and_cursor
  postgres_runtime_observations_are_append_only_and_forward_ordered
  postgres_runtime_replay_rejects_malformed_stored_canonical_body
  postgres_runtime_replay_rejects_tampered_stored_indexed_field
  postgres_runtime_goodbye_and_heartbeat_race_is_serialized
  postgres_runtime_direct_goodbye_inserts_serialize_before_close_check
  postgres_runtime_direct_inserts_require_heartbeat_first_and_contiguous_revision
  postgres_runtime_direct_insert_recorded_at_is_server_stamped
  postgres_runtime_writer_enforces_robot_boot_row_budget
  postgres_runtime_writer_enforces_robot_boot_byte_budget
  postgres_runtime_rejects_wildcard_purpose_rows
  postgres_runtime_rejects_concrete_rows_on_wildcard_sessions
  postgres_runtime_rejects_rows_with_mismatched_session_purpose
  postgres_inspector_rejects_runtime_body_column_and_digest_mismatch
  postgres_inspector_rejects_malformed_goodbye_before_offline_projection
  evidence_ticket_requires_exact_parent_and_replays_exact_issue
  evidence_ticket_rejects_current_scope_event_with_mismatched_descriptor
  evidence_upload_observation_and_durability_are_distinct_and_idempotent
  concurrent_exact_upload_observations_converge_on_one_row
  evidence_transfer_facts_are_bound_to_one_robot_boot_scope
  registration_is_idempotent_and_versions_activate_monotonically
  durable_local_evidence_reopens_after_service_reconnect_and_rejects_changed_bytes
  running_local_hub_reopens_exact_evidence_after_restart_and_rejects_changed_bytes
  running_local_hub_opens_presigned_evidence_without_disclosing_bearer
  postgres_registered_robot_is_visible_through_route
  postgres_sync_index_preserves_exact_head_and_unknowns
  generated_sync_client_replays_exact_batch_and_closes_cleanly
  edge_client_replays_pending_batch_after_lost_ack_without_duplicate_effect
  edge_client_applies_committed_pause_and_persists_ack
  legacy_sync_version_leaves_pause_pending_without_dispatch
  edge_client_transfers_exact_mcap_and_reconnects_without_duplicate_effect
  wildcard_sync_client_transfers_event_and_evidence_without_runtime_observation
  workload_certificate_rotation_preserves_edge_and_hub_sync_state
  model_proposal_ingest_atomically_appends_event_claim_and_exact_evidence
  out_of_domain_proposal_persists_quarantine_event_without_claim_or_belief
  proposal_rejects_evidence_object_outside_the_trusted_privacy_domain
  proposal_rejects_non_model_actor_without_durable_effect
  proposal_store_rejects_a_conflicting_caller_domain_policy
  proposal_rejects_a_missing_exact_evidence_reference
  proposal_receipt_reports_partial_event_completion_as_accepted
)
if (( $# > 0 )); then
  acceptance_tests=("$@")
else
  acceptance_tests=("${default_tests[@]}" "${current_identity_tests[@]}")
fi

# Stable metadata belongs only to this verified clean selector phase. Dirty
# development checkouts and explicit caller overrides retain their old behavior.
build_identity_state="$(mktemp "${TMPDIR:-/tmp}/engram-pg-build-identity.XXXXXX")"
python3 "$repo_root/tests/site-ledger/build_identity.py" prepare "$repo_root" "$build_identity_state"

test_index=0
for acceptance_test in "${acceptance_tests[@]}"; do
  test_target="$(test_target_for "$acceptance_test")" \
    || fail "unknown acceptance case: $acceptance_test"
  test_index=$((test_index + 1))
  database_name="engram_m1_004_${test_index}"
  docker exec "$container" createdb \
    --username postgres --owner postgres --template engram "$database_name"
  if [[ "$test_target" == "homewalk_current_consent" || "$test_target" == "homewalk_native_import" || "$test_target" == "homewalk_import_client_postgres" || "$test_target" == "inspector_native_world" ]]; then
    # Extend only this fresh test database's synthetic site, never the shared
    # template or the scope of any existing acceptance case.
    if [[ "$acceptance_test" != native_startup::source_import::image_teaching::personal::* ]]; then
      docker exec "$container" psql \
        --no-psqlrc --username postgres --dbname "$database_name" --set ON_ERROR_STOP=1 \
        --command "UPDATE engram.sites
          SET purpose_scope=ARRAY['consent-authority','fixture','second-purpose']
          WHERE site_id='01989abc-0000-7000-8000-000000000003';" >/dev/null
    fi
    export ENGRAM_CURRENT_CONSENT_ADMIN_URL="postgresql://postgres:postgres@127.0.0.1:${host_port}/${database_name}"
    export ENGRAM_CURRENT_CONSENT_OWNER_URL="postgresql://engram_consent_test:synthetic-receiver-only@127.0.0.1:${host_port}/${database_name}"
    export ENGRAM_CURRENT_CONSENT_IMPORT_URL="postgresql://engram_consent_import_test:synthetic-import-only@127.0.0.1:${host_port}/${database_name}"
  fi
  export ENGRAM_SITE_LEDGER_TEST_URL="postgresql://engram_hub_test:engram-hub-test@127.0.0.1:${host_port}/${database_name}"
  export ENGRAM_SITE_LEDGER_TEST_ADMIN_URL="postgresql://postgres:postgres@127.0.0.1:${host_port}/${database_name}"
  printf 'Running site-ledger acceptance case: %s\n' "$acceptance_test"
  expected_test_name="$acceptance_test"
  if [[ "$test_target" == "inspector_api" ]]; then
    expected_test_name="inspector::tests::$acceptance_test"
    test_command=(
      ./scripts/mise.sh exec -- cargo test -p engram-inspector-api
      "$expected_test_name" -- --exact --ignored --test-threads=1
    )
  elif [[ "$test_target" == "inspector_world" || "$test_target" == "inspector_native_world" ]]; then
    test_command=(
      ./scripts/mise.sh exec -- cargo test --locked -p engram-inspector-api --bin engram-http
      "$expected_test_name" -- --exact --ignored --test-threads=1
    )
  elif [[ "$test_target" == "identity_evidence_lib" ]]; then
    expected_test_name="homewalk::identities::evidence_tests::$acceptance_test"
    test_command=(
      ./scripts/mise.sh exec -- cargo test --locked -p engram-hub --lib
      "$expected_test_name" -- --exact --ignored --test-threads=1
    )
  elif [[ "$test_target" == "native_document_lib" ]]; then
    expected_test_name="evidence::native_documents_tests::$acceptance_test"
    test_command=(
      ./scripts/mise.sh exec -- cargo test --locked -p engram-hub --lib
      "$expected_test_name" -- --exact --ignored --test-threads=1
    )
  elif [[ "$test_target" == "identity_owner_lib" ]]; then
    expected_test_name="entities::transaction_tests::$acceptance_test"
    test_command=(
      ./scripts/mise.sh exec -- cargo test --locked -p engram-hub --lib
      "$expected_test_name" -- --exact --ignored --test-threads=1
    )
  elif [[ "$test_target" == "world_postgres" ]]; then
    test_command=(
      ./scripts/mise.sh exec -- cargo test --locked -p engram-projection-engine --test "$test_target"
      "$acceptance_test" -- --exact --ignored --test-threads=1
    )
  else
    test_command=(
      ./scripts/mise.sh exec -- cargo test -p engram-hub --test "$test_target"
      "$acceptance_test" -- --exact --ignored --test-threads=1
    )
  fi
  if [[ "$acceptance_test" == "$restart_selector" || "$acceptance_test" == "$image_restart_selector" || "$acceptance_test" == "$image_identity_restart_selector" || "$acceptance_test" == "$personal_restart_selector" || "$acceptance_test" == "$personal_b830_restart_selector" || "$acceptance_test" == "$personal_b830_history_restart_selector" || "$acceptance_test" == "$personal_bounded_restart_selector" || "$acceptance_test" == "$personal_bounded_history_restart_selector" || "$acceptance_test" == native_startup::memory::identity_correction::* ]]; then test_command+=(--show-output); fi
  if ! test_output="$(python3 "$repo_root/tests/site-ledger/build_identity.py" run \
    "$repo_root" "$build_identity_state" -- "${test_command[@]}" 2>&1)"; then
    printf '%s\n' "$test_output" >&2
    fail "acceptance case failed: $acceptance_test"
  fi
  printf '%s\n' "$test_output"
  [[ "$test_output" == *"test ${expected_test_name} ... ok"* ]] \
    || fail "Cargo did not execute the named acceptance case: $acceptance_test"
  [[ "$test_output" == *"test result: ok. 1 passed; 0 failed;"* ]] \
    || fail "Cargo did not report exactly one passing acceptance case: $acceptance_test"
  # The named case has finished; release only its owned clone before the next case.
  docker exec "$container" dropdb --username postgres --force "$database_name"
done
