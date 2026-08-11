use std::collections::BTreeMap;

use engram_core::claim::{
    AuthorityEpoch, AuthorityId, AuthorityReceipt, ClaimProvenance, ExactTimestamp, ModelId,
    ModelProvenance, Proposer, ProposerVersion, RecordedTime, ScopeId, Sha256Digest,
    StructuredValue,
};
use engram_core::claim_edge::{
    ClaimCycleFamily, ClaimEdgeError, ClaimEvidenceRelation, ClaimRelation, ClaimRelationKind,
    EdgeId, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey, EvidenceRelationKind,
    NewClaimEvidenceRelation, NewClaimRelation,
};
use engram_core::entity::{ActorId, ClaimId, EventId, ScopeValue, SiteId};
use prost_types::{value::Kind, Struct, Value};

#[test]
fn edge_identity_requires_uuid_v7() {
    assert_eq!(
        EdgeId::from_bytes(uuid_v7(1)).unwrap().into_bytes(),
        uuid_v7(1)
    );
    assert_eq!(
        EdgeId::from_bytes([0_u8; 16]),
        Err(ClaimEdgeError::InvalidUuidV7)
    );
}

#[test]
fn relation_kinds_have_exact_wire_names_symmetry_and_cycle_families() {
    let claim_kinds = [
        (
            ClaimRelationKind::Supports,
            "SUPPORTS",
            Some(ClaimCycleFamily::Support),
        ),
        (ClaimRelationKind::Contradicts, "CONTRADICTS", None),
        (
            ClaimRelationKind::Supersedes,
            "SUPERSEDES",
            Some(ClaimCycleFamily::Replacement),
        ),
        (
            ClaimRelationKind::Corrects,
            "CORRECTS",
            Some(ClaimCycleFamily::Replacement),
        ),
        (
            ClaimRelationKind::DerivedFrom,
            "DERIVED_FROM",
            Some(ClaimCycleFamily::Dependency),
        ),
        (
            ClaimRelationKind::DependsOn,
            "DEPENDS_ON",
            Some(ClaimCycleFamily::Dependency),
        ),
        (
            ClaimRelationKind::SamePropositionAs,
            "SAME_PROPOSITION_AS",
            None,
        ),
        (
            ClaimRelationKind::NarrowsScopeOf,
            "NARROWS_SCOPE_OF",
            Some(ClaimCycleFamily::Scope),
        ),
    ];
    for (kind, wire, family) in claim_kinds {
        assert_eq!(kind.as_str(), wire);
        assert_eq!(ClaimRelationKind::try_from(wire), Ok(kind));
        assert_eq!(kind.cycle_family(), family);
        assert_eq!(kind.requires_acyclic_graph(), family.is_some());
    }
    assert!(ClaimRelationKind::Contradicts.is_symmetric());
    assert!(ClaimRelationKind::SamePropositionAs.is_symmetric());
    assert!(!ClaimRelationKind::Supports.is_symmetric());
    assert_eq!(ClaimCycleFamily::Replacement.as_str(), "REPLACEMENT");
    assert_eq!(
        ClaimRelationKind::try_from("UNKNOWN"),
        Err(ClaimEdgeError::UnknownClaimRelationKind)
    );

    for (kind, wire) in [
        (EvidenceRelationKind::Supports, "SUPPORTS"),
        (EvidenceRelationKind::Contradicts, "CONTRADICTS"),
        (EvidenceRelationKind::DerivedFrom, "DERIVED_FROM"),
        (EvidenceRelationKind::DependsOn, "DEPENDS_ON"),
    ] {
        assert_eq!(kind.as_str(), wire);
        assert_eq!(EvidenceRelationKind::try_from(wire), Ok(kind));
    }
    assert_eq!(
        EvidenceRelationKind::try_from("UNKNOWN"),
        Err(ClaimEdgeError::UnknownEvidenceRelationKind)
    );
}

#[test]
fn event_evidence_key_accepts_only_admitted_reference_ordinals() {
    let event_id = EventId::from_bytes(uuid_v7(2)).unwrap();
    let first = EventEvidenceReferenceKey::new(event_id, 0).unwrap();
    let last = EventEvidenceReferenceKey::new(event_id, 255).unwrap();

    assert_eq!(first.event_id(), event_id);
    assert_eq!(first.reference_ordinal(), 0);
    assert_eq!(last.reference_ordinal(), 255);
    assert_eq!(
        EventEvidenceReferenceKey::new(event_id, 256),
        Err(ClaimEdgeError::EvidenceReferenceOrdinalOutOfRange)
    );
}

#[test]
fn claim_relations_preserve_direction_and_canonicalize_symmetric_endpoints() {
    let supersedes = NewClaimRelation::new(
        edge_id(1),
        claim_id(4),
        claim_id(3),
        ClaimRelationKind::Supersedes,
        provenance(),
        scope(),
        StructuredValue::empty(),
    )
    .unwrap();
    assert_eq!(supersedes.source_claim_id(), claim_id(4));
    assert_eq!(supersedes.target_claim_id(), claim_id(3));

    let canonical = NewClaimRelation::new(
        edge_id(1),
        claim_id(4),
        claim_id(3),
        ClaimRelationKind::Contradicts,
        provenance(),
        scope(),
        StructuredValue::empty(),
    )
    .unwrap();
    let already_ordered = NewClaimRelation::new(
        edge_id(1),
        claim_id(3),
        claim_id(4),
        ClaimRelationKind::Contradicts,
        provenance(),
        scope(),
        StructuredValue::empty(),
    )
    .unwrap();
    assert_eq!(canonical.source_claim_id(), claim_id(3));
    assert_eq!(canonical.target_claim_id(), claim_id(4));
    assert_eq!(canonical, already_ordered);
    assert_eq!(
        canonical.canonical_v1_bytes(),
        already_ordered.canonical_v1_bytes()
    );

    let same_proposition = NewClaimRelation::new(
        edge_id(2),
        claim_id(4),
        claim_id(3),
        ClaimRelationKind::SamePropositionAs,
        provenance(),
        scope(),
        StructuredValue::empty(),
    )
    .unwrap();
    assert_eq!(same_proposition.source_claim_id(), claim_id(3));
    assert_eq!(same_proposition.target_claim_id(), claim_id(4));

    assert_eq!(
        NewClaimRelation::new(
            edge_id(1),
            claim_id(3),
            claim_id(3),
            ClaimRelationKind::Supports,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        Err(ClaimEdgeError::SelfLoop)
    );
}

#[test]
fn claim_relation_record_time_is_recorder_owned_and_excluded_from_fingerprint() {
    let append_content = NewClaimRelation::new(
        edge_id(1),
        claim_id(4),
        claim_id(3),
        ClaimRelationKind::Corrects,
        provenance(),
        scope(),
        StructuredValue::empty(),
    )
    .unwrap();
    let fingerprint = append_content.append_fingerprint();
    let first_time = RecordedTime::new(timestamp(1_700_000_000, 123));
    let second_time = RecordedTime::new(timestamp(1_700_000_001, 456));
    let first = ClaimRelation::record(append_content.clone(), first_time);
    let second = ClaimRelation::record(append_content, second_time);

    assert_eq!(first.append_fingerprint(), fingerprint);
    assert_eq!(second.append_fingerprint(), fingerprint);
    assert_eq!(first.canonical_v1_bytes(), second.canonical_v1_bytes());
    assert_eq!(first.append_content(), second.append_content());
    assert_eq!(first.recorded_at(), first_time);
    assert_eq!(second.recorded_at(), second_time);
    assert_ne!(first.recorded_at(), second.recorded_at());
    assert_eq!(first.scope().tenant_id(), scope_id(7));
    assert_eq!(first.scope().site_id(), site_id(8));
    assert_eq!(first.scope().purpose().as_str(), "inventory-audit");
    assert_eq!(
        first.provenance().claim_provenance().source_event_id(),
        event_id(5)
    );
    assert_eq!(
        first.provenance().authority_receipt(),
        Some(AuthorityReceipt::new(
            authority_id(10),
            AuthorityEpoch::new(11)
        ))
    );
}

#[test]
fn claim_evidence_relations_retain_exact_event_reference_and_direction() {
    let evidence = EventEvidenceReferenceKey::new(event_id(12), 9).unwrap();
    let append_content = NewClaimEvidenceRelation::new(
        edge_id(1),
        claim_id(4),
        evidence,
        EvidenceRelationKind::Supports,
        provenance(),
        scope(),
        StructuredValue::empty(),
    );

    assert_eq!(append_content.edge_id(), edge_id(1));
    assert_eq!(append_content.claim_id(), claim_id(4));
    assert_eq!(append_content.evidence_reference(), evidence);
    assert_eq!(append_content.kind(), EvidenceRelationKind::Supports);
    assert_ne!(
        append_content.append_fingerprint(),
        NewClaimEvidenceRelation::new(
            edge_id(1),
            claim_id(4),
            EventEvidenceReferenceKey::new(event_id(12), 10).unwrap(),
            EvidenceRelationKind::Supports,
            provenance(),
            scope(),
            StructuredValue::empty(),
        )
        .append_fingerprint()
    );
    assert_ne!(
        append_content.append_fingerprint(),
        NewClaimEvidenceRelation::new(
            edge_id(1),
            claim_id(4),
            evidence,
            EvidenceRelationKind::Contradicts,
            provenance(),
            scope(),
            StructuredValue::empty(),
        )
        .append_fingerprint()
    );

    let recorded_at = RecordedTime::new(timestamp(1_700_000_000, 123));
    let recorded = ClaimEvidenceRelation::record(append_content.clone(), recorded_at);
    assert_eq!(recorded.append_content(), &append_content);
    assert_eq!(recorded.edge_id(), edge_id(1));
    assert_eq!(recorded.claim_id(), claim_id(4));
    assert_eq!(recorded.evidence_reference(), evidence);
    assert_eq!(recorded.kind(), EvidenceRelationKind::Supports);
    assert_eq!(recorded.provenance(), append_content.provenance());
    assert_eq!(recorded.scope(), append_content.scope());
    assert_eq!(recorded.metadata(), append_content.metadata());
    assert_eq!(recorded.recorded_at(), recorded_at);
    assert_eq!(
        recorded.canonical_v1_bytes(),
        append_content.canonical_v1_bytes()
    );
    assert_eq!(
        recorded.append_fingerprint(),
        append_content.append_fingerprint()
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn append_fingerprints_are_known_sha256_values_and_bind_every_common_field() {
    let baseline = relation(
        edge_id(1),
        claim_id(4),
        claim_id(3),
        ClaimRelationKind::Corrects,
        provenance(),
        scope(),
        StructuredValue::empty(),
    );
    assert_eq!(
        baseline.append_fingerprint().as_bytes(),
        &[
            40, 67, 160, 42, 32, 189, 7, 59, 190, 100, 104, 3, 209, 167, 157, 116, 184, 104, 220,
            147, 167, 233, 53, 89, 249, 49, 1, 217, 124, 204, 20, 159,
        ]
    );

    let changes = [
        relation(
            edge_id(2),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(5),
            claim_id(3),
            ClaimRelationKind::Corrects,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(2),
            ClaimRelationKind::Corrects,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Supersedes,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            edge_provenance(
                event_id(13),
                actor_id(6),
                Proposer::Service(version("lineage-v1")),
                Some(authority_receipt()),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            edge_provenance(
                event_id(5),
                actor_id(14),
                Proposer::Service(version("lineage-v1")),
                Some(authority_receipt()),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Human(version("lineage-v1")),
                Some(authority_receipt()),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Service(version("lineage-v2")),
                Some(authority_receipt()),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Service(version("lineage-v1")),
                None,
            ),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Service(version("lineage-v1")),
                Some(AuthorityReceipt::new(
                    authority_id(15),
                    AuthorityEpoch::new(11),
                )),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Service(version("lineage-v1")),
                Some(AuthorityReceipt::new(
                    authority_id(10),
                    AuthorityEpoch::new(12),
                )),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            provenance(),
            EdgeScope::new(scope_id(16), site_id(8), token("inventory-audit")),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            provenance(),
            EdgeScope::new(scope_id(7), site_id(17), token("inventory-audit")),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            provenance(),
            EdgeScope::new(scope_id(7), site_id(8), token("inventory-review")),
            StructuredValue::empty(),
        ),
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::Corrects,
            provenance(),
            scope(),
            metadata("reason", "operator correction"),
        ),
    ];
    for changed in changes {
        assert_ne!(changed.append_fingerprint(), baseline.append_fingerprint());
    }

    let evidence = NewClaimEvidenceRelation::new(
        edge_id(1),
        claim_id(4),
        EventEvidenceReferenceKey::new(event_id(12), 9).unwrap(),
        EvidenceRelationKind::Supports,
        provenance(),
        scope(),
        StructuredValue::empty(),
    );
    assert_eq!(
        evidence.append_fingerprint().as_bytes(),
        &[
            240, 245, 22, 104, 228, 41, 198, 130, 211, 241, 30, 103, 147, 13, 74, 249, 98, 135,
            172, 220, 206, 225, 47, 128, 215, 247, 28, 116, 15, 111, 181, 248,
        ]
    );
    assert_ne!(evidence.append_fingerprint(), baseline.append_fingerprint());
    assert_ne!(evidence.canonical_v1_bytes(), baseline.canonical_v1_bytes());
}

#[test]
fn model_provenance_receipt_fields_are_all_fingerprint_bound() {
    let candidate = |model_id_suffix, content, input, prompt| {
        relation(
            edge_id(1),
            claim_id(4),
            claim_id(3),
            ClaimRelationKind::DerivedFrom,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Model(ModelProvenance::new(
                    model_id(model_id_suffix),
                    version("lineage-model-v1"),
                    Sha256Digest::from_bytes([content; 32]),
                    Sha256Digest::from_bytes([input; 32]),
                    Sha256Digest::from_bytes([prompt; 32]),
                )),
                None,
            ),
            scope(),
            StructuredValue::empty(),
        )
    };
    let baseline = candidate(20, 0x11, 0x22, 0x33).append_fingerprint();
    for changed in [
        candidate(21, 0x11, 0x22, 0x33),
        candidate(20, 0x44, 0x22, 0x33),
        candidate(20, 0x11, 0x44, 0x33),
        candidate(20, 0x11, 0x22, 0x44),
    ] {
        assert_ne!(changed.append_fingerprint(), baseline);
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn evidence_fingerprint_binds_every_caller_owned_field() {
    let baseline = evidence_relation(
        edge_id(1),
        claim_id(4),
        event_id(12),
        9,
        EvidenceRelationKind::Supports,
        provenance(),
        scope(),
        StructuredValue::empty(),
    );
    let changes = [
        evidence_relation(
            edge_id(2),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(5),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(13),
            9,
            EvidenceRelationKind::Supports,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            10,
            EvidenceRelationKind::Supports,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Contradicts,
            provenance(),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            edge_provenance(
                event_id(13),
                actor_id(6),
                Proposer::Service(version("lineage-v1")),
                Some(authority_receipt()),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            edge_provenance(
                event_id(5),
                actor_id(14),
                Proposer::Service(version("lineage-v1")),
                Some(authority_receipt()),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Human(version("lineage-v1")),
                Some(authority_receipt()),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Service(version("lineage-v2")),
                Some(authority_receipt()),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Service(version("lineage-v1")),
                None,
            ),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Service(version("lineage-v1")),
                Some(AuthorityReceipt::new(
                    authority_id(15),
                    AuthorityEpoch::new(11),
                )),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Service(version("lineage-v1")),
                Some(AuthorityReceipt::new(
                    authority_id(10),
                    AuthorityEpoch::new(12),
                )),
            ),
            scope(),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            provenance(),
            EdgeScope::new(scope_id(16), site_id(8), token("inventory-audit")),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            provenance(),
            EdgeScope::new(scope_id(7), site_id(17), token("inventory-audit")),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            provenance(),
            EdgeScope::new(scope_id(7), site_id(8), token("inventory-review")),
            StructuredValue::empty(),
        ),
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::Supports,
            provenance(),
            scope(),
            metadata("reason", "sensor observation"),
        ),
    ];

    for changed in changes {
        assert_ne!(changed.append_fingerprint(), baseline.append_fingerprint());
    }
}

#[test]
fn evidence_model_provenance_fields_are_all_fingerprint_bound() {
    let candidate = |model_id_suffix, content, input, prompt| {
        evidence_relation(
            edge_id(1),
            claim_id(4),
            event_id(12),
            9,
            EvidenceRelationKind::DerivedFrom,
            edge_provenance(
                event_id(5),
                actor_id(6),
                Proposer::Model(ModelProvenance::new(
                    model_id(model_id_suffix),
                    version("lineage-model-v1"),
                    Sha256Digest::from_bytes([content; 32]),
                    Sha256Digest::from_bytes([input; 32]),
                    Sha256Digest::from_bytes([prompt; 32]),
                )),
                None,
            ),
            scope(),
            StructuredValue::empty(),
        )
    };
    let baseline = candidate(20, 0x11, 0x22, 0x33).append_fingerprint();
    for changed in [
        candidate(21, 0x11, 0x22, 0x33),
        candidate(20, 0x44, 0x22, 0x33),
        candidate(20, 0x11, 0x44, 0x33),
        candidate(20, 0x11, 0x22, 0x44),
    ] {
        assert_ne!(changed.append_fingerprint(), baseline);
    }
}

#[test]
fn debug_output_redacts_new_edge_ids_keys_scope_provenance_and_aggregates() {
    let evidence_key = EventEvidenceReferenceKey::new(event_id(204), 203).unwrap();
    let claim = relation(
        edge_id(201),
        claim_id(202),
        claim_id(200),
        ClaimRelationKind::Corrects,
        provenance(),
        scope(),
        metadata("secret-key", "secret-value"),
    );
    let evidence = NewClaimEvidenceRelation::new(
        edge_id(201),
        claim_id(202),
        evidence_key,
        EvidenceRelationKind::Supports,
        provenance(),
        scope(),
        metadata("secret-key", "secret-value"),
    );
    let recorded_claim = ClaimRelation::record(
        claim.clone(),
        RecordedTime::new(timestamp(1_799_999_999, 123)),
    );
    let recorded_evidence = ClaimEvidenceRelation::record(
        evidence.clone(),
        RecordedTime::new(timestamp(1_799_999_999, 123)),
    );

    for output in [
        format!("{:?}", edge_id(201)),
        format!("{evidence_key:?}"),
        format!("{:?}", scope()),
        format!("{:?}", provenance()),
        format!("{claim:?}"),
        format!("{recorded_claim:?}"),
        format!("{evidence:?}"),
        format!("{recorded_evidence:?}"),
    ] {
        assert!(output.contains("REDACTED"));
        for secret in [
            "inventory-audit",
            "lineage-v1",
            "secret-key",
            "secret-value",
            "1799999999",
            "200",
            "201",
            "202",
            "203",
            "204",
        ] {
            assert!(!output.contains(secret), "debug leaked {secret}: {output}");
        }
    }
}

fn provenance() -> EdgeProvenance {
    edge_provenance(
        event_id(5),
        actor_id(6),
        Proposer::Service(version("lineage-v1")),
        Some(authority_receipt()),
    )
}

fn edge_provenance(
    source_event_id: EventId,
    proposed_by_actor_id: ActorId,
    proposer: Proposer,
    authority_receipt: Option<AuthorityReceipt>,
) -> EdgeProvenance {
    EdgeProvenance::new(
        ClaimProvenance::new(source_event_id, proposed_by_actor_id, proposer),
        authority_receipt,
    )
}

fn authority_receipt() -> AuthorityReceipt {
    AuthorityReceipt::new(authority_id(10), AuthorityEpoch::new(11))
}

fn relation(
    edge_id: EdgeId,
    source_claim_id: ClaimId,
    target_claim_id: ClaimId,
    kind: ClaimRelationKind,
    provenance: EdgeProvenance,
    scope: EdgeScope,
    metadata: StructuredValue,
) -> NewClaimRelation {
    NewClaimRelation::new(
        edge_id,
        source_claim_id,
        target_claim_id,
        kind,
        provenance,
        scope,
        metadata,
    )
    .unwrap()
}

#[allow(clippy::too_many_arguments)]
fn evidence_relation(
    edge_id: EdgeId,
    claim_id: ClaimId,
    evidence_event_id: EventId,
    evidence_reference_ordinal: u32,
    kind: EvidenceRelationKind,
    provenance: EdgeProvenance,
    scope: EdgeScope,
    metadata: StructuredValue,
) -> NewClaimEvidenceRelation {
    NewClaimEvidenceRelation::new(
        edge_id,
        claim_id,
        EventEvidenceReferenceKey::new(evidence_event_id, evidence_reference_ordinal).unwrap(),
        kind,
        provenance,
        scope,
        metadata,
    )
}

fn scope() -> EdgeScope {
    EdgeScope::new(scope_id(7), site_id(8), token("inventory-audit"))
}

fn edge_id(suffix: u8) -> EdgeId {
    EdgeId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn claim_id(suffix: u8) -> ClaimId {
    ClaimId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn event_id(suffix: u8) -> EventId {
    EventId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn actor_id(suffix: u8) -> ActorId {
    ActorId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn authority_id(suffix: u8) -> AuthorityId {
    AuthorityId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn scope_id(suffix: u8) -> ScopeId {
    ScopeId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn site_id(suffix: u8) -> SiteId {
    SiteId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn token(value: &str) -> ScopeValue {
    ScopeValue::new(value).unwrap()
}

fn timestamp(seconds: i64, nanos: u32) -> ExactTimestamp {
    ExactTimestamp::new(seconds, nanos).unwrap()
}

fn version(value: &str) -> ProposerVersion {
    ProposerVersion::new(value).unwrap()
}

fn model_id(suffix: u8) -> ModelId {
    ModelId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn metadata(key: &str, value: &str) -> StructuredValue {
    StructuredValue::new(Struct {
        fields: BTreeMap::from([(
            key.to_owned(),
            Value {
                kind: Some(Kind::StringValue(value.to_owned())),
            },
        )]),
    })
    .unwrap()
}

const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}
