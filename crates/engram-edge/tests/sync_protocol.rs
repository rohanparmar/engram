use engram_core::proto::{
    sync_message, ArtifactVersion, BackpressureDirective, Compression, EdgeRuntimeArtifactStatus,
    EdgeRuntimeBacklog, EdgeRuntimeDeclaredArtifact, EdgeRuntimeDegradedMode,
    EdgeRuntimeDegradedReason, EdgeRuntimeDegradedReasonCode, EdgeRuntimeDegradedSnapshot,
    EdgeRuntimeDisk, EdgeRuntimeDurableCapturePosture, EdgeRuntimeMemoryReadPosture,
    EdgeRuntimeObservation, EdgeRuntimeObservationStatus, EdgeRuntimeOperationalEnvelope,
    EdgeRuntimeProtectedActionPosture, EdgeRuntimeVerificationPosture, EngramErrorCode,
    ErrorDetail, EventAppendReasonCode, EventAppendStatus, EventEnvelope, EvidenceDurabilityAck,
    EvidenceKind, EvidenceManifestAck, EvidenceManifestEntry, EvidenceManifestResult,
    EvidenceManifestStatus, EvidenceUploadTicket, HubDurabilityAuthority, HubDurabilityReceipt,
    PrivacyClass, ProtocolVersion, RetentionClass, SyncBackpressure, SyncCursor,
    SyncDirectiveStatus, SyncError, SyncEventAck, SyncEventResult, SyncGoodbye, SyncHelloAck,
    SyncLane, SyncMessage, SyncSession,
};
use engram_core::sync::{operation_digest, ordered_event_batch_hash};
use engram_edge::sync::protocol::{
    build_event_batch, build_evidence_manifest, build_evidence_upload_complete,
    build_goodbye_with_observation, build_heartbeat_with_runtime_observation, build_hello,
    build_hello_with_artifact_versions, validate_event_ack,
    validate_event_ack_with_durable_sequences, validate_evidence_durability_ack,
    validate_evidence_manifest_ack, validate_evidence_upload_ticket, validate_goodbye,
    validate_hello_ack, BackpressureController, LocalEventResultStatus, LocalEventWire,
    LocalEvidenceManifestDisposition, LocalSyncScope, ProtocolError, ValidatedHelloAck,
};
use prost::Message;
use prost_types::Timestamp;
use sha2::{Digest as _, Sha256};
use std::time::{Duration, UNIX_EPOCH};
use uuid::Uuid;

fn v7(seed: u8) -> [u8; 16] {
    let mut value = [seed; 16];
    value[6] = 0x70 | (seed & 0x0f);
    value[8] = 0x80 | (seed & 0x3f);
    value
}

fn scope() -> LocalSyncScope {
    LocalSyncScope::try_new(v7(1), v7(2), v7(3), v7(4)).expect("UUIDv7 local Scope")
}

fn cursor(scope: &LocalSyncScope, seed: u8) -> SyncCursor {
    SyncCursor {
        opaque_token: vec![seed; 32],
        durably_resolved_through_source_sequence: None,
        tenant_id: scope.tenant_id().to_vec(),
        site_id: scope.site_id().to_vec(),
        robot_id: scope.robot_id().to_vec(),
        robot_boot_id: scope.robot_boot_id().to_vec(),
        checkpoint_receipt_id: v7(seed).to_vec(),
    }
}

fn hub_message(
    message_id: [u8; 16],
    trace_id: [u8; 16],
    session_id: [u8; 16],
    in_reply_to: [u8; 16],
    body: sync_message::Body,
) -> SyncMessage {
    let (field, wire) = match &body {
        sync_message::Body::HelloAck(body) => (4, body.encode_to_vec()),
        sync_message::Body::EventAck(body) => (6, body.encode_to_vec()),
        sync_message::Body::EvidenceUploadTicket(body) => (8, body.encode_to_vec()),
        sync_message::Body::Backpressure(body) => (17, body.encode_to_vec()),
        sync_message::Body::Error(body) => (18, body.encode_to_vec()),
        sync_message::Body::Goodbye(body) => (19, body.encode_to_vec()),
        sync_message::Body::EvidenceManifestAck(body) => (20, body.encode_to_vec()),
        sync_message::Body::EvidenceDurabilityAck(body) => (22, body.encode_to_vec()),
        other => panic!("unsupported test body: {other:?}"),
    };
    SyncMessage {
        message_id: message_id.to_vec(),
        trace_id: trace_id.to_vec(),
        session_id: session_id.to_vec(),
        in_reply_to_message_id: in_reply_to.to_vec(),
        operation_digest: operation_digest(field, &wire).to_vec(),
        body: Some(body),
    }
}

fn evidence_entry(seed: u8) -> EvidenceManifestEntry {
    EvidenceManifestEntry {
        evidence_id: v7(seed).to_vec(),
        site_id: scope().site_id().to_vec(),
        kind: EvidenceKind::Mcap as i32,
        mime_type: "application/mcap".to_owned(),
        byte_size: 857,
        sha256: vec![seed; 32],
        created_at: Some(Timestamp {
            seconds: 1_700_000_000,
            nanos: 123,
        }),
        encrypted: false,
        key_reference: Vec::new(),
        retention_class: RetentionClass::AuditRequired as i32,
        privacy_class: PrivacyClass::SensitivePersonal as i32,
        source_actor_id: v7(seed.wrapping_add(1)).to_vec(),
    }
}

fn negotiated(session_id: [u8; 16], cursor: &SyncCursor) -> ValidatedHelloAck {
    let scope = scope();
    let offered = vec!["1.0.0-draft.1".to_owned()];
    let request = build_hello(&scope, &offered, Some(cursor.clone()), v7(240), v7(241)).unwrap();
    let response = hub_message(
        v7(242),
        v7(241),
        session_id,
        v7(240),
        sync_message::Body::HelloAck(SyncHelloAck {
            maximum_event_batch_size: 64,
            maximum_evidence_batch_bytes: 64 * 1_024 * 1_024,
            selected_version: Some(ProtocolVersion {
                canonical_semver: "1.0.0-draft.1".to_owned(),
            }),
            resume_cursor: Some(cursor.clone()),
            session: Some(SyncSession {
                session_id: session_id.to_vec(),
                session_epoch: 1,
                tenant_id: scope.tenant_id().to_vec(),
                site_id: scope.site_id().to_vec(),
                robot_id: scope.robot_id().to_vec(),
                robot_boot_id: scope.robot_boot_id().to_vec(),
            }),
            ..SyncHelloAck::default()
        }),
    );
    validate_hello_ack(&scope, &offered, Some(cursor), false, &request, &response).unwrap()
}

#[allow(clippy::too_many_arguments)]
fn backpressure_message(
    message_id: [u8; 16],
    trace_id: [u8; 16],
    session_id: [u8; 16],
    directive_id: [u8; 16],
    revision: u64,
    directive: BackpressureDirective,
    lane: SyncLane,
    recommended_batch_size: u32,
    expires_at_seconds: i64,
    supersedes: Option<[u8; 16]>,
) -> SyncMessage {
    let mut message = hub_message(
        message_id,
        trace_id,
        session_id,
        v7(1),
        sync_message::Body::Backpressure(SyncBackpressure {
            directive: directive as i32,
            recommended_batch_size,
            safe_reason: "bounded local backpressure".to_owned(),
            directive_id: directive_id.to_vec(),
            revision,
            lane: lane as i32,
            expires_at: Some(Timestamp {
                seconds: expires_at_seconds,
                nanos: 0,
            }),
            supersedes_directive_id: supersedes.map_or_else(Vec::new, |value| value.to_vec()),
            ..SyncBackpressure::default()
        }),
    );
    message.in_reply_to_message_id.clear();
    message
}

fn event(seed: u8) -> LocalEventWire {
    let event_id = v7(seed);
    LocalEventWire {
        event_id,
        exact_wire: EventEnvelope {
            event_id: event_id.to_vec(),
            source_sequence: Some(u64::from(seed)),
            ..EventEnvelope::default()
        }
        .encode_to_vec(),
    }
}

fn runtime_observation() -> EdgeRuntimeObservation {
    EdgeRuntimeObservation {
        event_backlog: Some(EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::Reported as i32,
            unresolved_count: 2,
            unresolved_bytes: 17,
        }),
        evidence_backlog: Some(EdgeRuntimeBacklog {
            status: EdgeRuntimeObservationStatus::Unknown as i32,
            unresolved_count: 0,
            unresolved_bytes: 0,
        }),
        disk: Some(EdgeRuntimeDisk {
            status: EdgeRuntimeObservationStatus::NotReported as i32,
            available_disk_bytes: None,
        }),
        degraded: Some(EdgeRuntimeDegradedSnapshot {
            mode: EdgeRuntimeDegradedMode::OfflineReady as i32,
            generation: 3,
            reasons: vec![EdgeRuntimeDegradedReason {
                code: EdgeRuntimeDegradedReasonCode::HubDisconnected as i32,
                minimum_mode: EdgeRuntimeDegradedMode::OfflineReady as i32,
                guidance:
                    "Restore the authenticated Hub path; do not infer permission from reconnect."
                        .to_owned(),
                recovery_condition: "RESTORE_AUTHENTICATED_HUB".to_owned(),
            }],
            envelope: Some(EdgeRuntimeOperationalEnvelope {
                durable_capture: EdgeRuntimeDurableCapturePosture::NoAdditionalRestriction as i32,
                memory_reads: EdgeRuntimeMemoryReadPosture::NoAdditionalRestriction as i32,
                verification: EdgeRuntimeVerificationPosture::NotConfigured as i32,
                protected_actions: EdgeRuntimeProtectedActionPosture::NotConfigured as i32,
            }),
        }),
        declared_artifacts: vec![EdgeRuntimeDeclaredArtifact {
            artifact: Some(ArtifactVersion {
                name: "model/alpha".to_owned(),
                version: "1.0.0".to_owned(),
                content_hash: vec![0x41; 32],
            }),
            status: EdgeRuntimeArtifactStatus::DeclaredAssertion as i32,
        }],
    }
}

#[test]
fn local_scope_requires_uuidv7_and_redacts_all_identity_bytes() {
    assert_eq!(
        LocalSyncScope::try_new([0; 16], v7(2), v7(3), v7(4)),
        Err(ProtocolError::InvalidScope)
    );

    let scope = scope();
    let diagnostic = format!("{scope:?}");
    assert!(diagnostic.contains("<redacted>"));
    assert!(!diagnostic.contains("1, 1"));
    assert_eq!(scope.robot_boot_id(), v7(4));
}

#[test]
fn hello_negotiates_one_exact_local_scope_and_presence_aware_cursor() {
    let scope = scope();
    let message_id = v7(10);
    let trace_id = v7(11);
    let offered = vec!["1.0.0-draft.1".to_owned()];
    let local_artifacts = vec![ArtifactVersion {
        name: "schema/event-envelope".to_owned(),
        version: "1.0.0-draft.0".to_owned(),
        content_hash: vec![0x41; 32],
    }];
    let resume = cursor(&scope, 12);
    let hello = build_hello_with_artifact_versions(
        &scope,
        &offered,
        &local_artifacts,
        Some(resume.clone()),
        message_id,
        trace_id,
    )
    .expect("valid local Hello");
    let Some(sync_message::Body::Hello(body)) = hello.body.as_ref() else {
        panic!("Hello body")
    };
    assert_eq!(body.robot_manifest.as_ref().unwrap().robot_id, v7(3));
    assert_eq!(body.robot_boot_id, v7(4));
    assert_eq!(body.resume_cursor.as_ref(), Some(&resume));
    assert_eq!(body.local_artifact_versions, local_artifacts);
    assert_eq!(
        body.protocol_versions,
        vec![ProtocolVersion {
            canonical_semver: "1.0.0-draft.1".to_owned()
        }]
    );

    let session_id = v7(13);
    let ack = SyncHelloAck {
        site_artifact_versions: vec![ArtifactVersion {
            name: "schema/event-envelope".to_owned(),
            version: "1.0.0-draft.1".to_owned(),
            content_hash: vec![0x42; 32],
        }],
        maximum_event_batch_size: 32,
        maximum_evidence_batch_bytes: 0,
        selected_version: Some(ProtocolVersion {
            canonical_semver: "1.0.0-draft.1".to_owned(),
        }),
        resume_cursor: Some(resume.clone()),
        session: Some(SyncSession {
            session_id: session_id.to_vec(),
            session_epoch: 7,
            tenant_id: scope.tenant_id().to_vec(),
            site_id: scope.site_id().to_vec(),
            robot_id: scope.robot_id().to_vec(),
            robot_boot_id: scope.robot_boot_id().to_vec(),
        }),
        ..SyncHelloAck::default()
    };
    let response = hub_message(
        v7(14),
        trace_id,
        session_id,
        message_id,
        sync_message::Body::HelloAck(ack),
    );

    let validated = validate_hello_ack(&scope, &offered, Some(&resume), false, &hello, &response)
        .expect("local HelloAck validates");
    assert_eq!(validated.session_id(), session_id);
    assert_eq!(validated.session_epoch(), 7);
    assert_eq!(validated.selected_version(), "1.0.0-draft.1");
    assert_eq!(validated.cursor(), &resume);
    assert_eq!(validated.maximum_event_batch_size(), 32);
    assert_eq!(
        validated.artifact_update_hints(),
        [ArtifactVersion {
            name: "schema/event-envelope".to_owned(),
            version: "1.0.0-draft.1".to_owned(),
            content_hash: vec![0x42; 32],
        }]
    );
}

#[test]
fn hello_ack_rejects_same_major_version_not_supported_by_this_build() {
    let scope = scope();
    let offered = vec!["1.999.0".to_owned()];
    let message_id = v7(40);
    let trace_id = v7(41);
    let session_id = v7(42);
    let resume = cursor(&scope, 43);
    let hello = build_hello(&scope, &offered, Some(resume.clone()), message_id, trace_id).unwrap();
    let response = hub_message(
        v7(44),
        trace_id,
        session_id,
        message_id,
        sync_message::Body::HelloAck(SyncHelloAck {
            maximum_event_batch_size: 64,
            selected_version: Some(ProtocolVersion {
                canonical_semver: "1.999.0".to_owned(),
            }),
            resume_cursor: Some(resume),
            session: Some(SyncSession {
                session_id: session_id.to_vec(),
                session_epoch: 1,
                tenant_id: scope.tenant_id().to_vec(),
                site_id: scope.site_id().to_vec(),
                robot_id: scope.robot_id().to_vec(),
                robot_boot_id: scope.robot_boot_id().to_vec(),
            }),
            ..SyncHelloAck::default()
        }),
    );

    assert_eq!(
        validate_hello_ack(&scope, &offered, None, false, &hello, &response),
        Err(ProtocolError::InvalidProtocolVersion)
    );
}

#[test]
fn hello_canonicalizes_an_unordered_site_artifact_snapshot() {
    let scope = scope();
    let offered = vec!["1.0.0-draft.1".to_owned()];
    let message_id = v7(15);
    let trace_id = v7(16);
    let session_id = v7(17);
    let resume = cursor(&scope, 18);
    let hello = build_hello(&scope, &offered, Some(resume.clone()), message_id, trace_id).unwrap();
    let response = hub_message(
        v7(19),
        trace_id,
        session_id,
        message_id,
        sync_message::Body::HelloAck(SyncHelloAck {
            site_artifact_versions: vec![
                ArtifactVersion {
                    name: "schema/zeta".to_owned(),
                    version: "1".to_owned(),
                    content_hash: vec![0x17; 32],
                },
                ArtifactVersion {
                    name: "model/alpha".to_owned(),
                    version: "1".to_owned(),
                    content_hash: vec![0x18; 32],
                },
            ],
            maximum_event_batch_size: 32,
            selected_version: Some(ProtocolVersion {
                canonical_semver: "1.0.0-draft.1".to_owned(),
            }),
            resume_cursor: Some(resume.clone()),
            session: Some(SyncSession {
                session_id: session_id.to_vec(),
                session_epoch: 1,
                tenant_id: scope.tenant_id().to_vec(),
                site_id: scope.site_id().to_vec(),
                robot_id: scope.robot_id().to_vec(),
                robot_boot_id: scope.robot_boot_id().to_vec(),
            }),
            ..SyncHelloAck::default()
        }),
    );

    let validated =
        validate_hello_ack(&scope, &offered, Some(&resume), false, &hello, &response).unwrap();
    assert_eq!(
        validated
            .artifact_update_hints()
            .iter()
            .map(|artifact| artifact.name.as_str())
            .collect::<Vec<_>>(),
        ["model/alpha", "schema/zeta"]
    );
}

#[test]
fn hello_ack_rejects_malformed_site_artifact_mapping() {
    let scope = scope();
    let offered = vec!["1.0.0-draft.1".to_owned()];
    let message_id = v7(65);
    let trace_id = v7(66);
    let session_id = v7(67);
    let resume = cursor(&scope, 68);
    let hello = build_hello(&scope, &offered, Some(resume.clone()), message_id, trace_id).unwrap();
    let response = hub_message(
        v7(69),
        trace_id,
        session_id,
        message_id,
        sync_message::Body::HelloAck(SyncHelloAck {
            site_artifact_versions: vec![ArtifactVersion {
                name: "model/alpha".to_owned(),
                version: "1".to_owned(),
                content_hash: vec![0x51; 33],
            }],
            maximum_event_batch_size: 32,
            selected_version: Some(ProtocolVersion {
                canonical_semver: "1.0.0-draft.1".to_owned(),
            }),
            resume_cursor: Some(resume.clone()),
            session: Some(SyncSession {
                session_id: session_id.to_vec(),
                session_epoch: 1,
                tenant_id: scope.tenant_id().to_vec(),
                site_id: scope.site_id().to_vec(),
                robot_id: scope.robot_id().to_vec(),
                robot_boot_id: scope.robot_boot_id().to_vec(),
            }),
            ..SyncHelloAck::default()
        }),
    );

    assert_eq!(
        validate_hello_ack(&scope, &offered, Some(&resume), false, &hello, &response),
        Err(ProtocolError::InvalidAcknowledgement)
    );
}

#[test]
fn hello_rejects_cross_scope_cursor_and_oversized_evidence_capacity() {
    let scope = scope();
    let message_id = v7(20);
    let trace_id = v7(21);
    let offered = vec!["1.0.0-draft.1".to_owned()];
    let hello = build_hello(&scope, &offered, None, message_id, trace_id).unwrap();
    let session_id = v7(22);
    let mut wrong_cursor = cursor(&scope, 23);
    wrong_cursor.site_id = v7(24).to_vec();
    let ack = SyncHelloAck {
        maximum_event_batch_size: 64,
        maximum_evidence_batch_bytes: 64 * 1_024 * 1_024 + 1,
        selected_version: Some(ProtocolVersion {
            canonical_semver: "1.0.0-draft.1".to_owned(),
        }),
        resume_cursor: Some(wrong_cursor),
        session: Some(SyncSession {
            session_id: session_id.to_vec(),
            session_epoch: 1,
            tenant_id: scope.tenant_id().to_vec(),
            site_id: scope.site_id().to_vec(),
            robot_id: scope.robot_id().to_vec(),
            robot_boot_id: scope.robot_boot_id().to_vec(),
        }),
        ..SyncHelloAck::default()
    };
    let response = hub_message(
        v7(25),
        trace_id,
        session_id,
        message_id,
        sync_message::Body::HelloAck(ack),
    );

    assert_eq!(
        validate_hello_ack(&scope, &offered, None, false, &hello, &response),
        Err(ProtocolError::UnsupportedLocalEffect)
    );
}

#[test]
fn pending_replay_accepts_a_newer_hub_cursor_without_advancing_local_state() {
    let scope = scope();
    let offered = vec!["1.0.0-draft.1".to_owned()];
    let prior = cursor(&scope, 26);
    let hello = build_hello(&scope, &offered, Some(prior.clone()), v7(27), v7(28)).unwrap();
    let session_id = v7(29);
    let mut current = cursor(&scope, 30);
    current.durably_resolved_through_source_sequence = Some(0);
    let response = hub_message(
        v7(31),
        v7(28),
        session_id,
        v7(27),
        sync_message::Body::HelloAck(SyncHelloAck {
            maximum_event_batch_size: 64,
            selected_version: Some(ProtocolVersion {
                canonical_semver: "1.0.0-draft.1".to_owned(),
            }),
            resume_cursor: Some(current.clone()),
            session: Some(SyncSession {
                session_id: session_id.to_vec(),
                session_epoch: 2,
                tenant_id: scope.tenant_id().to_vec(),
                site_id: scope.site_id().to_vec(),
                robot_id: scope.robot_id().to_vec(),
                robot_boot_id: scope.robot_boot_id().to_vec(),
            }),
            ..SyncHelloAck::default()
        }),
    );

    assert_eq!(
        validate_hello_ack(&scope, &offered, Some(&prior), false, &hello, &response),
        Err(ProtocolError::InvalidCursor)
    );
    assert_eq!(
        validate_hello_ack(&scope, &offered, Some(&prior), true, &hello, &response)
            .unwrap()
            .cursor(),
        &current
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one protocol lifecycle case keeps its origin and ticket-path adversaries beside the accepted message"
)]
fn one_local_mcap_manifest_ticket_completion_and_durability_ack_are_exactly_bound() {
    let scope = scope();
    let session_id = v7(60);
    let session = negotiated(session_id, &cursor(&scope, 61));
    let entry = evidence_entry(62);
    let prepared = build_evidence_manifest(&scope, &session, entry.clone(), v7(63), v7(64), v7(65))
        .expect("one unencrypted MCAP manifest is valid");
    let mut mislabeled = entry.clone();
    mislabeled.mime_type = "application/octet-stream".to_owned();
    assert_eq!(
        build_evidence_manifest(&scope, &session, mislabeled, v7(73), v7(74), v7(75),),
        Err(ProtocolError::InvalidEvidence),
    );
    let manifest_ack = hub_message(
        v7(66),
        v7(64),
        session_id,
        v7(63),
        sync_message::Body::EvidenceManifestAck(EvidenceManifestAck {
            manifest_id: prepared.manifest_id().to_vec(),
            manifest_hash: prepared.manifest_hash().to_vec(),
            results: vec![EvidenceManifestResult {
                evidence_id: entry.evidence_id.clone(),
                evidence_sha256: entry.sha256.clone(),
                status: EvidenceManifestStatus::UploadRequired as i32,
                error: None,
                durability_receipt: None,
            }],
        }),
    );
    assert_eq!(
        validate_evidence_manifest_ack(&prepared.message, &manifest_ack).unwrap(),
        LocalEvidenceManifestDisposition::UploadRequired
    );

    let now = UNIX_EPOCH + Duration::new(1_700_000_100, 0);
    let ticket_message = hub_message(
        v7(67),
        v7(64),
        session_id,
        v7(63),
        sync_message::Body::EvidenceUploadTicket(EvidenceUploadTicket {
            evidence_id: entry.evidence_id.clone(),
            upload_uri: format!(
                "http://127.0.0.1:8081/v1/sync/evidence-uploads/{}",
                Uuid::from_bytes(v7(68))
            ),
            expires_at: Some(Timestamp {
                seconds: 1_700_000_200,
                nanos: 0,
            }),
            maximum_bytes: entry.byte_size,
            required_headers: vec!["x-engram-evidence-upload-capability".to_owned()],
            ticket_id: v7(68).to_vec(),
            evidence_sha256: entry.sha256.clone(),
            evidence_byte_size: entry.byte_size,
            method: "PUT".to_owned(),
            issued_at: Some(Timestamp {
                seconds: 1_700_000_000,
                nanos: 0,
            }),
        }),
    );
    let ticket = validate_evidence_upload_ticket(
        &prepared.message,
        &ticket_message,
        prepared.entry(),
        "http://127.0.0.1:8081",
        now,
    )
    .expect("origin-bound numeric-loopback PUT ticket is valid");
    assert_eq!(ticket.ticket_id(), v7(68));
    let valid_ticket_body = match ticket_message.body.as_ref().unwrap() {
        sync_message::Body::EvidenceUploadTicket(ticket) => ticket.clone(),
        _ => unreachable!("fixture contains an upload ticket"),
    };
    for invalid_uri in [
        format!(
            "http://127.0.0.1:8082/v1/sync/evidence-uploads/{}",
            Uuid::from_bytes(v7(68))
        ),
        "http://127.0.0.1:8081/v1/sync/evidence-uploads/wrong-ticket".to_owned(),
    ] {
        let mut invalid_ticket = valid_ticket_body.clone();
        invalid_ticket.upload_uri = invalid_uri;
        let invalid_message = hub_message(
            v7(67),
            v7(64),
            session_id,
            v7(63),
            sync_message::Body::EvidenceUploadTicket(invalid_ticket),
        );
        assert_eq!(
            validate_evidence_upload_ticket(
                &prepared.message,
                &invalid_message,
                prepared.entry(),
                "http://127.0.0.1:8081",
                now,
            ),
            Err(ProtocolError::InvalidEvidence),
        );
    }
    let upload_complete =
        build_evidence_upload_complete(&session, &ticket, &hex(&entry.sha256), v7(69), v7(70))
            .expect("bounded lowercase digest object version is valid");
    let durability = hub_message(
        v7(71),
        v7(70),
        session_id,
        v7(69),
        sync_message::Body::EvidenceDurabilityAck(EvidenceDurabilityAck {
            ticket_id: v7(68).to_vec(),
            evidence_id: entry.evidence_id.clone(),
            evidence_sha256: entry.sha256.clone(),
            durable_bytes: entry.byte_size,
            durability_receipt: Some(HubDurabilityReceipt {
                receipt_id: v7(72).to_vec(),
                operation_id: v7(68).to_vec(),
                object_digest: entry.sha256.clone(),
                durable_object_ids: vec![entry.evidence_id.clone()],
                session_id: session_id.to_vec(),
                authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
                ..HubDurabilityReceipt::default()
            }),
        }),
    );
    let receipt = validate_evidence_durability_ack(&upload_complete, &durability)
        .expect("local-only exact Evidence receipt validates");
    assert_eq!(receipt.receipt_id(), v7(72));
    assert_eq!(receipt.original_session_id(), session_id);

    let debug = format!("{ticket:?}");
    assert!(!debug.contains("127.0.0.1"));
    assert!(!debug.contains("/v1/sync/evidence/ticket"));
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    bytes.iter().fold(String::new(), |mut output, byte| {
        write!(&mut output, "{byte:02x}").expect("writing to a String cannot fail");
        output
    })
}

#[test]
fn event_ack_validates_order_and_local_receipts_from_an_original_session() {
    let scope = scope();
    let session_id = v7(30);
    let cursor = cursor(&scope, 31);
    let negotiated = negotiated(session_id, &cursor);
    let events = vec![event(32), event(33)];
    let batch_id = v7(34);
    let request = build_event_batch(
        &scope,
        &negotiated,
        cursor.clone(),
        v7(35),
        v7(36),
        batch_id,
        &events,
    )
    .expect("bounded Event batch")
    .message;
    let batch_hash = ordered_event_batch_hash(
        &events
            .iter()
            .map(|event| event.exact_wire.as_slice())
            .collect::<Vec<_>>(),
    );
    let original_session_id = v7(37);
    let results = events
        .iter()
        .enumerate()
        .map(|(index, event)| {
            let wire_hash: [u8; 32] = Sha256::digest(&event.exact_wire).into();
            SyncEventResult {
                input_index: u32::try_from(index).unwrap(),
                event_id: event.event_id.to_vec(),
                event_wire_sha256: wire_hash.to_vec(),
                status: if index == 0 {
                    EventAppendStatus::Accepted as i32
                } else {
                    EventAppendStatus::Duplicate as i32
                },
                reason_code: EventAppendReasonCode::Unspecified as i32,
                durability_receipt: Some(HubDurabilityReceipt {
                    receipt_id: v7(40 + u8::try_from(index).unwrap()).to_vec(),
                    operation_id: batch_id.to_vec(),
                    object_digest: wire_hash.to_vec(),
                    durable_object_ids: vec![event.event_id.to_vec()],
                    session_id: original_session_id.to_vec(),
                    authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
                    ..HubDurabilityReceipt::default()
                }),
                ..SyncEventResult::default()
            }
        })
        .collect();
    let ack = SyncEventAck {
        batch_id: batch_id.to_vec(),
        committed_cursor: Some(cursor.clone()),
        batch_hash: batch_hash.to_vec(),
        sync_results: results,
        ..SyncEventAck::default()
    };
    let response = hub_message(
        v7(42),
        v7(36),
        session_id,
        v7(35),
        sync_message::Body::EventAck(ack),
    );

    let validated = validate_event_ack(&scope, &request, &response).expect("exact Ack validates");
    assert_eq!(validated.batch_id(), batch_id);
    assert_eq!(validated.batch_hash(), batch_hash);
    assert_eq!(validated.committed_cursor(), &cursor);
    assert_eq!(
        validated.results()[0].status(),
        LocalEventResultStatus::Accepted
    );
    assert_eq!(
        validated.results()[1].status(),
        LocalEventResultStatus::Duplicate
    );
    assert_eq!(
        validated.results()[1]
            .receipt()
            .unwrap()
            .original_session_id(),
        original_session_id,
        "outer response uses the current session while a replayed receipt retains its original session"
    );
    assert!(!validated.canonical_ack_body_bytes().is_empty());
    assert!(!validated.results()[0]
        .receipt()
        .unwrap()
        .canonical_receipt_bytes()
        .is_empty());
}

#[test]
fn event_ack_rejects_reordered_results_and_non_local_receipt_authority() {
    let scope = scope();
    let session_id = v7(50);
    let cursor = cursor(&scope, 51);
    let events = vec![event(52)];
    let batch_id = v7(53);
    let request = build_event_batch(
        &scope,
        &negotiated(session_id, &cursor),
        cursor.clone(),
        v7(54),
        v7(55),
        batch_id,
        &events,
    )
    .unwrap()
    .message;
    let wire_hash: [u8; 32] = Sha256::digest(&events[0].exact_wire).into();
    let result = SyncEventResult {
        input_index: 1,
        event_id: events[0].event_id.to_vec(),
        event_wire_sha256: wire_hash.to_vec(),
        status: EventAppendStatus::Accepted as i32,
        durability_receipt: Some(HubDurabilityReceipt {
            receipt_id: v7(56).to_vec(),
            operation_id: batch_id.to_vec(),
            object_digest: wire_hash.to_vec(),
            durable_object_ids: vec![events[0].event_id.to_vec()],
            session_id: session_id.to_vec(),
            authority: HubDurabilityAuthority::AuthenticatedHub as i32,
            ..HubDurabilityReceipt::default()
        }),
        ..SyncEventResult::default()
    };
    let ack = SyncEventAck {
        batch_id: batch_id.to_vec(),
        committed_cursor: Some(cursor),
        batch_hash: ordered_event_batch_hash(&[events[0].exact_wire.as_slice()]).to_vec(),
        sync_results: vec![result],
        ..SyncEventAck::default()
    };
    let response = hub_message(
        v7(57),
        v7(55),
        session_id,
        v7(54),
        sync_message::Body::EventAck(ack),
    );

    assert_eq!(
        validate_event_ack(&scope, &request, &response),
        Err(ProtocolError::InvalidAcknowledgement)
    );
}

#[test]
fn event_ack_rejects_cursor_advancement_without_contiguous_durable_results() {
    let scope = scope();
    let session_id = v7(58);
    let prior = cursor(&scope, 59);
    let event_id = v7(60);
    let event = LocalEventWire {
        event_id,
        exact_wire: EventEnvelope {
            event_id: event_id.to_vec(),
            source_sequence: Some(0),
            ..EventEnvelope::default()
        }
        .encode_to_vec(),
    };
    let batch_id = v7(61);
    let request = build_event_batch(
        &scope,
        &negotiated(session_id, &prior),
        prior,
        v7(62),
        v7(63),
        batch_id,
        std::slice::from_ref(&event),
    )
    .unwrap()
    .message;
    let wire_hash: [u8; 32] = Sha256::digest(&event.exact_wire).into();
    let result = SyncEventResult {
        event_id: event_id.to_vec(),
        event_wire_sha256: wire_hash.to_vec(),
        status: EventAppendStatus::Accepted as i32,
        reason_code: EventAppendReasonCode::Unspecified as i32,
        durability_receipt: Some(HubDurabilityReceipt {
            receipt_id: v7(64).to_vec(),
            operation_id: batch_id.to_vec(),
            object_digest: wire_hash.to_vec(),
            durable_object_ids: vec![event_id.to_vec()],
            session_id: session_id.to_vec(),
            authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
            ..HubDurabilityReceipt::default()
        }),
        ..SyncEventResult::default()
    };
    let mut advanced = cursor(&scope, 65);
    advanced.durably_resolved_through_source_sequence = Some(9);
    let ack = SyncEventAck {
        batch_id: batch_id.to_vec(),
        committed_cursor: Some(advanced),
        batch_hash: ordered_event_batch_hash(&[event.exact_wire.as_slice()]).to_vec(),
        sync_results: vec![result],
        ..SyncEventAck::default()
    };
    let mut correct = ack.clone();
    correct
        .committed_cursor
        .as_mut()
        .unwrap()
        .durably_resolved_through_source_sequence = Some(0);
    let response = hub_message(
        v7(66),
        v7(63),
        session_id,
        v7(62),
        sync_message::Body::EventAck(ack),
    );

    assert_eq!(
        validate_event_ack(&scope, &request, &response),
        Err(ProtocolError::InvalidAcknowledgement)
    );
    let correct_response = hub_message(
        v7(67),
        v7(63),
        session_id,
        v7(62),
        sync_message::Body::EventAck(correct),
    );
    assert_eq!(
        validate_event_ack(&scope, &request, &correct_response)
            .unwrap()
            .committed_cursor()
            .durably_resolved_through_source_sequence,
        Some(0)
    );
}

#[test]
fn event_ack_accepts_partial_retry_catch_up_only_with_prior_durable_evidence() {
    let scope = scope();
    let session_id = v7(68);
    let mut prior = cursor(&scope, 69);
    prior.durably_resolved_through_source_sequence = Some(0);
    let event_id = v7(70);
    let event = LocalEventWire {
        event_id,
        exact_wire: EventEnvelope {
            event_id: event_id.to_vec(),
            source_sequence: Some(1),
            ..EventEnvelope::default()
        }
        .encode_to_vec(),
    };
    let batch_id = v7(71);
    let request = build_event_batch(
        &scope,
        &negotiated(session_id, &prior),
        prior,
        v7(72),
        v7(73),
        batch_id,
        std::slice::from_ref(&event),
    )
    .unwrap()
    .message;
    let wire_hash: [u8; 32] = Sha256::digest(&event.exact_wire).into();
    let result = SyncEventResult {
        event_id: event_id.to_vec(),
        event_wire_sha256: wire_hash.to_vec(),
        status: EventAppendStatus::Accepted as i32,
        reason_code: EventAppendReasonCode::Unspecified as i32,
        durability_receipt: Some(HubDurabilityReceipt {
            receipt_id: v7(74).to_vec(),
            operation_id: batch_id.to_vec(),
            object_digest: wire_hash.to_vec(),
            durable_object_ids: vec![event_id.to_vec()],
            session_id: session_id.to_vec(),
            authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
            ..HubDurabilityReceipt::default()
        }),
        ..SyncEventResult::default()
    };
    let mut committed = cursor(&scope, 75);
    committed.durably_resolved_through_source_sequence = Some(2);
    let response = hub_message(
        v7(76),
        v7(73),
        session_id,
        v7(72),
        sync_message::Body::EventAck(SyncEventAck {
            batch_id: batch_id.to_vec(),
            committed_cursor: Some(committed),
            batch_hash: ordered_event_batch_hash(&[event.exact_wire.as_slice()]).to_vec(),
            sync_results: vec![result],
            ..SyncEventAck::default()
        }),
    );

    assert_eq!(
        validate_event_ack(&scope, &request, &response),
        Err(ProtocolError::InvalidAcknowledgement),
        "sequence 2 cannot be inferred from the retry acknowledgement alone"
    );
    assert_eq!(
        validate_event_ack_with_durable_sequences(&scope, &request, &response, &[2])
            .unwrap()
            .committed_cursor()
            .durably_resolved_through_source_sequence,
        Some(2)
    );
}

#[test]
fn remote_errors_and_unsupported_inbound_effects_fail_closed() {
    let scope = scope();
    let session_id = v7(60);
    let cursor = cursor(&scope, 61);
    let request = build_event_batch(
        &scope,
        &negotiated(session_id, &cursor),
        cursor,
        v7(62),
        v7(63),
        v7(64),
        &[event(65)],
    )
    .unwrap()
    .message;
    let detail = ErrorDetail {
        code: EngramErrorCode::Retryable as i32,
        human_safe_message: "local store unavailable".to_owned(),
        retryable: true,
        trace_id: v7(63).to_vec(),
        suggested_recovery: "retry the identical operation".to_owned(),
        ..ErrorDetail::default()
    };
    let response = hub_message(
        v7(66),
        v7(63),
        session_id,
        v7(62),
        sync_message::Body::Error(SyncError {
            detail: Some(detail),
            stream_terminal: false,
        }),
    );
    assert_eq!(
        validate_event_ack(&scope, &request, &response),
        Err(ProtocolError::RemoteRetryable)
    );

    let mut mismatched_detail_trace = response.clone();
    let Some(sync_message::Body::Error(error)) = mismatched_detail_trace.body.as_mut() else {
        panic!("Error body")
    };
    error.detail.as_mut().unwrap().trace_id = v7(68).to_vec();
    mismatched_detail_trace.operation_digest =
        operation_digest(18, &error.encode_to_vec()).to_vec();
    assert_eq!(
        validate_event_ack(&scope, &request, &mismatched_detail_trace),
        Err(ProtocolError::InvalidAcknowledgement)
    );

    let mut mismatched_envelope_trace = response.clone();
    mismatched_envelope_trace.trace_id = v7(69).to_vec();
    assert_eq!(
        validate_event_ack(&scope, &request, &mismatched_envelope_trace),
        Err(ProtocolError::InvalidEnvelope)
    );

    let unsupported = hub_message(
        v7(67),
        v7(63),
        session_id,
        v7(62),
        sync_message::Body::Backpressure(SyncBackpressure::default()),
    );
    assert_eq!(
        validate_event_ack(&scope, &request, &unsupported),
        Err(ProtocolError::UnsupportedLocalEffect)
    );
}

#[test]
fn local_backpressure_applies_bounded_event_reduction_and_builds_exact_ack() {
    let scope = scope();
    let session_id = v7(90);
    let negotiated = negotiated(session_id, &cursor(&scope, 91));
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let directive_id = v7(96);
    let mut response = hub_message(
        v7(97),
        v7(93),
        session_id,
        v7(92),
        sync_message::Body::Backpressure(SyncBackpressure {
            directive: BackpressureDirective::ReduceBatchSize as i32,
            recommended_batch_size: 16,
            retry_after_ms: 0,
            safe_reason: "local Hub ingress saturation".to_owned(),
            directive_id: directive_id.to_vec(),
            revision: 1,
            lane: SyncLane::Events as i32,
            expires_at: Some(Timestamp {
                seconds: 1_700_000_060,
                nanos: 0,
            }),
            ..SyncBackpressure::default()
        }),
    );
    response.in_reply_to_message_id.clear();
    let mut controller = BackpressureController::new(&negotiated, true, true);
    let ack = controller
        .apply(&response, now, v7(98))
        .expect("bounded local directive applies");

    assert_eq!(controller.maximum_event_batch_size(now), 16);
    assert!(!controller.evidence_upload_paused(now));
    assert_eq!(ack.session_id, session_id);
    assert_eq!(ack.trace_id, response.trace_id);
    assert_eq!(ack.in_reply_to_message_id, response.message_id);
    let Some(sync_message::Body::BackpressureAck(body)) = ack.body.as_ref() else {
        panic!("BackpressureAck body")
    };
    assert_eq!(body.directive_id, directive_id);
    assert_eq!(body.revision, 1);
    assert_eq!(body.status, SyncDirectiveStatus::Applied as i32);
    assert!(body.error.is_none());
    assert_eq!(
        ack.operation_digest,
        operation_digest(24, &body.encode_to_vec())
    );

    let mut plaintext = BackpressureController::new(&negotiated, false, true);
    assert_eq!(
        plaintext.apply(&response, now, v7(100)),
        Err(ProtocolError::UnsupportedLocalEffect)
    );

    response.operation_digest[0] ^= 1;
    assert_eq!(
        controller.apply(&response, now, v7(99)),
        Err(ProtocolError::InvalidOperationDigest)
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered backpressure revision and expiry state-machine table"
)]
fn local_backpressure_pause_expiry_replay_supersession_and_unsafe_effects_fail_closed() {
    let scope = scope();
    let session_id = v7(101);
    let negotiated = negotiated(session_id, &cursor(&scope, 102));
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let pause_id = v7(107);
    let pause = backpressure_message(
        v7(108),
        v7(109),
        session_id,
        pause_id,
        4,
        BackpressureDirective::PauseEvidenceUpload,
        SyncLane::Evidence,
        0,
        1_700_000_002,
        None,
    );
    let mut controller = BackpressureController::new(&negotiated, true, true);
    let first = controller.apply(&pause, now, v7(110)).unwrap();
    let replay = controller.apply(&pause, now, v7(111)).unwrap();
    assert_eq!(replay.message_id, first.message_id);
    let statuses = [&first, &replay].map(|message| {
        let Some(sync_message::Body::BackpressureAck(body)) = message.body.as_ref() else {
            panic!("BackpressureAck")
        };
        body.status
    });
    assert_eq!(statuses, [SyncDirectiveStatus::Applied as i32; 2]);
    assert!(controller.evidence_upload_paused(now));
    assert_eq!(controller.maximum_event_batch_size(now), 64);
    assert!(!controller.evidence_upload_paused(now + Duration::from_secs(2)));
    let expired_replay = controller
        .apply(&pause, now + Duration::from_secs(2), v7(111))
        .unwrap();
    assert_eq!(expired_replay.message_id, first.message_id);
    let Some(sync_message::Body::BackpressureAck(expired_replay)) = expired_replay.body else {
        panic!("BackpressureAck")
    };
    assert_eq!(
        expired_replay.status,
        SyncDirectiveStatus::Applied as i32,
        "exact replay returns the cached semantic Ack while getters restore defaults"
    );
    assert_eq!(controller.applied_directives(), 1);

    let mut changed_envelope = pause.clone();
    changed_envelope.message_id = v7(134).to_vec();
    assert_eq!(
        controller.apply(&changed_envelope, now, v7(135)),
        Err(ProtocolError::InvalidBackpressure)
    );
    let mut changed_trace = pause.clone();
    changed_trace.trace_id = v7(136).to_vec();
    assert_eq!(
        controller.apply(&changed_trace, now, v7(137)),
        Err(ProtocolError::InvalidBackpressure)
    );

    let missing_predecessor = backpressure_message(
        v7(112),
        v7(113),
        session_id,
        v7(114),
        5,
        BackpressureDirective::ReduceBatchSize,
        SyncLane::Events,
        8,
        1_700_000_060,
        None,
    );
    let wrong_predecessor = controller
        .apply(&missing_predecessor, now, v7(115))
        .expect("wrong predecessor is acknowledged without changing state");
    let wrong_predecessor_message_id = wrong_predecessor.message_id.clone();
    let Some(sync_message::Body::BackpressureAck(wrong_predecessor_body)) = wrong_predecessor.body
    else {
        panic!("BackpressureAck")
    };
    assert_eq!(
        wrong_predecessor_body.status,
        SyncDirectiveStatus::Rejected as i32
    );
    assert!(controller.evidence_upload_paused(now));
    assert_eq!(controller.applied_directives(), 1);

    let metadata_id = v7(116);
    let metadata = backpressure_message(
        v7(117),
        v7(118),
        session_id,
        metadata_id,
        6,
        BackpressureDirective::MetadataOnly,
        SyncLane::Evidence,
        0,
        1_699_999_999,
        Some(pause_id),
    );
    let rejected = controller.apply(&metadata, now, v7(119)).unwrap();
    let Some(sync_message::Body::BackpressureAck(rejected)) = rejected.body else {
        panic!("BackpressureAck")
    };
    assert_eq!(rejected.status, SyncDirectiveStatus::Rejected as i32);
    assert!(rejected.error.is_some());

    let stale = backpressure_message(
        v7(120),
        v7(121),
        session_id,
        v7(122),
        3,
        BackpressureDirective::ReduceBatchSize,
        SyncLane::Events,
        8,
        1_700_000_060,
        Some(metadata_id),
    );
    let stale_ack = controller.apply(&stale, now, v7(123)).unwrap();
    let stale_message_id = stale_ack.message_id.clone();
    let Some(sync_message::Body::BackpressureAck(stale_body)) = stale_ack.body else {
        panic!("BackpressureAck")
    };
    assert_eq!(stale_body.status, SyncDirectiveStatus::Superseded as i32);

    let stale_replay = controller.apply(&stale, now, v7(138)).unwrap();
    assert_eq!(stale_replay.message_id, stale_message_id);
    let Some(sync_message::Body::BackpressureAck(stale_replay_body)) = stale_replay.body else {
        panic!("BackpressureAck")
    };
    assert_eq!(
        stale_replay_body.status,
        SyncDirectiveStatus::Superseded as i32
    );

    let wrong_predecessor_replay = controller
        .apply(&missing_predecessor, now, v7(139))
        .unwrap();
    assert_eq!(
        wrong_predecessor_replay.message_id,
        wrong_predecessor_message_id
    );
    let Some(sync_message::Body::BackpressureAck(wrong_predecessor_replay_body)) =
        wrong_predecessor_replay.body
    else {
        panic!("BackpressureAck")
    };
    assert_eq!(
        wrong_predecessor_replay_body.status,
        SyncDirectiveStatus::Rejected as i32
    );

    let earlier_applied_replay = controller
        .apply(&pause, now + Duration::from_secs(2), v7(140))
        .unwrap();
    assert_eq!(earlier_applied_replay.message_id, first.message_id);
    let Some(sync_message::Body::BackpressureAck(earlier_applied_replay_body)) =
        earlier_applied_replay.body
    else {
        panic!("BackpressureAck")
    };
    assert_eq!(
        earlier_applied_replay_body.status,
        SyncDirectiveStatus::Applied as i32
    );
    assert_eq!(controller.applied_directives(), 1);

    let expired_id = v7(143);
    let expired = backpressure_message(
        v7(141),
        v7(142),
        session_id,
        expired_id,
        7,
        BackpressureDirective::ReduceBatchSize,
        SyncLane::Events,
        8,
        1_699_999_999,
        Some(metadata_id),
    );
    let expired_ack = controller.apply(&expired, now, v7(144)).unwrap();
    let expired_ack_message_id = expired_ack.message_id.clone();
    let Some(sync_message::Body::BackpressureAck(expired_body)) = expired_ack.body else {
        panic!("BackpressureAck")
    };
    assert_eq!(expired_body.status, SyncDirectiveStatus::Expired as i32);

    let later_id = v7(147);
    let later = backpressure_message(
        v7(145),
        v7(146),
        session_id,
        later_id,
        8,
        BackpressureDirective::ReduceBatchSize,
        SyncLane::Events,
        4,
        1_700_000_060,
        Some(expired_id),
    );
    let later_ack = controller.apply(&later, now, v7(148)).unwrap();
    let Some(sync_message::Body::BackpressureAck(later_body)) = later_ack.body else {
        panic!("BackpressureAck")
    };
    assert_eq!(later_body.status, SyncDirectiveStatus::Applied as i32);

    let expired_replay = controller.apply(&expired, now, v7(149)).unwrap();
    assert_eq!(expired_replay.message_id, expired_ack_message_id);
    let Some(sync_message::Body::BackpressureAck(expired_replay_body)) = expired_replay.body else {
        panic!("BackpressureAck")
    };
    assert_eq!(
        expired_replay_body.status,
        SyncDirectiveStatus::Expired as i32
    );
    assert_eq!(controller.applied_directives(), 2);

    let mut unbounded = backpressure_message(
        v7(124),
        v7(125),
        session_id,
        v7(126),
        9,
        BackpressureDirective::ReduceBatchSize,
        SyncLane::Events,
        8,
        1_700_000_601,
        Some(metadata_id),
    );
    assert_eq!(
        controller.apply(&unbounded, now, v7(127)),
        Err(ProtocolError::InvalidBackpressure)
    );
    let Some(sync_message::Body::Backpressure(body)) = unbounded.body.as_mut() else {
        panic!("Backpressure")
    };
    body.retry_after_ms = 1;
    unbounded.operation_digest = operation_digest(17, &body.encode_to_vec()).to_vec();
    assert_eq!(
        controller.apply(&unbounded, now, v7(128)),
        Err(ProtocolError::InvalidBackpressure)
    );

    let not_reducing = backpressure_message(
        v7(129),
        v7(130),
        session_id,
        v7(131),
        1,
        BackpressureDirective::ReduceBatchSize,
        SyncLane::Events,
        64,
        1_700_000_060,
        None,
    );
    let mut fresh = BackpressureController::new(&negotiated, true, true);
    assert_eq!(
        fresh.apply(&not_reducing, now, v7(132)),
        Err(ProtocolError::InvalidBackpressure)
    );

    let mut no_evidence = BackpressureController::new(&negotiated, true, false);
    let unavailable = no_evidence.apply(&pause, now, v7(133)).unwrap();
    let Some(sync_message::Body::BackpressureAck(unavailable)) = unavailable.body else {
        panic!("BackpressureAck")
    };
    assert_eq!(unavailable.status, SyncDirectiveStatus::Rejected as i32);
    assert!(!no_evidence.evidence_upload_paused(now));
}

#[test]
fn local_backpressure_outcome_cache_fails_closed_before_exact_replay_can_be_evicted() {
    let scope = scope();
    let session_id = Uuid::now_v7().into_bytes();
    let negotiated = negotiated(session_id, &cursor(&scope, 141));
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let mut controller = BackpressureController::new(&negotiated, true, true);
    let mut predecessor = None;
    let mut first = None;

    for revision in 1..=64 {
        let directive_id = Uuid::now_v7().into_bytes();
        let directive = backpressure_message(
            Uuid::now_v7().into_bytes(),
            Uuid::now_v7().into_bytes(),
            session_id,
            directive_id,
            revision,
            BackpressureDirective::ReduceBatchSize,
            SyncLane::Events,
            1,
            1_700_000_060,
            predecessor,
        );
        let acknowledgement = controller
            .apply(&directive, now, Uuid::now_v7().into_bytes())
            .unwrap();
        if revision == 1 {
            first = Some((directive.clone(), acknowledgement.message_id));
        }
        predecessor = Some(directive_id);
    }

    let (first_directive, first_acknowledgement_id) = first.unwrap();
    let replay = controller
        .apply(&first_directive, now, Uuid::now_v7().into_bytes())
        .unwrap();
    assert_eq!(replay.message_id, first_acknowledgement_id);
    assert_eq!(controller.applied_directives(), 64);

    let overflow = backpressure_message(
        Uuid::now_v7().into_bytes(),
        Uuid::now_v7().into_bytes(),
        session_id,
        Uuid::now_v7().into_bytes(),
        65,
        BackpressureDirective::ReduceBatchSize,
        SyncLane::Events,
        1,
        1_700_000_060,
        predecessor,
    );
    assert_eq!(
        controller.apply(&overflow, now, Uuid::now_v7().into_bytes()),
        Err(ProtocolError::InvalidBackpressure)
    );
    assert_eq!(controller.applied_directives(), 64);
}

#[test]
fn heartbeat_and_goodbye_are_session_bound_and_goodbye_requires_clean_reply() {
    let scope = scope();
    let session_id = v7(70);
    let heartbeat = build_heartbeat_with_runtime_observation(
        &scope,
        session_id,
        cursor(&scope, 71),
        99,
        1,
        Timestamp {
            seconds: 1_700_000_000,
            nanos: 123,
        },
        runtime_observation(),
        v7(72),
        v7(73),
    )
    .expect("heartbeat");
    let Some(sync_message::Body::Heartbeat(body)) = heartbeat.body else {
        panic!("heartbeat body")
    };
    assert_eq!(body.last_local_source_sequence, 99);
    assert_eq!(body.producer_revision, 1);
    assert!(body.sent_at.is_some());
    assert!(body.runtime_observation.is_some());
    assert_eq!(heartbeat.session_id, session_id);

    let goodbye = build_goodbye_with_observation(
        session_id,
        2,
        Timestamp {
            seconds: 1_700_000_001,
            nanos: 456,
        },
        v7(74),
        v7(75),
    )
    .expect("Goodbye");
    let Some(sync_message::Body::Goodbye(body)) = goodbye.body.as_ref() else {
        panic!("Goodbye body")
    };
    assert_eq!(body.producer_revision, 2);
    assert!(body.observed_at.is_some());
    let response = hub_message(
        v7(76),
        v7(75),
        session_id,
        v7(74),
        sync_message::Body::Goodbye(SyncGoodbye {
            safe_reason: "local sync stream closed".to_owned(),
            clean_shutdown: true,
            producer_revision: 0,
            observed_at: None,
        }),
    );
    validate_goodbye(&goodbye, &response).expect("clean Goodbye");

    let bad = hub_message(
        v7(77),
        v7(75),
        session_id,
        v7(74),
        sync_message::Body::Goodbye(SyncGoodbye {
            safe_reason: "unclean".to_owned(),
            clean_shutdown: false,
            producer_revision: 0,
            observed_at: None,
        }),
    );
    assert_eq!(
        validate_goodbye(&goodbye, &bad),
        Err(ProtocolError::InvalidAcknowledgement)
    );
    assert_eq!(Compression::None as i32, 1);
}

#[test]
fn runtime_observation_heartbeat_carries_explicit_statuses_and_revision() {
    let scope = scope();
    let session_id = v7(180);
    let observed_at = Timestamp {
        seconds: 1_700_000_123,
        nanos: 456,
    };
    let heartbeat = build_heartbeat_with_runtime_observation(
        &scope,
        session_id,
        cursor(&scope, 181),
        99,
        7,
        observed_at,
        runtime_observation(),
        v7(182),
        v7(183),
    )
    .expect("runtime observation heartbeat");
    let Some(sync_message::Body::Heartbeat(body)) = heartbeat.body else {
        panic!("heartbeat body")
    };
    assert_eq!(body.producer_revision, 7);
    assert_eq!(body.sent_at, Some(observed_at));
    assert_eq!(
        body.runtime_observation
            .as_ref()
            .unwrap()
            .event_backlog
            .as_ref()
            .unwrap()
            .status,
        EdgeRuntimeObservationStatus::Reported as i32
    );
    assert_eq!(heartbeat.session_id, session_id);
}

#[test]
fn runtime_observation_rejects_values_when_status_is_not_reported() {
    let scope = scope();
    let mut observation = runtime_observation();
    observation
        .evidence_backlog
        .as_mut()
        .unwrap()
        .unresolved_bytes = 1;
    assert_eq!(
        build_heartbeat_with_runtime_observation(
            &scope,
            v7(184),
            cursor(&scope, 185),
            0,
            1,
            Timestamp {
                seconds: 1_700_000_123,
                nanos: 0,
            },
            observation,
            v7(186),
            v7(187),
        ),
        Err(ProtocolError::InvalidRuntimeObservation)
    );

    let mut unspecified = runtime_observation();
    unspecified.event_backlog.as_mut().unwrap().status = 0;
    assert_eq!(
        build_heartbeat_with_runtime_observation(
            &scope,
            v7(184),
            cursor(&scope, 185),
            0,
            1,
            Timestamp {
                seconds: 1_700_000_123,
                nanos: 0,
            },
            unspecified,
            v7(186),
            v7(187),
        ),
        Err(ProtocolError::InvalidRuntimeObservation)
    );
}

#[test]
fn runtime_observation_requires_canonical_reason_order_and_declared_artifact_status() {
    let scope = scope();
    let mut observation = runtime_observation();
    observation.degraded.as_mut().unwrap().reasons = vec![
        EdgeRuntimeDegradedReason {
            code: EdgeRuntimeDegradedReasonCode::StorageConstrained as i32,
            minimum_mode: EdgeRuntimeDegradedMode::OfflineReady as i32,
            guidance: "Relieve pressure.".to_owned(),
            recovery_condition: "RELIEVE_STORAGE_PRESSURE".to_owned(),
        },
        EdgeRuntimeDegradedReason {
            code: EdgeRuntimeDegradedReasonCode::HubDisconnected as i32,
            minimum_mode: EdgeRuntimeDegradedMode::OfflineReady as i32,
            guidance: "Restore Hub.".to_owned(),
            recovery_condition: "RESTORE_AUTHENTICATED_HUB".to_owned(),
        },
    ];
    assert_eq!(
        build_heartbeat_with_runtime_observation(
            &scope,
            v7(188),
            cursor(&scope, 189),
            0,
            1,
            Timestamp {
                seconds: 1_700_000_123,
                nanos: 0,
            },
            observation,
            v7(190),
            v7(191),
        ),
        Err(ProtocolError::InvalidRuntimeObservation)
    );

    let mut invalid_artifact = runtime_observation();
    invalid_artifact.declared_artifacts[0].status = 0;
    assert_eq!(
        build_heartbeat_with_runtime_observation(
            &scope,
            v7(195),
            cursor(&scope, 196),
            0,
            1,
            Timestamp {
                seconds: 1_700_000_123,
                nanos: 0,
            },
            invalid_artifact,
            v7(197),
            v7(198),
        ),
        Err(ProtocolError::InvalidRuntimeObservation)
    );
}

#[test]
fn runtime_observation_text_is_printable_ascii_at_the_protocol_seam() {
    let scope = scope();
    for (index, hostile) in ["contains\ttab", "contains\x1fcontrol", "contains\x7fdelete"]
        .into_iter()
        .enumerate()
    {
        let index = u8::try_from(index).expect("runtime-text fixture index fits u8");
        let mut observation = runtime_observation();
        observation.degraded.as_mut().unwrap().reasons[0].guidance = hostile.to_owned();
        assert_eq!(
            build_heartbeat_with_runtime_observation(
                &scope,
                v7(200 + index),
                cursor(&scope, 210 + index),
                0,
                1,
                Timestamp {
                    seconds: 1_700_000_123,
                    nanos: 0,
                },
                observation,
                v7(220 + index),
                v7(230 + index),
            ),
            Err(ProtocolError::InvalidRuntimeObservation)
        );
    }

    let mut boundary = runtime_observation();
    boundary.degraded.as_mut().unwrap().reasons[0].guidance = " ~".to_owned();
    boundary.degraded.as_mut().unwrap().reasons[0].recovery_condition = "~ ".to_owned();
    build_heartbeat_with_runtime_observation(
        &scope,
        v7(240),
        cursor(&scope, 241),
        0,
        1,
        Timestamp {
            seconds: 1_700_000_123,
            nanos: 0,
        },
        boundary,
        v7(242),
        v7(243),
    )
    .expect("inclusive printable ASCII endpoints are accepted");
}

#[test]
fn goodbye_observation_carries_revision_and_observed_at_without_inferring_liveness() {
    let observed_at = Timestamp {
        seconds: 1_700_000_124,
        nanos: 789,
    };
    let goodbye = build_goodbye_with_observation(v7(192), 8, observed_at, v7(193), v7(194))
        .expect("observed Goodbye");
    let Some(sync_message::Body::Goodbye(body)) = goodbye.body else {
        panic!("Goodbye body")
    };
    assert_eq!(body.producer_revision, 8);
    assert_eq!(body.observed_at, Some(observed_at));
    assert!(body.clean_shutdown);
}
