//! Connection-free contract checks for the isolated `PostgreSQL` rebuild adapter.
//!
//! Runtime acceptance still requires the disposable `PostgreSQL` integration
//! harness. These checks keep the review-critical read-only SQL shape visible
//! while that attended gate is unavailable.

const SOURCE: &str = include_str!("../src/rebuild_postgres.rs");

#[test]
fn rebuild_uses_one_scoped_serializable_read_only_deferrable_snapshot() {
    for required in [
        "IsolationLevel::Serializable",
        ".read_only(true)",
        ".deferrable(true)",
        "scope_claim_transaction",
    ] {
        assert!(SOURCE.contains(required), "missing {required}");
    }

    let scope = SOURCE
        .find("scope_claim_transaction")
        .expect("authenticated scope installation");
    let head_read = SOURCE
        .find("load_revision_heads")
        .expect("immutable history-head load");
    assert!(scope < head_read, "scope must precede every rebuild read");
}

#[test]
fn rebuild_selects_collision_safe_immutable_heads_for_both_points() {
    for required in [
        "engram.belief_history",
        "belief_contract_version = 1",
        "recorded_at_seconds",
        "recorded_at_nanos",
        "projection_revision DESC",
        "stable_belief_key_sha256",
        "stable_belief_key_bytes",
        "subject_entity_id",
        "scope_valid_from_seconds",
        "visibility_groups",
        "privacy_class",
        "projection_profile",
        "projection_artifact_name",
        "projection_artifact_sha256",
        "adjudicator_artifact_name",
        "adjudicator_artifact_sha256",
        "replay_input_claim_count",
        "replay_input_edge_count",
        "replay_input_validator_count",
        "ORDER BY stable_belief_key_sha256, stable_belief_key_bytes",
        "RebuildPoint::Current",
        "RebuildPoint::RecordedThrough",
    ] {
        assert!(SOURCE.contains(required), "missing {required}");
    }
}

#[test]
fn rebuild_uses_typed_membership_and_native_sources_not_json() {
    for required in [
        "engram.belief_history_replay_claims",
        "engram.belief_history_replay_claim_edges",
        "engram.belief_history_replay_validators",
        "engram.claims",
        "engram.claim_edges",
        "engram.entities",
        "engram.events",
        "engram.event_admission_records",
        "engram.actors",
        "engram.event_mcap_evidence_references",
        "canonical_claim_from_row",
        "canonical_v1_lineage_from_row",
        "project_owned_by",
    ] {
        assert!(SOURCE.contains(required), "missing {required}");
    }

    assert!(!SOURCE.contains("replay_input_manifest"));
    assert!(!SOURCE.contains("serde_json"));
}

#[test]
fn current_verification_compares_exact_materialized_pointer_and_output() {
    for required in [
        "engram.beliefs_current",
        "latest_belief_history_id",
        "projection_revision",
        "projection_output_sha256",
        "canonical_v1_bytes",
        "CurrentProjection::new",
    ] {
        assert!(SOURCE.contains(required), "missing {required}");
    }
}

#[test]
fn adapter_is_write_free_and_delegates_first_divergence_and_signing() {
    for forbidden in [
        "INSERT INTO engram.",
        "UPDATE engram.",
        "DELETE FROM engram.",
        "TRUNCATE engram.",
    ] {
        assert!(!SOURCE.contains(forbidden), "forbidden write: {forbidden}");
    }

    for required in [
        "pub async fn rebuild_beliefs",
        "LoadedRebuildState::new",
        "ImmutableRevision::new",
        "rebuild_and_sign",
    ] {
        assert!(SOURCE.contains(required), "missing {required}");
    }
}

#[test]
fn safe_head_corruption_is_delegated_to_the_signed_divergence_seam() {
    for required in [
        "preflight_mismatch",
        "is_reportable_stored_failure",
        "ImmutableRevision::stored_mismatch",
    ] {
        assert!(SOURCE.contains(required), "missing {required}");
    }
}
