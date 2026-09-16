//! Typed Homewalk payload registrations. These validate only payload shape;
//! authenticated actor role, current grants, exact signatures and source-bound
//! review/evidence must be checked by the receiving owner before append.

use prost::encoding::decode_varint;
use sha2::{Digest, Sha256};

use crate::event::{
    EventSchemaRegistration, PayloadResource, PayloadResourceLimits, PayloadValidationError,
};
use crate::homewalk_demo::{decode_review_receipt, MAX_COMMAND_BYTES};
use crate::homewalk_ingest::{
    decode_aa9_source_verification, decode_app_2271d48_source_verification,
    decode_app_source_verification, decode_candidate_assessment,
    decode_personal_b830c82_source_verification, decode_personal_bounded_source_verification,
    decode_personal_source_verification, decode_source_verification,
};
use crate::homewalk_operations::decode_candidate_batch;

const DESCRIPTOR: &[u8] = include_bytes!(
    "../../../proto/compatibility/draft-baselines/0010-homewalk-operation-correlation.binpb"
);
const MANIFEST: &[u8] =
    include_bytes!("../../../config/schema-registry/homewalk-payloads-v1-validator.json");
const INGEST_DESCRIPTOR: &[u8] = include_bytes!(
    "../../../proto/compatibility/draft-baselines/0011-homewalk-ingest-assertions.binpb"
);
const INGEST_MANIFEST: &[u8] =
    include_bytes!("../../../config/schema-registry/homewalk-ingest-v1-validator.json");
const AA9_MANIFEST: &[u8] = include_bytes!(
    "../../../config/schema-registry/homewalk-aa9-source-verification-v1-validator.json"
);
const APP_MANIFEST: &[u8] = include_bytes!(
    "../../../config/schema-registry/homewalk-app-source-verification-v1-validator.json"
);
const APP_2271D48_MANIFEST: &[u8] = include_bytes!(
    "../../../config/schema-registry/homewalk-app-2271d48-source-verification-v1-validator.json"
);
const PERSONAL_DESCRIPTOR: &[u8] = include_bytes!(
    "../../../proto/compatibility/draft-baselines/0020-homewalk-personal-document-roles.binpb"
);
const PERSONAL_MANIFEST: &[u8] = include_bytes!(
    "../../../config/schema-registry/homewalk-personal-source-verification-v1-validator.json"
);
const PERSONAL_B830C82_MANIFEST: &[u8] = include_bytes!(
    "../../../config/schema-registry/homewalk-personal-b830c82-source-verification-v1-validator.json"
);
const PERSONAL_BOUNDED_MANIFEST: &[u8] = include_bytes!(
    "../../../config/schema-registry/homewalk-personal-bounded-22ba9d8-source-verification-v1-validator.json"
);

/// Separately selected bounded personal registry; this grants no runtime authority.
#[must_use]
pub fn personal_bounded_source_verification_schema_registrations(
) -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRY: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
                schema_version: "homewalk-source-verification-personal-bounded-22ba9d8-v1",
                validator_manifest_sha256: Sha256::digest(PERSONAL_BOUNDED_MANIFEST).into(),
                validator: validate_personal_bounded_verification_payload,
                ..personal_source_verification_schema_registrations()[0]
            }]
        });
    REGISTRY.as_slice()
}

fn validate_personal_bounded_verification_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Verification, limits)?;
    decode_personal_bounded_source_verification(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

/// Separately selected b830 personal registry; historical receipt identities stay fixed.
#[must_use]
pub fn personal_b830c82_source_verification_schema_registrations(
) -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRY: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
                schema_version: "homewalk-source-verification-personal-b830c82-v1",
                validator_manifest_sha256: Sha256::digest(PERSONAL_B830C82_MANIFEST).into(),
                validator: validate_personal_b830c82_verification_payload,
                ..personal_source_verification_schema_registrations()[0]
            }]
        });
    REGISTRY.as_slice()
}

fn validate_personal_b830c82_verification_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Verification, limits)?;
    decode_personal_b830c82_source_verification(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

/// Separately selected personal assertion registry; this installs no runtime scope.
#[must_use]
pub fn personal_source_verification_schema_registrations(
) -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRY: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
                schema_version: "homewalk-source-verification-personal-3def75f-v1",
                descriptor_sha256: Sha256::digest(PERSONAL_DESCRIPTOR).into(),
                validator_manifest_sha256: Sha256::digest(PERSONAL_MANIFEST).into(),
                validator: validate_personal_verification_payload,
                ..app_source_verification_schema_registrations()[0]
            }]
        });
    REGISTRY.as_slice()
}

fn validate_personal_verification_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Verification, limits)?;
    decode_personal_source_verification(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

/// Separately selected 2271d48 app registry with the unchanged canonical message
/// descriptor. Original registry/receipt identities and source roles stay fixed.
#[must_use]
pub fn app_2271d48_source_verification_schema_registrations(
) -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRY: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
                schema_version: "homewalk-source-verification-2271d48-v1",
                validator_manifest_sha256: Sha256::digest(APP_2271D48_MANIFEST).into(),
                validator: validate_app_2271d48_verification_payload,
                ..app_source_verification_schema_registrations()[0]
            }]
        });
    REGISTRY.as_slice()
}

/// Independently selected unsigned app BRIDGE profile; existing receipts and
/// registries retain their original descriptor and validator identities.
#[must_use]
pub fn app_source_verification_schema_registrations() -> &'static [EventSchemaRegistration<'static>]
{
    static REGISTRY: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
                event_type: "engram.homewalk.source.verification.recorded",
                payload_type_url: "type.googleapis.com/engram.v1.HomewalkSourceVerification",
                schema_version: "homewalk-source-verification-8f16d1b-v1",
                descriptor_sha256: Sha256::digest(INGEST_DESCRIPTOR).into(),
                validator_manifest_sha256: Sha256::digest(APP_MANIFEST).into(),
                validator: validate_app_verification_payload,
            }]
        });
    REGISTRY.as_slice()
}

/// Separately selected one-entry aa9 BRIDGE profile. Neither historical source
/// registry nor its receipt identity changes when this profile is available.
#[must_use]
pub fn aa9_source_verification_schema_registrations() -> &'static [EventSchemaRegistration<'static>]
{
    static REGISTRY: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| {
            [EventSchemaRegistration {
                event_type: "engram.homewalk.source.verification.recorded",
                payload_type_url: "type.googleapis.com/engram.v1.HomewalkSourceVerification",
                schema_version: "homewalk-source-verification-aa9aad6-v1",
                descriptor_sha256: Sha256::digest(INGEST_DESCRIPTOR).into(),
                validator_manifest_sha256: Sha256::digest(AA9_MANIFEST).into(),
                validator: validate_aa9_verification_payload,
            }]
        });
    REGISTRY.as_slice()
}

/// Closed additive source registry. Keep this separate from legacy robot routes
/// whose registration does not enforce Homewalk's HUMAN/MODEL role boundary.
#[must_use]
pub fn source_schema_registrations() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRY: std::sync::LazyLock<[EventSchemaRegistration<'static>; 5]> =
        std::sync::LazyLock::new(|| {
            [
                crate::event::evidence_object_schema_registration(),
                candidate_batch_schema_registration(),
                review_schema_registration(),
                candidate_assessment_schema_registration(),
                source_verification_schema_registration(),
            ]
        });
    REGISTRY.as_slice()
}

/// Additive typed MODEL candidate registration; old VLM Struct semantics remain intact.
#[must_use]
pub fn candidate_batch_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: "engram.homewalk.candidates.proposed",
        payload_type_url: "type.googleapis.com/engram.v1.HomewalkCandidateBatch",
        schema_version: "homewalk-candidates-v1",
        descriptor_sha256: Sha256::digest(DESCRIPTOR).into(),
        validator_manifest_sha256: Sha256::digest(MANIFEST).into(),
        validator: validate_candidate_payload,
    }
}

/// Additive typed HUMAN review registration, not source-role proof or Authority.
#[must_use]
pub fn review_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: "engram.homewalk.review.recorded",
        payload_type_url: "type.googleapis.com/engram.v1.HomewalkReviewReceipt",
        schema_version: "homewalk-review-v1",
        descriptor_sha256: Sha256::digest(DESCRIPTOR).into(),
        validator_manifest_sha256: Sha256::digest(MANIFEST).into(),
        validator: validate_review_payload,
    }
}

/// MODEL assessment shape only; model registration and source correlation are
/// separate owner checks. Never substitutes for HUMAN review or qualification.
#[must_use]
pub fn candidate_assessment_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: "engram.homewalk.candidate.assessed",
        payload_type_url: "type.googleapis.com/engram.v1.HomewalkCandidateAssessment",
        schema_version: "homewalk-assessment-v1",
        descriptor_sha256: Sha256::digest(INGEST_DESCRIPTOR).into(),
        validator_manifest_sha256: Sha256::digest(INGEST_MANIFEST).into(),
        validator: validate_assessment_payload,
    }
}

/// BRIDGE assertion shape only; not native verification execution or current
/// evidence access. Existing capture `EvidenceObject` semantics stay unchanged.
#[must_use]
pub fn source_verification_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: "engram.homewalk.source.verification.recorded",
        payload_type_url: "type.googleapis.com/engram.v1.HomewalkSourceVerification",
        schema_version: "homewalk-source-verification-v1",
        descriptor_sha256: Sha256::digest(INGEST_DESCRIPTOR).into(),
        validator_manifest_sha256: Sha256::digest(INGEST_MANIFEST).into(),
        validator: validate_verification_payload,
    }
}

fn validate_assessment_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Assessment, limits)?;
    decode_candidate_assessment(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

fn validate_verification_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Verification, limits)?;
    decode_source_verification(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

fn validate_aa9_verification_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Verification, limits)?;
    decode_aa9_source_verification(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

fn validate_app_verification_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Verification, limits)?;
    decode_app_source_verification(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

fn validate_app_2271d48_verification_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Verification, limits)?;
    decode_app_2271d48_source_verification(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

fn validate_candidate_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Batch, limits)?;
    decode_candidate_batch(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

fn validate_review_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight(wire, Kind::Review, limits)?;
    decode_review_receipt(wire)
        .map(|_| ())
        .map_err(|_| closed_error())
}

#[derive(Clone, Copy)]
enum Kind {
    PackedEnum,
    Assessment,
    Probability,
    Verification,
    Document,
    Member,
    Batch,
    Candidate,
    Review,
    Selection,
    Artifact,
    Version,
    Scalar,
    Interval,
    Timestamp,
}

fn closed_error() -> PayloadValidationError {
    PayloadValidationError::SchemaViolation("closed_homewalk_payload")
}

fn preflight(
    wire: &[u8],
    kind: Kind,
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    if wire.is_empty() || wire.len() > MAX_COMMAND_BYTES {
        return Err(closed_error());
    }
    scan(wire, kind, 1, &mut 0, limits)
}

// This closed, acyclic descriptor subset has no Struct escape hatch. Count
// every field occurrence and packed scalar item before allocating
// decoded messages; the new validator profile intentionally uses this stricter
// collection budget without changing any existing Event payload validator.
fn scan(
    mut wire: &[u8],
    kind: Kind,
    depth: usize,
    count: &mut usize,
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    if depth > limits.max_nesting_depth {
        return Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::NestingDepth,
            actual: depth,
            maximum: limits.max_nesting_depth,
        });
    }
    while !wire.is_empty() {
        count_item(count, limits)?;
        let key = decode_varint(&mut wire).map_err(|_| PayloadValidationError::Malformed)?;
        let tag = u32::try_from(key >> 3).map_err(|_| PayloadValidationError::Malformed)?;
        let (wire_type, child) = field(kind, tag).ok_or_else(closed_error)?;
        if key & 7 != wire_type {
            return Err(PayloadValidationError::Malformed);
        }
        if wire_type == 0 {
            decode_varint(&mut wire).map_err(|_| PayloadValidationError::Malformed)?;
        } else {
            let len = usize::try_from(
                decode_varint(&mut wire).map_err(|_| PayloadValidationError::Malformed)?,
            )
            .map_err(|_| PayloadValidationError::Malformed)?;
            let (value, tail) = wire
                .split_at_checked(len)
                .ok_or(PayloadValidationError::Malformed)?;
            wire = tail;
            match child {
                Some(Kind::PackedEnum) => {
                    let mut packed = value;
                    while !packed.is_empty() {
                        count_item(count, limits)?;
                        decode_varint(&mut packed)
                            .map_err(|_| PayloadValidationError::Malformed)?;
                    }
                }
                Some(child) => scan(value, child, depth + 1, count, limits)?,
                None => {}
            }
        }
    }
    Ok(())
}

fn count_item(
    count: &mut usize,
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    *count += 1;
    if *count > limits.max_collection_items {
        return Err(PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            actual: *count,
            maximum: limits.max_collection_items,
        });
    }
    Ok(())
}

fn field(kind: Kind, tag: u32) -> Option<(u64, Option<Kind>)> {
    match (kind, tag) {
        (Kind::Assessment, 12) | (Kind::Verification, 3 | 20) | (Kind::Artifact, 2) => {
            Some((2, Some(Kind::Version)))
        }
        (Kind::Assessment, 13)
        | (Kind::Document, 2)
        | (Kind::Member, 1)
        | (Kind::Candidate, 7)
        | (Kind::Review, 8) => Some((2, Some(Kind::Selection))),
        (Kind::Assessment, 14) => Some((2, Some(Kind::Probability))),
        (Kind::Verification, 8) => Some((2, Some(Kind::Document))),
        (Kind::Verification, 18) => Some((2, Some(Kind::Member))),
        (Kind::Verification, 19) => Some((2, Some(Kind::PackedEnum))),
        (Kind::Assessment, 9 | 10 | 15)
        | (Kind::Probability, 2 | 3)
        | (Kind::Verification, 5 | 7 | 17)
        | (Kind::Document, 1 | 4)
        | (Kind::Member, 4)
        | (Kind::Batch, 3)
        | (Kind::Candidate, 12)
        | (Kind::Review, 7 | 9)
        | (Kind::Selection, 2)
        | (Kind::Artifact, 1 | 3)
        | (Kind::Scalar, 5)
        | (Kind::Timestamp, 1 | 2) => Some((0, None)),
        (Kind::Assessment, 1..=8 | 11)
        | (Kind::Verification, 1 | 2 | 4 | 6 | 9..=16)
        | (Kind::Document, 3)
        | (Kind::Member, 2 | 3)
        | (Kind::Batch, 1 | 2 | 6)
        | (Kind::Candidate, 1..=4 | 11)
        | (Kind::Review, 1..=6 | 10..=12)
        | (Kind::Probability | Kind::Selection | Kind::Scalar, 1)
        | (Kind::Version, 1..=3) => Some((2, None)),
        (Kind::Batch, 4) => Some((2, Some(Kind::Candidate))),
        (Kind::Batch, 5) | (Kind::Candidate, 8..=10) => Some((2, Some(Kind::Artifact))),
        (Kind::Candidate, 5) => Some((2, Some(Kind::Scalar))),
        (Kind::Candidate, 6) => Some((2, Some(Kind::Interval))),
        (Kind::Interval, 1 | 2) => Some((2, Some(Kind::Timestamp))),
        _ => None,
    }
}
