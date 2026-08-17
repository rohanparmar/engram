use engram_core::proto::{
    ArtifactVersion, EngramErrorCode, ErrorDetail, ProtocolVersion, RobotManifest, SyncError,
    SyncHello,
};
use engram_hub::sync::state::{
    operation_digest, BodyKind, Direction, HubSyncState, LeaseStatus, RawSyncMessage,
    ReplayDisposition, SessionLease, StreamPhase, SyncStateError, TrustedSyncScope,
    MAX_RECENT_MESSAGE_IDS_PER_STREAM, OPERATION_DIGEST_DOMAIN,
};
use prost::Message as _;
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn varint(mut value: u64) -> Vec<u8> {
    let mut encoded = Vec::new();
    loop {
        let mut byte = u8::try_from(value & 0x7f).expect("seven bits fit in u8");
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        encoded.push(byte);
        if value == 0 {
            return encoded;
        }
    }
}

fn field(number: u32, value: &[u8]) -> Vec<u8> {
    let mut wire = varint(u64::from((number << 3) | 2));
    wire.extend(varint(
        u64::try_from(value.len()).expect("test value length fits u64"),
    ));
    wire.extend(value);
    wire
}

fn envelope(body_field: u32, body_wire: &[u8], digest: &[u8]) -> Vec<u8> {
    envelope_for(b"message-1", b"session-1", body_field, body_wire, digest)
}

fn envelope_for(
    message_id: &[u8],
    session_id: &[u8],
    body_field: u32,
    body_wire: &[u8],
    digest: &[u8],
) -> Vec<u8> {
    let mut wire = field(1, message_id);
    wire.extend(field(2, &[0; 16]));
    if !session_id.is_empty() {
        wire.extend(field(25, session_id));
    }
    wire.extend(field(27, digest));
    wire.extend(field(body_field, body_wire));
    wire
}

fn exact_message(
    message_id: &[u8],
    session_id: &[u8],
    kind: BodyKind,
    body_wire: &[u8],
    direction: Direction,
) -> Result<RawSyncMessage, SyncStateError> {
    let digest = operation_digest(kind, body_wire);
    RawSyncMessage::parse_exact(
        &envelope_for(
            message_id,
            session_id,
            kind.field_number(),
            body_wire,
            &digest,
        ),
        direction,
    )
}

fn trusted_scope() -> TrustedSyncScope {
    TrustedSyncScope::try_new(
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
    )
    .expect("test Scope uses UUIDv7 identities")
}

#[test]
fn raw_parser_preserves_the_exact_nested_body_and_validates_its_known_digest() {
    let body_wire = [0x0a, 0x02, b'o', b'k', 0x10, 0x01];
    let expected_digest = [
        0xc9, 0xd7, 0xd0, 0xff, 0xc3, 0x40, 0x34, 0x76, 0x8f, 0xe9, 0xa9, 0xa0, 0x84, 0x29, 0x5a,
        0xfc, 0xc1, 0xc8, 0xe0, 0xea, 0x1c, 0xd0, 0xc6, 0x4b, 0x1c, 0x41, 0x11, 0xd8, 0xaa, 0xec,
        0xfe, 0x07,
    ];
    let wire = envelope(19, &body_wire, &expected_digest);

    let parsed = RawSyncMessage::parse_exact(&wire, Direction::EdgeToHub)
        .expect("known Draft wire is valid");

    assert_eq!(parsed.body_kind(), BodyKind::Goodbye);
    assert_eq!(parsed.body_wire(), body_wire);
    assert_eq!(parsed.operation_digest(), expected_digest);

    let independent = Sha256::new()
        .chain_update(OPERATION_DIGEST_DOMAIN)
        .chain_update(((19_u32 << 3) | 2).to_be_bytes())
        .chain_update(
            u64::try_from(body_wire.len())
                .expect("test body length fits u64")
                .to_be_bytes(),
        )
        .chain_update(body_wire)
        .finalize();
    assert_eq!(independent.as_slice(), expected_digest);
}

#[test]
fn raw_gate_rejects_duplicates_wrong_direction_and_digest_mismatch() {
    let body = [];
    let digest = operation_digest(BodyKind::RiskProfileUpdate, &body);
    let valid = envelope(13, &body, &digest);
    let parsed = RawSyncMessage::parse_exact(&valid, Direction::HubToEdge)
        .expect("field 13 is the allocated Hub-to-Edge risk-profile body");
    assert_eq!(parsed.body_kind(), BodyKind::RiskProfileUpdate);
    assert_eq!(
        RawSyncMessage::parse_exact(&valid, Direction::EdgeToHub)
            .expect_err("risk-profile updates cannot travel Edge to Hub"),
        SyncStateError::WrongDirection
    );

    let mut duplicate = valid.clone();
    duplicate.extend(field(1, b"message-2"));
    assert_eq!(
        RawSyncMessage::parse_exact(&duplicate, Direction::HubToEdge)
            .expect_err("a singular envelope field cannot repeat"),
        SyncStateError::DuplicateEnvelopeField
    );

    let wrong_digest = envelope(13, &body, &[7; 32]);
    assert_eq!(
        RawSyncMessage::parse_exact(&wrong_digest, Direction::HubToEdge)
            .expect_err("the digest must bind exact nested bytes"),
        SyncStateError::InvalidOperationDigest
    );
}

fn hello_wire(scope: &TrustedSyncScope, message_id: &[u8], versions: &[&str]) -> RawSyncMessage {
    #[allow(deprecated)]
    let hello = SyncHello {
        robot_manifest: Some(RobotManifest {
            robot_id: scope.robot_id().as_bytes().to_vec(),
            ..RobotManifest::default()
        }),
        robot_boot_id: scope.robot_boot_id().as_bytes().to_vec(),
        protocol_versions: versions
            .iter()
            .map(|version| ProtocolVersion {
                canonical_semver: (*version).to_owned(),
            })
            .collect(),
        ..SyncHello::default()
    };
    let body = hello.encode_to_vec();
    exact_message(
        message_id,
        &[],
        BodyKind::Hello,
        &body,
        Direction::EdgeToHub,
    )
    .expect("test Hello passes the raw gate")
}

#[test]
fn handshake_selects_exact_version_and_stale_epoch_closes_the_stream() {
    let scope = trusted_scope();
    let hello = hello_wire(&scope, b"hello-1", &["1.0.0-draft.1"]);
    let mut state = HubSyncState::new(scope, vec!["1.0.0-draft.1".to_owned()], 1);
    let validated = state
        .validate_hello(&hello)
        .expect("matching trusted Scope and exact version negotiate");
    assert_eq!(validated.selected_version(), "1.0.0-draft.1");

    let lease = SessionLease {
        session_id: Uuid::from_u128(5),
        session_epoch: 1,
    };
    let negotiated = state
        .activate(validated, lease)
        .expect("a durable nonzero lease activates the stream");
    assert_eq!(negotiated.session.session_epoch, 1);
    assert_eq!(state.phase(), StreamPhase::Negotiated);

    let heartbeat = exact_message(
        b"heartbeat-1",
        lease.session_id.as_bytes(),
        BodyKind::Heartbeat,
        &[],
        Direction::EdgeToHub,
    )
    .expect("empty heartbeat is valid protobuf");
    let accepted = state
        .accept(&heartbeat, &lease)
        .expect("current lease can admit a heartbeat");
    assert_eq!(accepted.replay, ReplayDisposition::FirstSeen);
    let replay = state
        .accept(&heartbeat, &lease)
        .expect("an exact uncertain retry is replayable");
    assert_eq!(replay.replay, ReplayDisposition::ExactReplay);

    let retryable_error_body = SyncError {
        detail: Some(ErrorDetail {
            code: EngramErrorCode::Retryable as i32,
            retryable: true,
            ..ErrorDetail::default()
        }),
        stream_terminal: false,
    }
    .encode_to_vec();
    let retryable_error = exact_message(
        b"retryable-error-1",
        lease.session_id.as_bytes(),
        BodyKind::Error,
        &retryable_error_body,
        Direction::EdgeToHub,
    )
    .expect("typed retryable error passes the raw gate");
    state
        .accept(&retryable_error, &lease)
        .expect("a retryable Edge error is nonterminal");
    assert_eq!(state.phase(), StreamPhase::Negotiated);

    let superseding = SessionLease {
        session_id: Uuid::from_u128(6),
        session_epoch: 2,
    };
    assert_eq!(
        lease.validate_against(&superseding),
        LeaseStatus::Superseded
    );
    assert_eq!(
        state
            .accept(&heartbeat, &superseding)
            .expect_err("a superseded stream cannot create another effect"),
        SyncStateError::AuthorityStale
    );
    assert_eq!(state.phase(), StreamPhase::TerminalError);
}

#[test]
fn exact_issued_ack_remains_admissible_after_head_supersession() {
    let scope = trusted_scope();
    let hello = hello_wire(&scope, b"hello-issued-ack", &["1.0.0-draft.2"]);
    let mut state = HubSyncState::new(scope, vec!["1.0.0-draft.2".to_owned()], 1);
    let validated = state.validate_hello(&hello).expect("Hello is valid");
    let issued_lease = SessionLease {
        session_id: Uuid::from_u128(51),
        session_epoch: 1,
    };
    state
        .activate(validated, issued_lease)
        .expect("issued lease activates");
    let newer_head = SessionLease {
        session_id: Uuid::from_u128(52),
        session_epoch: 2,
    };
    assert_eq!(
        issued_lease.validate_against(&newer_head),
        LeaseStatus::Superseded
    );

    let acknowledgement = exact_message(
        b"ack-after-reconnect",
        issued_lease.session_id.as_bytes(),
        BodyKind::BackpressureAck,
        &[],
        Direction::EdgeToHub,
    )
    .expect("exact Ack is valid protobuf");
    let accepted = state
        .accept_issued_backpressure_ack(&acknowledgement, &issued_lease)
        .expect("the committed dispatch lease remains Ack authority");
    assert_eq!(accepted.replay, ReplayDisposition::FirstSeen);
    assert_eq!(state.phase(), StreamPhase::Negotiated);
}

#[test]
fn negotiated_stream_accepts_evidence_manifest_and_upload_completion_effects() {
    let scope = trusted_scope();
    let hello = hello_wire(&scope, b"hello-evidence", &["1.0.0-draft.1"]);
    let mut state = HubSyncState::new(scope, vec!["1.0.0-draft.1".to_owned()], 1);
    let validated = state.validate_hello(&hello).expect("Hello is valid");
    let lease = SessionLease {
        session_id: Uuid::from_u128(35),
        session_epoch: 1,
    };
    state.activate(validated, lease).expect("lease activates");

    for (message_id, kind) in [
        (b"evidence-manifest".as_slice(), BodyKind::EvidenceManifest),
        (
            b"evidence-upload-complete".as_slice(),
            BodyKind::EvidenceUploadComplete,
        ),
    ] {
        let message = exact_message(
            message_id,
            lease.session_id.as_bytes(),
            kind,
            &[],
            Direction::EdgeToHub,
        )
        .expect("allocated Evidence body passes the raw direction gate");
        let accepted = state
            .accept(&message, &lease)
            .expect("negotiated Evidence effect reaches its owning Module");
        assert_eq!(accepted.replay, ReplayDisposition::FirstSeen);
    }
    assert_eq!(state.phase(), StreamPhase::Negotiated);
}

#[test]
fn malformed_and_non_intersecting_version_offers_have_distinct_error_classes() {
    let scope = trusted_scope();
    let state = HubSyncState::new(scope.clone(), vec!["1.0.0-draft.1".to_owned()], 1);
    assert_eq!(
        state
            .validate_hello(&hello_wire(&scope, b"hello-invalid", &["1.0"]))
            .expect_err("a malformed offer is not a compatibility mismatch"),
        SyncStateError::InvalidProtocolVersion
    );
    assert_eq!(
        state
            .validate_hello(&hello_wire(&scope, b"hello-mismatch", &["2.0.0"]))
            .expect_err("an exact but incompatible offer is a mismatch"),
        SyncStateError::ProtocolVersion
    );
}

#[test]
fn handshake_rejects_malformed_local_artifact_assertions_before_activation() {
    let scope = trusted_scope();
    let mut hello = SyncHello {
        robot_manifest: Some(RobotManifest {
            robot_id: scope.robot_id().as_bytes().to_vec(),
            ..RobotManifest::default()
        }),
        robot_boot_id: scope.robot_boot_id().as_bytes().to_vec(),
        protocol_versions: vec![ProtocolVersion {
            canonical_semver: "1.0.0-draft.1".to_owned(),
        }],
        local_artifact_versions: vec![ArtifactVersion {
            name: "schema/event-envelope".to_owned(),
            version: "1".to_owned(),
            content_hash: vec![0x41; 31],
        }],
        ..SyncHello::default()
    };
    let body = hello.encode_to_vec();
    let raw = exact_message(
        b"hello-invalid-artifact",
        &[],
        BodyKind::Hello,
        &body,
        Direction::EdgeToHub,
    )
    .unwrap();
    let state = HubSyncState::new(scope, vec!["1.0.0-draft.1".to_owned()], 1);
    assert_eq!(
        state.validate_hello(&raw).unwrap_err(),
        SyncStateError::InvalidArtifactVersions
    );

    hello.local_artifact_versions[0].content_hash.push(0x41);
    hello
        .local_artifact_versions
        .push(hello.local_artifact_versions[0].clone());
    let body = hello.encode_to_vec();
    let raw = exact_message(
        b"hello-duplicate-artifact",
        &[],
        BodyKind::Hello,
        &body,
        Direction::EdgeToHub,
    )
    .unwrap();
    assert_eq!(
        state.validate_hello(&raw).unwrap_err(),
        SyncStateError::InvalidArtifactVersions
    );
}

#[test]
fn replay_tracking_evicts_old_entries_at_its_bound_and_retains_recent_replays() {
    let scope = trusted_scope();
    let hello = hello_wire(&scope, b"hello-bounded-replay", &["1.0.0-draft.1"]);
    let mut state = HubSyncState::new(scope, vec!["1.0.0-draft.1".to_owned()], 1);
    let validated = state.validate_hello(&hello).expect("Hello is valid");
    let lease = SessionLease {
        session_id: Uuid::from_u128(25),
        session_epoch: 1,
    };
    state.activate(validated, lease).expect("lease activates");

    let mut first = None;
    let mut last = None;
    for index in 0..MAX_RECENT_MESSAGE_IDS_PER_STREAM {
        let message_id = format!("heartbeat-{index}");
        let heartbeat = exact_message(
            message_id.as_bytes(),
            lease.session_id.as_bytes(),
            BodyKind::Heartbeat,
            &[],
            Direction::EdgeToHub,
        )
        .expect("bounded heartbeat is valid");
        state
            .accept(&heartbeat, &lease)
            .expect("messages up to the replay bound are accepted");
        if first.is_none() {
            first = Some(heartbeat.clone());
        }
        last = Some(heartbeat);
    }

    let last = last.expect("the replay bound retains at least one negotiated message");
    assert_eq!(
        state
            .accept(&last, &lease)
            .expect("an already tracked exact replay remains available at the bound")
            .replay,
        ReplayDisposition::ExactReplay
    );
    let next = exact_message(
        b"heartbeat-over-bound",
        lease.session_id.as_bytes(),
        BodyKind::Heartbeat,
        &[],
        Direction::EdgeToHub,
    )
    .expect("next heartbeat is structurally valid");
    assert_eq!(
        state
            .accept(&next, &lease)
            .expect("the bounded window admits a new identity by evicting its oldest entry")
            .replay,
        ReplayDisposition::FirstSeen
    );
    assert_eq!(
        state
            .accept(
                &first.expect("the bounded window has an oldest entry"),
                &lease
            )
            .expect("an evicted effect-free heartbeat can be admitted again")
            .replay,
        ReplayDisposition::FirstSeen
    );
    assert_eq!(state.phase(), StreamPhase::Negotiated);
}

#[test]
fn trusted_scope_rejects_non_uuid_v7_identities() {
    let uuid_v7 = Uuid::now_v7();
    let uuid_v4 =
        Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").expect("fixture is a UUIDv4");

    assert_eq!(
        TrustedSyncScope::try_new(uuid_v7, uuid_v7, uuid_v7, uuid_v4)
            .expect_err("a robot boot UUIDv4 cannot enter trusted sync state"),
        SyncStateError::ScopeMismatch
    );
}
