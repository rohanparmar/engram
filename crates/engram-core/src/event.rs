//! Schema-stage validation and immutable-content semantics for EMP events.

use std::error::Error;
use std::fmt::{Debug, Display, Formatter};

use prost::Message;
use prost_types::{value::Kind, Struct, Timestamp, Value};
use sha2::{Digest, Sha256};

use crate::claim::MAX_VISIBILITY_GROUPS;
use crate::entity::MAX_SCOPE_VALUE_BYTES;
use crate::proto::{
    scalar_value, ActionOutcome, ActionOutcomeStatus, CorrectMemoryRequest, EventEnvelope,
    EvidenceObject, EvidenceReference, PrivacyClass, RetentionClass, RobotObservation,
};

/// Maximum encoded size of one decompressed `EventEnvelope`, in octets.
pub const MAX_EVENT_ENVELOPE_BYTES: usize = 1024 * 1024;
/// Maximum causal-parent identifiers admitted in one envelope.
pub const MAX_CAUSAL_PARENT_IDS: usize = 256;
/// Maximum evidence references admitted in one envelope.
pub const MAX_EVIDENCE_REFERENCES: usize = 256;
/// Maximum recursive metadata collection nodes admitted in one envelope.
pub const MAX_METADATA_NODES: usize = 4096;
/// Maximum recursive `Struct`/`ListValue` container depth.
pub const MAX_METADATA_NESTING_DEPTH: usize = 32;

const MAX_UNKNOWN_GROUP_NESTING_DEPTH: usize = 32;

const SCHEMA_ADMISSION_RECEIPT_FORMAT_VERSION: u8 = 1;
const SCHEMA_ENTRY_HASH_DOMAIN: &[u8] = b"ENGRAM\0SCHEMA_ENTRY\0V1\0";
const SCHEMA_REGISTRY_HASH_DOMAIN: &[u8] = b"ENGRAM\0SCHEMA_REGISTRY\0V1\0";
const ADMISSION_PROFILE_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-admission/draft-m1-001-profile.json"
));
const EVIDENCE_OBJECT_VALIDATOR_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/schema-registry/evidence-object-draft-0001-validator.json"
));
const CORRECTION_VALIDATOR_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/schema-registry/memory-correction-draft-0001-validator.json"
));
const ACTION_OUTCOME_VALIDATOR_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/schema-registry/action-outcome-draft-0001-validator.json"
));
const ROBOT_OBSERVATION_VALIDATOR_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/schema-registry/robot-observation-draft-0001-validator.json"
));
const MODEL_PROPOSAL_RUN_VALIDATOR_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/schema-registry/model-proposal-run-draft-0001-validator.json"
));

/// Exact event type used by the frozen M0-005 evidence fixture.
pub const EVIDENCE_OBJECT_EVENT_TYPE: &str = "engram.evidence.image.observed";
/// Exact payload type URL used by the frozen M0-005 evidence fixture.
pub const EVIDENCE_OBJECT_TYPE_URL: &str = "type.googleapis.com/engram.v1.EvidenceObject";
/// Exact schema version used by the frozen M0-005 evidence fixture.
pub const EVIDENCE_OBJECT_SCHEMA_VERSION: &str = "draft-0001";
/// SHA-256 of the Draft sequence-2 EMP descriptor set.
pub const EVIDENCE_OBJECT_DESCRIPTOR_SHA256: [u8; 32] = [
    0x03, 0xf8, 0x34, 0xfe, 0xe3, 0xf4, 0xa1, 0x73, 0x20, 0x7d, 0x46, 0x91, 0x21, 0x17, 0x03, 0xef,
    0xe8, 0xf1, 0x5b, 0xff, 0xc4, 0x6f, 0xf4, 0xaa, 0x90, 0x96, 0xab, 0x9b, 0x46, 0x5a, 0xa4, 0x16,
];

/// Internal-only placeholder Event type for the bounded Draft correction
/// candidate. This is not an approved public spelling or active source-policy
/// capability.
pub const CORRECTION_EVENT_TYPE: &str = "engram.memory.correction.recorded";
/// Existing Draft EMP request payload used by the internal candidate. This
/// does not release a public correction Event contract.
pub const CORRECTION_TYPE_URL: &str = "type.googleapis.com/engram.v1.CorrectMemoryRequest";
/// Internal candidate schema version; it is not a released EMP version.
pub const CORRECTION_SCHEMA_VERSION: &str = "draft-0001";
/// The correction payload is declared by the same frozen Draft EMP descriptor
/// set as the evidence payload.
pub const CORRECTION_DESCRIPTOR_SHA256: [u8; 32] = EVIDENCE_OBJECT_DESCRIPTOR_SHA256;

/// Exact event type used for canonical robot action outcomes.
pub const ACTION_OUTCOME_EVENT_TYPE: &str = "engram.action.outcome.recorded";
/// Exact payload type URL used for canonical robot action outcomes.
pub const ACTION_OUTCOME_TYPE_URL: &str = "type.googleapis.com/engram.v1.ActionOutcome";
/// Internal candidate schema version; it is not a released EMP version.
pub const ACTION_OUTCOME_SCHEMA_VERSION: &str = "draft-0001";
/// `ActionOutcome` is declared by the frozen Draft EMP descriptor set.
pub const ACTION_OUTCOME_DESCRIPTOR_SHA256: [u8; 32] = EVIDENCE_OBJECT_DESCRIPTOR_SHA256;

/// Exact event type used for canonical robot observations.
pub const ROBOT_OBSERVATION_EVENT_TYPE: &str = "engram.robot.observation.recorded";
/// Exact payload type URL used for canonical robot observations.
pub const ROBOT_OBSERVATION_TYPE_URL: &str = "type.googleapis.com/engram.v1.RobotObservation";
/// Internal candidate schema version; it is not a released EMP version.
pub const ROBOT_OBSERVATION_SCHEMA_VERSION: &str = "draft-0001";
/// SHA-256 of the exact Draft descriptor set containing `RobotObservation`.
pub const ROBOT_OBSERVATION_DESCRIPTOR_SHA256: [u8; 32] = [
    0x29, 0xe9, 0x69, 0xea, 0x1b, 0x8c, 0x7c, 0xc7, 0x84, 0xb3, 0xb6, 0x65, 0xd6, 0x51, 0x56, 0xbb,
    0x1c, 0x54, 0x20, 0x42, 0xcb, 0xe8, 0xa2, 0x02, 0x73, 0x73, 0xfb, 0xe9, 0xc5, 0x58, 0x04, 0xbd,
];

/// Internal-only Event type for one immutable model-proposal run receipt.
pub const MODEL_PROPOSAL_RUN_EVENT_TYPE: &str = "engram.model.proposal.recorded";
/// The bounded run receipt uses `google.protobuf.Struct` without releasing a new EMP message.
pub const MODEL_PROPOSAL_RUN_TYPE_URL: &str = "type.googleapis.com/google.protobuf.Struct";
/// Internal candidate schema version; it is not a released EMP version.
pub const MODEL_PROPOSAL_RUN_SCHEMA_VERSION: &str = "draft-0001";
/// The frozen Draft descriptor set already contains `google.protobuf.Struct`.
pub const MODEL_PROPOSAL_RUN_DESCRIPTOR_SHA256: [u8; 32] = EVIDENCE_OBJECT_DESCRIPTOR_SHA256;

const MAX_CORRECTION_REASON_BYTES: usize = 4096;
const MAX_OUTCOME_EFFECTS: usize = 256;
const MAX_OUTCOME_EVIDENCE: usize = 256;
const MAX_OUTCOME_FAILURE_CODES: usize = 256;
const MAX_OUTCOME_TEXT_BYTES: usize = 256;
const MAX_HUMAN_CORRECTION_BYTES: usize = 4096;
const MAX_OBSERVATION_TYPE_BYTES: usize = 128;
const MAX_OBSERVATION_ENCODING_BYTES: usize = 128;
const MAX_OBSERVATION_VALUE_BYTES: usize = 64 * 1024;

const MIN_TIMESTAMP_SECONDS: i64 = -62_135_596_800;
const MAX_TIMESTAMP_SECONDS: i64 = 253_402_300_799;

/// Resource limits an exact schema validator must enforce while decoding a payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PayloadResourceLimits {
    /// Maximum recursive message/container depth.
    pub max_nesting_depth: usize,
    /// Maximum repeated/map/container nodes.
    pub max_collection_items: usize,
}

/// Default resource limits supplied to registered payload validators.
pub const DEFAULT_PAYLOAD_RESOURCE_LIMITS: PayloadResourceLimits = PayloadResourceLimits {
    max_nesting_depth: MAX_METADATA_NESTING_DEPTH,
    max_collection_items: MAX_METADATA_NODES,
};

/// Exact event-to-payload schema mapping requested during validation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct EventSchemaKey<'a> {
    /// Registered event semantic type.
    pub event_type: &'a str,
    /// Exact `google.protobuf.Any.type_url`.
    pub payload_type_url: &'a str,
    /// Exact payload schema version.
    pub schema_version: &'a str,
}

impl Debug for EventSchemaKey<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EventSchemaKey")
            .field("event_type_bytes", &self.event_type.len())
            .field("payload_type_url_bytes", &self.payload_type_url.len())
            .field("schema_version_bytes", &self.schema_version.len())
            .finish_non_exhaustive()
    }
}

impl EventSchemaKey<'_> {
    fn to_owned(self) -> OwnedEventSchemaKey {
        OwnedEventSchemaKey {
            event_type: self.event_type.to_owned(),
            payload_type_url: self.payload_type_url.to_owned(),
            schema_version: self.schema_version.to_owned(),
        }
    }
}

/// Owned event-to-payload schema key carried by typed errors.
///
/// The exact strings remain available for programmatic recovery and
/// quarantine routing, but its `Debug` representation is intentionally
/// bounded and redacted so attacker-controlled keys cannot forge log lines or
/// create high-cardinality diagnostics.
#[derive(Clone, PartialEq, Eq)]
pub struct OwnedEventSchemaKey {
    /// Registered event semantic type.
    pub event_type: String,
    /// Exact payload type URL.
    pub payload_type_url: String,
    /// Exact schema version.
    pub schema_version: String,
}

impl Debug for OwnedEventSchemaKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OwnedEventSchemaKey")
            .field("event_type_bytes", &self.event_type.len())
            .field("payload_type_url_bytes", &self.payload_type_url.len())
            .field("schema_version_bytes", &self.schema_version.len())
            .finish_non_exhaustive()
    }
}

/// Payload resource whose registered validator rejected input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadResource {
    /// Recursive message/container nesting.
    NestingDepth,
    /// Repeated, map, or container item count.
    CollectionItems,
}

/// Stable failures returned by an exact registered payload validator.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PayloadValidationError {
    /// Payload bytes cannot be decoded as the registered schema.
    Malformed,
    /// Decoding succeeded but a schema rule failed; the code is non-sensitive.
    SchemaViolation(&'static str),
    /// Descriptor-aware decoding exceeded its supplied resource policy.
    ResourceLimit {
        /// Limited payload resource.
        resource: PayloadResource,
        /// Observed value.
        actual: usize,
        /// Allowed maximum.
        maximum: usize,
    },
}

impl Display for PayloadValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed => formatter.write_str("payload is malformed for registered schema"),
            Self::SchemaViolation(code) => write!(formatter, "payload schema violation: {code}"),
            Self::ResourceLimit {
                resource,
                actual,
                maximum,
            } => write!(
                formatter,
                "payload {resource:?} is {actual}; maximum is {maximum}"
            ),
        }
    }
}

impl Error for PayloadValidationError {}

/// Function used by a static event-schema registration.
pub type PayloadValidator =
    fn(payload: &[u8], limits: PayloadResourceLimits) -> Result<(), PayloadValidationError>;

/// Explicit event-type to payload-schema registration.
///
/// The Draft wire `SchemaRegistryEntry` carries the same three key strings;
/// this runtime form additionally attaches the executable bounded validator.
#[derive(Clone, Copy)]
pub struct EventSchemaRegistration<'a> {
    /// Registered event semantic type.
    pub event_type: &'a str,
    /// Exact `Any.type_url`.
    pub payload_type_url: &'a str,
    /// Exact payload schema version.
    pub schema_version: &'a str,
    /// SHA-256 of the exact descriptor set used to decode this payload.
    pub descriptor_sha256: [u8; 32],
    /// SHA-256 of the immutable ordered validator/version/configuration manifest.
    pub validator_manifest_sha256: [u8; 32],
    /// Descriptor-aware bounded payload validator.
    pub validator: PayloadValidator,
}

impl Debug for EventSchemaRegistration<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EventSchemaRegistration")
            .field("event_type_bytes", &self.event_type.len())
            .field("payload_type_url_bytes", &self.payload_type_url.len())
            .field("schema_version_bytes", &self.schema_version.len())
            .field("descriptor_sha256", &"<redacted>")
            .field("validator_manifest_sha256", &"<redacted>")
            .field("validator", &"<function>")
            .finish_non_exhaustive()
    }
}

/// Provenance field that made a schema-admission configuration invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemaProvenanceField {
    /// Exact schema descriptor digest.
    DescriptorSha256,
    /// Ordered validator manifest digest.
    ValidatorManifestSha256,
}

/// Failures found while compiling one immutable schema-admission snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SchemaAdmissionConfigError {
    /// A registration key is empty or has forbidden surrounding ASCII whitespace.
    InvalidSchemaKey(OwnedEventSchemaKey),
    /// A registration uses the all-zero sentinel instead of an artifact digest.
    MissingProvenance {
        /// Exact key, redacted by default formatting.
        schema: OwnedEventSchemaKey,
        /// Missing artifact identity.
        field: SchemaProvenanceField,
    },
    /// More than one registration claims one exact schema key.
    DuplicateRegistration(OwnedEventSchemaKey),
}

impl Display for SchemaAdmissionConfigError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSchemaKey(_) => formatter.write_str("schema registration key is invalid"),
            Self::MissingProvenance { field, .. } => {
                write!(formatter, "schema registration lacks {field:?}")
            }
            Self::DuplicateRegistration(_) => {
                formatter.write_str("schema registration key is duplicated")
            }
        }
    }
}

impl Error for SchemaAdmissionConfigError {}

/// Fixed schema-stage provenance produced only after successful validation.
///
/// Every digest is SHA-256 over an immutable artifact or a domain-separated
/// manifest projection. The receipt deliberately excludes integrity, source
/// trust, authorization, and durable-append results owned by later stages.
#[derive(PartialEq, Eq)]
pub struct SchemaAdmissionReceipt {
    format_version: u8,
    admission_profile_sha256: [u8; 32],
    registry_snapshot_sha256: [u8; 32],
    schema_entry_sha256: [u8; 32],
    descriptor_sha256: [u8; 32],
    validator_manifest_sha256: [u8; 32],
}

impl Debug for SchemaAdmissionReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SchemaAdmissionReceipt")
            .field("format_version", &self.format_version)
            .field("admission_profile_sha256", &"<redacted>")
            .field("registry_snapshot_sha256", &"<redacted>")
            .field("schema_entry_sha256", &"<redacted>")
            .field("descriptor_sha256", &"<redacted>")
            .field("validator_manifest_sha256", &"<redacted>")
            .finish()
    }
}

impl SchemaAdmissionReceipt {
    /// Receipt format revision.
    #[must_use]
    pub const fn format_version(&self) -> u8 {
        self.format_version
    }

    /// SHA-256 of the exact outer admission-profile manifest.
    #[must_use]
    pub const fn admission_profile_sha256(&self) -> &[u8; 32] {
        &self.admission_profile_sha256
    }

    /// SHA-256 of the sorted immutable schema-entry snapshot.
    #[must_use]
    pub const fn registry_snapshot_sha256(&self) -> &[u8; 32] {
        &self.registry_snapshot_sha256
    }

    /// SHA-256 of the exact selected schema entry.
    #[must_use]
    pub const fn schema_entry_sha256(&self) -> &[u8; 32] {
        &self.schema_entry_sha256
    }

    /// SHA-256 of the exact descriptor set used for payload decoding.
    #[must_use]
    pub const fn descriptor_sha256(&self) -> &[u8; 32] {
        &self.descriptor_sha256
    }

    /// SHA-256 of the ordered validator/version/configuration manifest.
    #[must_use]
    pub const fn validator_manifest_sha256(&self) -> &[u8; 32] {
        &self.validator_manifest_sha256
    }
}

/// Compiled immutable schema snapshot and the M1-001 admission workflow.
///
/// Construction rejects invalid provenance and duplicate exact keys once.
/// Successful decode or owned validation returns the typed event, exact wire,
/// and fixed declared-artifact provenance together.
pub struct SchemaAdmission<'a> {
    registrations: &'a [EventSchemaRegistration<'a>],
    admission_profile_sha256: [u8; 32],
    registry_snapshot_sha256: [u8; 32],
}

impl Debug for SchemaAdmission<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SchemaAdmission")
            .field("registration_count", &self.registrations.len())
            .field("admission_profile_sha256", &"<redacted>")
            .field("registry_snapshot_sha256", &"<redacted>")
            .finish()
    }
}

impl<'a> SchemaAdmission<'a> {
    /// Compiles one immutable in-process schema snapshot.
    ///
    /// # Errors
    ///
    /// Returns [`SchemaAdmissionConfigError`] for invalid keys, missing
    /// provenance digests, or duplicate exact registrations.
    pub fn new(
        registrations: &'a [EventSchemaRegistration<'a>],
    ) -> Result<Self, SchemaAdmissionConfigError> {
        let mut entry_hashes = Vec::with_capacity(registrations.len());
        for (index, registration) in registrations.iter().enumerate() {
            let key = registration.key();
            if !valid_registration_text(key.event_type)
                || !valid_registration_text(key.payload_type_url)
                || !valid_registration_text(key.schema_version)
            {
                return Err(SchemaAdmissionConfigError::InvalidSchemaKey(key.to_owned()));
            }
            if registration.descriptor_sha256 == [0; 32] {
                return Err(SchemaAdmissionConfigError::MissingProvenance {
                    schema: key.to_owned(),
                    field: SchemaProvenanceField::DescriptorSha256,
                });
            }
            if registration.validator_manifest_sha256 == [0; 32] {
                return Err(SchemaAdmissionConfigError::MissingProvenance {
                    schema: key.to_owned(),
                    field: SchemaProvenanceField::ValidatorManifestSha256,
                });
            }
            if registrations[..index]
                .iter()
                .any(|candidate| candidate.key() == key)
            {
                return Err(SchemaAdmissionConfigError::DuplicateRegistration(
                    key.to_owned(),
                ));
            }
            entry_hashes.push(schema_entry_sha256(registration));
        }
        entry_hashes.sort_unstable();
        let registry_snapshot_sha256 = registry_snapshot_sha256(&entry_hashes);
        Ok(Self {
            registrations,
            admission_profile_sha256: sha256(ADMISSION_PROFILE_MANIFEST),
            registry_snapshot_sha256,
        })
    }

    /// Decodes exact wire through the schema-validation stage.
    ///
    /// # Errors
    ///
    /// Returns [`EventValidationError`] for wire, resource, structural,
    /// registry, or registered-payload validation failure.
    pub fn decode(
        &self,
        wire: &[u8],
    ) -> Result<SchemaValidatedEventEnvelope, EventValidationError> {
        validate_size(wire.len())?;
        preflight_envelope_wire(wire)?;
        let event = EventEnvelope::decode(wire)
            .map_err(|_| EventValidationError::DecodeFailed(WireViolation::ProstDecode))?;
        validate_collection_limits(&event)?;
        let schema_receipt = validate_fields(&event, self)?;
        Ok(SchemaValidatedEventEnvelope {
            original_wire: wire.into(),
            event,
            schema_receipt,
        })
    }

    /// Validates an owned typed event and retains its first exact encoding.
    ///
    /// # Errors
    ///
    /// Returns [`EventValidationError`] for size, resource, structural,
    /// registry, or registered-payload validation failure.
    pub fn validate(
        &self,
        event: EventEnvelope,
    ) -> Result<SchemaValidatedEventEnvelope, EventValidationError> {
        // Guard caller-constructed recursive values before Prost walks them.
        // A successful value then converges through the same wire admission
        // profile as an inbound event, so its receipt describes one real path.
        validate_collection_limits(&event)?;
        validate_size(event.encoded_len())?;
        let original_wire = event.encode_to_vec();
        drop(event);
        self.decode(&original_wire)
    }

    /// Validates a borrowed typed event without producing transferable proof.
    ///
    /// A borrowed event can be mutated after this call. Use [`Self::validate`]
    /// when the schema receipt, typed event, and exact first encoding must stay
    /// associated.
    ///
    /// # Errors
    ///
    /// Returns [`EventValidationError`] for size, resource, structural,
    /// registry, or registered-payload validation failure.
    pub fn validate_event(&self, event: &EventEnvelope) -> Result<(), EventValidationError> {
        self.validate_event_with_receipt(event).map(|_| ())
    }

    fn validate_event_with_receipt(
        &self,
        event: &EventEnvelope,
    ) -> Result<SchemaAdmissionReceipt, EventValidationError> {
        validate_collection_limits(event)?;
        validate_size(event.encoded_len())?;
        validate_fields(event, self)
    }

    fn validate_payload(
        &self,
        schema: EventSchemaKey<'_>,
        payload: &[u8],
        limits: PayloadResourceLimits,
    ) -> Result<SchemaAdmissionReceipt, EventValidationError> {
        let Some(registration) = self
            .registrations
            .iter()
            .find(|registration| registration.key() == schema)
        else {
            return Err(EventValidationError::UnregisteredSchema(schema.to_owned()));
        };
        (registration.validator)(payload, limits).map_err(|source| {
            EventValidationError::InvalidPayload {
                schema: schema.to_owned(),
                source,
            }
        })?;
        Ok(SchemaAdmissionReceipt {
            format_version: SCHEMA_ADMISSION_RECEIPT_FORMAT_VERSION,
            admission_profile_sha256: self.admission_profile_sha256,
            registry_snapshot_sha256: self.registry_snapshot_sha256,
            schema_entry_sha256: schema_entry_sha256(registration),
            descriptor_sha256: registration.descriptor_sha256,
            validator_manifest_sha256: registration.validator_manifest_sha256,
        })
    }
}

impl EventSchemaRegistration<'_> {
    fn key(&self) -> EventSchemaKey<'_> {
        EventSchemaKey {
            event_type: self.event_type,
            payload_type_url: self.payload_type_url,
            schema_version: self.schema_version,
        }
    }
}

/// A structurally and payload-schema-validated event plus its exact wire bytes.
///
/// This type is intentionally **not** named an admitted or trusted envelope.
/// Hash/signature/source-profile verification and durable append remain later
/// stages. Its custom `Debug` representation never prints raw wire, payload,
/// identifiers, or decoded event fields.
///
/// Its schema receipt identifies the immutable admission profile, registry
/// snapshot, descriptor, and validator manifest used at this stage. It carries
/// no integrity-profile, source-trust, authorization, or durable-append result.
pub struct SchemaValidatedEventEnvelope {
    original_wire: Box<[u8]>,
    event: EventEnvelope,
    schema_receipt: SchemaAdmissionReceipt,
}

impl Debug for SchemaValidatedEventEnvelope {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SchemaValidatedEventEnvelope")
            .field("wire_len", &self.original_wire.len())
            .field("event", &"<redacted>")
            .field("schema_receipt", &"<redacted>")
            .finish()
    }
}

impl SchemaValidatedEventEnvelope {
    /// Returns exact bytes retained for storage or lossless forwarding.
    #[must_use]
    pub fn original_wire(&self) -> &[u8] {
        &self.original_wire
    }

    /// Returns the schema-validated typed view.
    #[must_use]
    pub const fn event(&self) -> &EventEnvelope {
        &self.event
    }

    /// Returns immutable provenance for the completed schema-validation stage.
    #[must_use]
    pub const fn schema_receipt(&self) -> &SchemaAdmissionReceipt {
        &self.schema_receipt
    }

    /// Leaves the schema-validated type state and returns its ordinary parts.
    ///
    /// The returned `EventEnvelope` can be mutated and the raw bytes can be
    /// separated, so callers must not treat either value as still validated or
    /// immutable. Any mutation requires validation and integrity metadata again.
    #[must_use]
    pub fn into_unvalidated_parts(self) -> (EventEnvelope, Box<[u8]>) {
        (self.event, self.original_wire)
    }
}

/// Typed envelope field used by structural errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventField {
    EventId,
    TenantId,
    SiteId,
    SourceActorId,
    RobotId,
    RobotBootId,
    ObservedAt,
    RecordedAt,
    HybridLogicalClock,
    EventType,
    SchemaVersion,
    Payload,
    PayloadTypeUrl,
    TraceId,
    ContentHash,
    PrivacyClass,
    RetentionClass,
}

impl Display for EventField {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::EventId => "event_id",
            Self::TenantId => "tenant_id",
            Self::SiteId => "site_id",
            Self::SourceActorId => "source_actor_id",
            Self::RobotId => "robot_id",
            Self::RobotBootId => "robot_boot_id",
            Self::ObservedAt => "observed_at",
            Self::RecordedAt => "recorded_at",
            Self::HybridLogicalClock => "hlc",
            Self::EventType => "event_type",
            Self::SchemaVersion => "schema_version",
            Self::Payload => "payload",
            Self::PayloadTypeUrl => "payload.type_url",
            Self::TraceId => "trace_id",
            Self::ContentHash => "content_hash",
            Self::PrivacyClass => "privacy_class",
            Self::RetentionClass => "retention_class",
        })
    }
}

/// Bounded envelope collection/resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeResource {
    CausalParentIds,
    EvidenceReferences,
    MetadataNodes,
    MetadataNestingDepth,
    UnknownGroupNestingDepth,
}

/// Structural signature failure before M1-002 cryptographic verification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureViolation {
    ContentHashRequired,
    Algorithm,
    KeyId,
    Value,
    SignedAt,
}

/// Evidence-reference structural failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceViolation {
    InvalidEvidenceId,
    EndTimeWithoutStart,
    InvalidStartTime,
    InvalidEndTime,
    EndTimeBeforeStart,
    EndFrameWithoutStart,
    EndFrameBeforeStart,
    ConflictingRegions,
    InvalidRegion2d,
    InvalidRegion3d,
    InvalidRegion3dCoordinateFrame,
    InvalidCoordinateFrame,
    ConflictingCoordinateFrames,
}

/// Stable malformed-wire reason without embedding raw decoder input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireViolation {
    TruncatedVarint,
    OverflowingVarint,
    FieldTagOverflow,
    ZeroFieldTag,
    LengthOverflow,
    TruncatedField,
    LengthDoesNotFitUsize,
    MismatchedEndGroupTag,
    UnexpectedEndGroup,
    UnknownWireType,
    ProstDecode,
}

/// Stable failures returned by schema-stage event validation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EventValidationError {
    InvalidSchemaRegistry(SchemaAdmissionConfigError),
    EnvelopeTooLarge {
        actual: usize,
        maximum: usize,
    },
    DecodeFailed(WireViolation),
    ResourceLimit {
        resource: EnvelopeResource,
        actual: usize,
        maximum: usize,
    },
    MissingField(EventField),
    InvalidText(EventField),
    InvalidUuidV7(EventField),
    InvalidCausalParentId {
        index: usize,
    },
    IncompleteRobotIdentity,
    InvalidTimestamp(EventField),
    InvalidHybridLogicalClock,
    SelfCausalParent,
    NonCanonicalCausalParents,
    InvalidTraceId,
    InvalidContentHash,
    InvalidSignature(SignatureViolation),
    InvalidClassification(EventField),
    InvalidEvidenceReference {
        index: usize,
        violation: EvidenceViolation,
    },
    UnregisteredSchema(OwnedEventSchemaKey),
    InvalidPayload {
        schema: OwnedEventSchemaKey,
        source: PayloadValidationError,
    },
}

impl Display for EventValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSchemaRegistry(source) => {
                write!(
                    formatter,
                    "schema registry configuration is invalid: {source}"
                )
            }
            Self::EnvelopeTooLarge { actual, maximum } => write!(
                formatter,
                "event envelope is {actual} bytes; maximum is {maximum}"
            ),
            Self::DecodeFailed(violation) => {
                write!(formatter, "event Protobuf is malformed: {violation:?}")
            }
            Self::ResourceLimit {
                resource,
                actual,
                maximum,
            } => write!(
                formatter,
                "event {resource:?} is {actual}; maximum is {maximum}"
            ),
            Self::MissingField(field) => write!(formatter, "required field is missing: {field}"),
            Self::InvalidText(field) => {
                write!(formatter, "field has noncanonical whitespace: {field}")
            }
            Self::InvalidUuidV7(field) => write!(formatter, "field is not UUIDv7: {field}"),
            Self::InvalidCausalParentId { index } => {
                write!(formatter, "causal_parent_ids[{index}] is not UUIDv7")
            }
            Self::IncompleteRobotIdentity => formatter
                .write_str("robot_id, robot_boot_id, and source_sequence must be present together"),
            Self::InvalidTimestamp(field) => write!(formatter, "timestamp is invalid: {field}"),
            Self::InvalidHybridLogicalClock => formatter.write_str("hlc.node_id is empty"),
            Self::SelfCausalParent => formatter.write_str("event is its own causal parent"),
            Self::NonCanonicalCausalParents => formatter
                .write_str("causal_parent_ids are duplicated or not lexicographically increasing"),
            Self::InvalidTraceId => {
                formatter.write_str("trace_id is not exactly 16 non-zero bytes")
            }
            Self::InvalidContentHash => {
                formatter.write_str("content_hash is neither empty nor 32 bytes")
            }
            Self::InvalidSignature(violation) => {
                write!(
                    formatter,
                    "signature is structurally invalid: {violation:?}"
                )
            }
            Self::InvalidClassification(field) => {
                write!(
                    formatter,
                    "classification is unknown or unspecified: {field}"
                )
            }
            Self::InvalidEvidenceReference { index, violation } => {
                write!(
                    formatter,
                    "evidence_refs[{index}] is invalid: {violation:?}"
                )
            }
            Self::UnregisteredSchema(_) => {
                formatter.write_str("event/payload schema is unregistered")
            }
            Self::InvalidPayload { source, .. } => {
                write!(formatter, "payload failed registered schema: {source}")
            }
        }
    }
}

impl Error for EventValidationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidSchemaRegistry(source) => Some(source),
            Self::InvalidPayload { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Decodes and validates one wire envelope through the payload-schema stage.
///
/// The raw size and allocation-amplifying outer collections/metadata are
/// preflighted without allocation before Prost decode. The exact raw bytes are
/// retained. Success does not verify hash, signature, source trust, or append.
///
/// # Errors
///
/// Returns [`EventValidationError`] for wire, resource, structural, registry,
/// or registered-payload validation failure.
pub fn decode_and_validate<'a>(
    wire: &[u8],
    registry: &'a [EventSchemaRegistration<'a>],
) -> Result<SchemaValidatedEventEnvelope, EventValidationError> {
    SchemaAdmission::new(registry)
        .map_err(EventValidationError::InvalidSchemaRegistry)?
        .decode(wire)
}

/// Validates a newly constructed typed event through the payload-schema stage.
///
/// Use [`decode_and_validate`] at a wire boundary to preflight allocations and
/// retain unknown-bearing original bytes.
///
/// # Errors
///
/// Returns [`EventValidationError`] for size, resource, structural, registry,
/// or registered-payload validation failure.
pub fn validate_event<'a>(
    event: &EventEnvelope,
    registry: &'a [EventSchemaRegistration<'a>],
) -> Result<(), EventValidationError> {
    SchemaAdmission::new(registry)
        .map_err(EventValidationError::InvalidSchemaRegistry)?
        .validate_event(event)
}

/// Returns the field projection proposed for content canonicalizers.
///
/// Fields 1–17 and 20–21 remain unchanged. Fields 18 `content_hash` and 19
/// `signature` are cleared. This is field membership only; the Draft RFC and
/// M1-002 still govern whether and how bytes become canonical.
#[must_use]
pub fn immutable_content_projection(event: &EventEnvelope) -> EventEnvelope {
    let mut content = event.clone();
    content.content_hash.clear();
    content.signature = None;
    content
}

/// Returns the shared bounded registration for the frozen evidence payload.
#[must_use]
pub fn evidence_object_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: EVIDENCE_OBJECT_EVENT_TYPE,
        payload_type_url: EVIDENCE_OBJECT_TYPE_URL,
        schema_version: EVIDENCE_OBJECT_SCHEMA_VERSION,
        descriptor_sha256: EVIDENCE_OBJECT_DESCRIPTOR_SHA256,
        validator_manifest_sha256: sha256(EVIDENCE_OBJECT_VALIDATOR_MANIFEST),
        validator: validate_evidence_object_payload,
    }
}

/// Returns the bounded internal Draft registration for candidate validation.
/// Constructing it does not activate a production registry or source policy.
#[must_use]
pub fn correction_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: CORRECTION_EVENT_TYPE,
        payload_type_url: CORRECTION_TYPE_URL,
        schema_version: CORRECTION_SCHEMA_VERSION,
        descriptor_sha256: CORRECTION_DESCRIPTOR_SHA256,
        validator_manifest_sha256: sha256(CORRECTION_VALIDATOR_MANIFEST),
        validator: validate_correction_payload,
    }
}

/// Returns the bounded internal Draft registration for canonical action outcomes.
#[must_use]
pub fn action_outcome_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: ACTION_OUTCOME_EVENT_TYPE,
        payload_type_url: ACTION_OUTCOME_TYPE_URL,
        schema_version: ACTION_OUTCOME_SCHEMA_VERSION,
        descriptor_sha256: ACTION_OUTCOME_DESCRIPTOR_SHA256,
        validator_manifest_sha256: sha256(ACTION_OUTCOME_VALIDATOR_MANIFEST),
        validator: validate_action_outcome_payload,
    }
}

/// Returns the bounded internal Draft registration for canonical robot observations.
#[must_use]
pub fn robot_observation_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: ROBOT_OBSERVATION_EVENT_TYPE,
        payload_type_url: ROBOT_OBSERVATION_TYPE_URL,
        schema_version: ROBOT_OBSERVATION_SCHEMA_VERSION,
        descriptor_sha256: ROBOT_OBSERVATION_DESCRIPTOR_SHA256,
        validator_manifest_sha256: sha256(ROBOT_OBSERVATION_VALIDATOR_MANIFEST),
        validator: validate_robot_observation_payload,
    }
}

/// Returns the bounded internal Draft registration for model-proposal run receipts.
#[must_use]
pub fn model_proposal_run_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: MODEL_PROPOSAL_RUN_EVENT_TYPE,
        payload_type_url: MODEL_PROPOSAL_RUN_TYPE_URL,
        schema_version: MODEL_PROPOSAL_RUN_SCHEMA_VERSION,
        descriptor_sha256: MODEL_PROPOSAL_RUN_DESCRIPTOR_SHA256,
        validator_manifest_sha256: sha256(MODEL_PROPOSAL_RUN_VALIDATOR_MANIFEST),
        validator: validate_model_proposal_run_payload,
    }
}

/// Validates the compact, exact model-run receipt carried by proposal Events.
///
/// # Errors
///
/// Rejects malformed or recursively unbounded Structs, unknown/missing fields,
/// noncanonical counters, invalid JSON subreceipts, or unbounded tokens.
pub fn validate_model_proposal_run_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    const FIELDS: [&str; 16] = [
        "cache_status",
        "calibration_domain",
        "completion_tokens",
        "contract_version",
        "cost_microusd",
        "disposition",
        "domain_policy_epoch",
        "domain_policy_sha256",
        "latency_us",
        "media_units",
        "prompt_template_id",
        "prompt_tokens",
        "proposal_batch_json",
        "safety_filters_json",
        "sampling_parameters_json",
        "serving_runtime",
    ];
    let mut budget = WireBudget::new(limits.max_collection_items, limits.max_nesting_depth);
    scan_struct(wire, 1, &mut budget).map_err(payload_preflight_error)?;
    let payload = Struct::decode(wire).map_err(|_| PayloadValidationError::Malformed)?;
    if payload.fields.len() != FIELDS.len()
        || FIELDS
            .iter()
            .any(|field| !payload.fields.contains_key(*field))
    {
        return Err(PayloadValidationError::SchemaViolation(
            "model_run_fields_must_be_exact",
        ));
    }
    let string = |field| {
        payload
            .fields
            .get(field)
            .and_then(|value| value.kind.as_ref())
            .and_then(|kind| match kind {
                Kind::StringValue(value) => Some(value.as_str()),
                _ => None,
            })
            .ok_or(PayloadValidationError::SchemaViolation(
                "model_run_string_field_required",
            ))
    };
    if string("contract_version")? != "engram.model-proposal-run/v1"
        || !valid_model_run_token(string("calibration_domain")?, 128)
        || !valid_model_run_token(string("serving_runtime")?, 256)
        || !valid_model_run_token(string("prompt_template_id")?, 256)
        || !valid_model_run_token(string("cache_status")?, 32)
        || !matches!(
            string("disposition")?,
            "PROPOSED" | "QUARANTINED_CALIBRATION_DOMAIN" | "QUARANTINED_PRIVACY_DOMAIN"
        )
    {
        return Err(PayloadValidationError::SchemaViolation(
            "invalid_model_run_identity",
        ));
    }
    for field in [
        "domain_policy_epoch",
        "latency_us",
        "cost_microusd",
        "prompt_tokens",
        "completion_tokens",
        "media_units",
    ] {
        if !canonical_u64(string(field)?) {
            return Err(PayloadValidationError::SchemaViolation(
                "invalid_model_run_counter",
            ));
        }
    }
    if !valid_model_run_policy_receipt(
        string("domain_policy_epoch")?,
        string("domain_policy_sha256")?,
    ) {
        return Err(PayloadValidationError::SchemaViolation(
            "invalid_model_run_policy_receipt",
        ));
    }
    let batch = string("proposal_batch_json")?;
    if !valid_model_run_json_object(batch, MAX_EVENT_ENVELOPE_BYTES, None) {
        return Err(PayloadValidationError::SchemaViolation(
            "invalid_model_proposal_batch",
        ));
    }
    for field in ["sampling_parameters_json", "safety_filters_json"] {
        if !valid_model_run_json_object(string(field)?, 4096, Some(256)) {
            return Err(PayloadValidationError::SchemaViolation(
                "invalid_model_run_json_receipt",
            ));
        }
    }
    Ok(())
}

fn canonical_u64(value: &str) -> bool {
    !value.is_empty()
        && (value == "0" || !value.starts_with('0'))
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<u64>().is_ok()
}

fn valid_model_run_policy_receipt(epoch: &str, sha256: &str) -> bool {
    epoch != "0" && valid_model_run_sha256(sha256)
}

fn valid_model_run_json_object(
    value: &str,
    maximum: usize,
    maximum_properties: Option<usize>,
) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && matches!(
            serde_json::from_str::<serde_json::Value>(value),
            Ok(serde_json::Value::Object(object))
                if maximum_properties.is_none_or(|maximum| object.len() <= maximum)
        )
}

fn valid_model_run_token(value: &str, maximum: usize) -> bool {
    !value.is_empty() && value.len() <= maximum && value.as_bytes().iter().all(u8::is_ascii_graphic)
}

fn valid_model_run_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Validates the bounded canonical `RobotObservation` event profile.
///
/// # Errors
///
/// Returns a stable schema violation for malformed payloads, invalid text,
/// empty or oversized values, digest mismatch, or unbounded metadata.
pub fn validate_robot_observation_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight_payload_struct_fields(wire, &[5], limits)?;
    let payload = RobotObservation::decode(wire).map_err(|_| PayloadValidationError::Malformed)?;
    if !valid_observation_text(&payload.observation_type, MAX_OBSERVATION_TYPE_BYTES) {
        return Err(PayloadValidationError::SchemaViolation(
            "invalid_observation_type",
        ));
    }
    if !valid_observation_text(&payload.encoding, MAX_OBSERVATION_ENCODING_BYTES) {
        return Err(PayloadValidationError::SchemaViolation(
            "invalid_observation_encoding",
        ));
    }
    if payload.value.is_empty() || payload.value.len() > MAX_OBSERVATION_VALUE_BYTES {
        return Err(PayloadValidationError::SchemaViolation(
            "invalid_observation_value",
        ));
    }
    if payload.value_sha256.len() != 32
        || Sha256::digest(&payload.value).as_slice() != payload.value_sha256
    {
        return Err(PayloadValidationError::SchemaViolation(
            "observation_value_sha256_mismatch",
        ));
    }
    Ok(())
}

fn valid_observation_text(value: &str, maximum: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && value
            .as_bytes()
            .iter()
            .all(|byte| (0x20..=0x7e).contains(byte))
        && !value.starts_with(' ')
        && !value.ends_with(' ')
}

/// Validates the bounded first canonical `ActionOutcome` event profile.
///
/// # Errors
///
/// Returns a stable schema violation for malformed payloads, missing lineage,
/// invalid terminal timing/status, unbounded collections, or malformed nested
/// evidence and observed effects.
pub fn validate_action_outcome_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight_action_outcome_payload(wire, limits)?;
    let payload = ActionOutcome::decode(wire).map_err(|_| PayloadValidationError::Malformed)?;
    if !is_uuid_v7(&payload.action_outcome_id)
        || !is_uuid_v7(&payload.action_proposal_id)
        || !is_uuid_v7(&payload.authorization_decision_id)
    {
        return Err(PayloadValidationError::SchemaViolation(
            "required_uuid_v7_lineage",
        ));
    }
    let started_at = payload
        .started_at
        .as_ref()
        .filter(|value| valid_payload_timestamp(value))
        .ok_or(PayloadValidationError::SchemaViolation(
            "started_at_required",
        ))?;
    let status = ActionOutcomeStatus::try_from(payload.status)
        .map_err(|_| PayloadValidationError::SchemaViolation("known_outcome_status_required"))?;
    if status == ActionOutcomeStatus::Unspecified {
        return Err(PayloadValidationError::SchemaViolation(
            "known_outcome_status_required",
        ));
    }
    match (status, payload.ended_at.as_ref()) {
        (ActionOutcomeStatus::Started, None) => {}
        (ActionOutcomeStatus::Started, Some(_)) => {
            return Err(PayloadValidationError::SchemaViolation(
                "started_outcome_must_not_end",
            ));
        }
        (_, Some(ended_at))
            if valid_payload_timestamp(ended_at)
                && timestamp_key(started_at) <= timestamp_key(ended_at) => {}
        _ => {
            return Err(PayloadValidationError::SchemaViolation(
                "terminal_outcome_end_required",
            ));
        }
    }
    if payload.observed_effects.len() > MAX_OUTCOME_EFFECTS
        || payload.postcondition_evidence.len() > MAX_OUTCOME_EVIDENCE
        || payload.failure_codes.len() > MAX_OUTCOME_FAILURE_CODES
    {
        return Err(PayloadValidationError::SchemaViolation(
            "outcome_collection_limit",
        ));
    }
    for effect in &payload.observed_effects {
        if !valid_correction_token(&effect.effect_type, MAX_OUTCOME_TEXT_BYTES)
            || !is_uuid_v7(&effect.resource_id)
            || effect
                .observed_value
                .as_ref()
                .and_then(|value| value.value.as_ref())
                .is_none()
            || !(1..=4).contains(&effect.risk_group)
        {
            return Err(PayloadValidationError::SchemaViolation(
                "invalid_observed_effect",
            ));
        }
    }
    for (index, evidence) in payload.postcondition_evidence.iter().enumerate() {
        validate_evidence_reference(index, evidence).map_err(|_| {
            PayloadValidationError::SchemaViolation("invalid_postcondition_evidence")
        })?;
    }
    if let Some(telemetry) = payload.robot_telemetry_ref.as_ref() {
        validate_evidence_reference(0, telemetry).map_err(|_| {
            PayloadValidationError::SchemaViolation("invalid_robot_telemetry_reference")
        })?;
    }
    if payload
        .failure_codes
        .iter()
        .any(|value| !valid_correction_token(value, MAX_OUTCOME_TEXT_BYTES))
        || payload.human_correction.len() > MAX_HUMAN_CORRECTION_BYTES
    {
        return Err(PayloadValidationError::SchemaViolation(
            "invalid_outcome_text",
        ));
    }
    Ok(())
}

fn preflight_action_outcome_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    let mut budget = WireBudget::new(limits.max_collection_items, limits.max_nesting_depth);
    let mut observed_effects = 0_usize;
    let mut evidence_references = 0_usize;
    let mut failure_codes = 0_usize;
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        match (tag, wire_type) {
            (7, 2) => {
                observed_effects += 1;
                if observed_effects > MAX_OUTCOME_EFFECTS {
                    return Err(PayloadValidationError::ResourceLimit {
                        resource: PayloadResource::CollectionItems,
                        actual: observed_effects,
                        maximum: MAX_OUTCOME_EFFECTS,
                    });
                }
                scan_observed_effect(
                    cursor
                        .take_length_delimited()
                        .map_err(payload_preflight_error)?,
                    &mut budget,
                )?;
            }
            (8 | 11, 2) => {
                evidence_references += 1;
                if evidence_references > MAX_OUTCOME_EVIDENCE + 1 {
                    return Err(PayloadValidationError::ResourceLimit {
                        resource: PayloadResource::CollectionItems,
                        actual: evidence_references,
                        maximum: MAX_OUTCOME_EVIDENCE + 1,
                    });
                }
                scan_evidence_reference(
                    cursor
                        .take_length_delimited()
                        .map_err(payload_preflight_error)?,
                    &mut budget,
                )
                .map_err(payload_preflight_error)?;
            }
            (9, 2) => {
                failure_codes += 1;
                if failure_codes > MAX_OUTCOME_FAILURE_CODES {
                    return Err(PayloadValidationError::ResourceLimit {
                        resource: PayloadResource::CollectionItems,
                        actual: failure_codes,
                        maximum: MAX_OUTCOME_FAILURE_CODES,
                    });
                }
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?;
            }
            _ => cursor
                .skip_field(tag, wire_type, 0, limits.max_nesting_depth)
                .map_err(payload_preflight_error)?,
        }
    }
    Ok(())
}

fn scan_observed_effect(
    wire: &[u8],
    budget: &mut WireBudget,
) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        match (tag, wire_type) {
            (3, 2) => scan_outcome_scalar(
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?,
                budget,
            )?,
            (5, 2) => scan_struct(
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?,
                2,
                budget,
            )
            .map_err(payload_preflight_error)?,
            _ => cursor
                .skip_field(tag, wire_type, 1, budget.max_metadata_nesting_depth)
                .map_err(payload_preflight_error)?,
        }
    }
    Ok(())
}

fn scan_outcome_scalar(wire: &[u8], budget: &mut WireBudget) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        if tag == 9 && wire_type == 2 {
            scan_struct(
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?,
                3,
                budget,
            )
            .map_err(payload_preflight_error)?;
        } else {
            cursor
                .skip_field(tag, wire_type, 2, budget.max_metadata_nesting_depth)
                .map_err(payload_preflight_error)?;
        }
    }
    Ok(())
}

/// Validates the bounded first correction profile.
///
/// The profile intentionally accepts exactly one `owned_by` Claim target and
/// one Entity-valued assertion. It does not release generic correction or
/// Belief-target or delegated-correction semantics. `on_behalf_of_id` remains
/// unsupported until a current-Authority and accepted-audit contract can bind
/// delegation without treating a caller assertion as permission.
///
/// # Errors
///
/// Returns a stable schema violation for malformed, unbounded, cross-Scope,
/// multi-target, non-Entity, or unsupported evidence-bearing requests.
pub fn validate_correction_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight_correction_payload(wire, limits)?;
    let payload =
        CorrectMemoryRequest::decode(wire).map_err(|_| PayloadValidationError::Malformed)?;
    if payload.target_claim_ids.len() != 1 {
        return Err(PayloadValidationError::SchemaViolation(
            "one_target_claim_required",
        ));
    }
    if !payload.target_belief_ids.is_empty() {
        return Err(PayloadValidationError::SchemaViolation(
            "belief_targets_unsupported",
        ));
    }
    if !payload.evidence_refs.is_empty() {
        return Err(PayloadValidationError::SchemaViolation(
            "inline_evidence_unsupported",
        ));
    }
    validate_correction_context_and_scope(&payload)?;
    let correction = payload
        .correction
        .as_ref()
        .ok_or(PayloadValidationError::SchemaViolation(
            "correction_required",
        ))?;
    if !is_uuid_v7(&correction.subject_entity_id) || correction.predicate != "owned_by" {
        return Err(PayloadValidationError::SchemaViolation(
            "owned_by_entity_correction_required",
        ));
    }
    let corrected_entity = correction
        .corrected_value
        .as_ref()
        .and_then(|value| value.value.as_ref());
    if !matches!(corrected_entity, Some(scalar_value::Value::EntityId(value)) if is_uuid_v7(value))
    {
        return Err(PayloadValidationError::SchemaViolation(
            "owned_by_entity_correction_required",
        ));
    }
    let interval = payload
        .valid_time
        .as_ref()
        .ok_or(PayloadValidationError::SchemaViolation(
            "valid_time_required",
        ))?;
    if interval.start.is_none() {
        return Err(PayloadValidationError::SchemaViolation(
            "valid_time_required",
        ));
    }
    if !valid_correction_interval(interval) {
        return Err(PayloadValidationError::SchemaViolation(
            "valid_time_invalid",
        ));
    }
    if !valid_correction_reason(&payload.reason) {
        return Err(PayloadValidationError::SchemaViolation("reason_invalid"));
    }
    Ok(())
}

fn preflight_correction_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    let mut budget = WireBudget::new(limits.max_collection_items, limits.max_nesting_depth);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        match (tag, wire_type) {
            (2 | 3 | 7, 2) => {
                budget
                    .add_metadata_node()
                    .map_err(payload_preflight_error)?;
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?;
            }
            (1 | 6, 2) => {
                budget
                    .check_metadata_depth(1)
                    .map_err(payload_preflight_error)?;
                scan_flat_payload_message(
                    cursor
                        .take_length_delimited()
                        .map_err(payload_preflight_error)?,
                    1,
                    &budget,
                )?;
            }
            (4, 2) => {
                budget
                    .check_metadata_depth(1)
                    .map_err(payload_preflight_error)?;
                scan_correction_assertion(
                    cursor
                        .take_length_delimited()
                        .map_err(payload_preflight_error)?,
                    &mut budget,
                )?;
            }
            (5, 2) => {
                budget
                    .check_metadata_depth(1)
                    .map_err(payload_preflight_error)?;
                scan_correction_scope(
                    cursor
                        .take_length_delimited()
                        .map_err(payload_preflight_error)?,
                    &mut budget,
                )?;
            }
            _ => cursor
                .skip_field(tag, wire_type, 0, limits.max_nesting_depth)
                .map_err(payload_preflight_error)?,
        }
    }
    Ok(())
}

fn scan_correction_assertion(
    wire: &[u8],
    budget: &mut WireBudget,
) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        if tag == 3 && wire_type == 2 {
            budget
                .check_metadata_depth(2)
                .map_err(payload_preflight_error)?;
            scan_correction_scalar(
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?,
                budget,
            )?;
        } else {
            cursor
                .skip_field(tag, wire_type, 1, budget.max_metadata_nesting_depth)
                .map_err(payload_preflight_error)?;
        }
    }
    Ok(())
}

fn scan_correction_scalar(
    wire: &[u8],
    budget: &mut WireBudget,
) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        if tag == 9 && wire_type == 2 {
            budget
                .check_metadata_depth(3)
                .map_err(payload_preflight_error)?;
            scan_struct(
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?,
                3,
                budget,
            )
            .map_err(payload_preflight_error)?;
        } else {
            cursor
                .skip_field(tag, wire_type, 2, budget.max_metadata_nesting_depth)
                .map_err(payload_preflight_error)?;
        }
    }
    Ok(())
}

fn scan_correction_scope(
    wire: &[u8],
    budget: &mut WireBudget,
) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        match (tag, wire_type) {
            (9, 2) => {
                budget
                    .check_metadata_depth(2)
                    .map_err(payload_preflight_error)?;
                scan_flat_payload_message(
                    cursor
                        .take_length_delimited()
                        .map_err(payload_preflight_error)?,
                    2,
                    budget,
                )?;
            }
            (10, 2) => {
                budget
                    .add_metadata_node()
                    .map_err(payload_preflight_error)?;
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?;
            }
            _ => cursor
                .skip_field(tag, wire_type, 1, budget.max_metadata_nesting_depth)
                .map_err(payload_preflight_error)?,
        }
    }
    Ok(())
}

fn scan_flat_payload_message(
    wire: &[u8],
    depth: usize,
    budget: &WireBudget,
) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        cursor
            .skip_field(tag, wire_type, depth, budget.max_metadata_nesting_depth)
            .map_err(payload_preflight_error)?;
    }
    Ok(())
}

fn validate_correction_context_and_scope(
    payload: &CorrectMemoryRequest,
) -> Result<(), PayloadValidationError> {
    let context = payload
        .context
        .as_ref()
        .ok_or(PayloadValidationError::SchemaViolation("context_required"))?;
    let scope = payload
        .scope
        .as_ref()
        .ok_or(PayloadValidationError::SchemaViolation("scope_required"))?;
    if !is_uuid_v7(&context.request_id)
        || !is_uuid_v7(&context.principal_id)
        || !is_uuid_v7(&context.tenant_id)
        || !is_uuid_v7(&context.site_id)
        || (!context.robot_id.is_empty() && !is_uuid_v7(&context.robot_id))
        || !payload
            .target_claim_ids
            .iter()
            .all(|value| is_uuid_v7(value))
    {
        return Err(PayloadValidationError::SchemaViolation("required_uuid_v7"));
    }
    if !context.on_behalf_of_id.is_empty() {
        return Err(PayloadValidationError::SchemaViolation(
            "delegation_unsupported",
        ));
    }
    if !valid_nonzero_identifier(&context.trace_id, 16)
        || !valid_nonzero_identifier(&context.span_id, 8)
    {
        return Err(PayloadValidationError::SchemaViolation(
            "request_trace_invalid",
        ));
    }
    if context.tenant_id != scope.tenant_id
        || context.site_id != scope.site_id
        || context.purpose != scope.purpose
        || (!context.robot_id.is_empty() && context.robot_id != scope.robot_id)
        || !valid_correction_token(&context.purpose, MAX_SCOPE_VALUE_BYTES)
    {
        return Err(PayloadValidationError::SchemaViolation(
            "context_scope_mismatch",
        ));
    }
    if !valid_correction_scope(scope) {
        return Err(PayloadValidationError::SchemaViolation("scope_invalid"));
    }
    Ok(())
}

fn valid_correction_scope(scope: &crate::proto::Scope) -> bool {
    ![
        scope.organization_id.as_slice(),
        scope.household_id.as_slice(),
        scope.user_id.as_slice(),
        scope.robot_id.as_slice(),
        scope.task_id.as_slice(),
    ]
    .into_iter()
    .any(|value| !value.is_empty() && !is_uuid_v7(value))
        && scope
            .valid_time
            .as_ref()
            .is_none_or(valid_correction_interval)
        && scope.visibility_groups.len() <= MAX_VISIBILITY_GROUPS
        && scope
            .visibility_groups
            .iter()
            .all(|value| valid_correction_token(value, MAX_SCOPE_VALUE_BYTES))
        && !scope
            .visibility_groups
            .iter()
            .enumerate()
            .any(|(index, value)| scope.visibility_groups[..index].contains(value))
        && scope.privacy_class != PrivacyClass::Unspecified as i32
        && PrivacyClass::try_from(scope.privacy_class).is_ok()
}

fn valid_payload_timestamp(value: &Timestamp) -> bool {
    (MIN_TIMESTAMP_SECONDS..=MAX_TIMESTAMP_SECONDS).contains(&value.seconds)
        && (0..=999_999_999).contains(&value.nanos)
}

fn valid_correction_interval(interval: &crate::proto::TimeInterval) -> bool {
    let Some(start) = interval.start.as_ref() else {
        return false;
    };
    valid_payload_timestamp(start)
        && interval.end.as_ref().is_none_or(|end| {
            valid_payload_timestamp(end) && (end.seconds, end.nanos) > (start.seconds, start.nanos)
        })
}

fn valid_correction_token(value: &str, maximum: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && value.trim() == value
        && value.as_bytes().iter().all(u8::is_ascii_graphic)
}

fn valid_nonzero_identifier(value: &[u8], exact_length: usize) -> bool {
    value.len() == exact_length && value.iter().any(|byte| *byte != 0)
}

fn valid_correction_reason(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_CORRECTION_REASON_BYTES
}

/// Decodes and validates the registered Draft `EvidenceObject` payload under
/// the supplied resource limits.
///
/// # Errors
///
/// Returns a stable [`PayloadValidationError`] for malformed wire, resource
/// excess, missing `UUIDv7` identity, or missing required evidence fields.
pub fn validate_evidence_object_payload(
    wire: &[u8],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    preflight_payload_struct_fields(wire, &[14], limits)?;
    let payload = EvidenceObject::decode(wire).map_err(|_| PayloadValidationError::Malformed)?;
    if !is_uuid_v7(&payload.evidence_id)
        || !is_uuid_v7(&payload.site_id)
        || !is_uuid_v7(&payload.source_actor_id)
    {
        return Err(PayloadValidationError::SchemaViolation("required_uuid_v7"));
    }
    if payload.uri.is_empty() || payload.mime_type.is_empty() || payload.sha256.len() != 32 {
        return Err(PayloadValidationError::SchemaViolation(
            "required_evidence_fields",
        ));
    }
    Ok(())
}

pub(crate) fn valid_registration_text(value: &str) -> bool {
    !value.is_empty() && !has_surrounding_ascii_whitespace(value)
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn schema_entry_sha256(registration: &EventSchemaRegistration<'_>) -> [u8; 32] {
    hash_length_prefixed(
        SCHEMA_ENTRY_HASH_DOMAIN,
        &[
            registration.event_type.as_bytes(),
            registration.payload_type_url.as_bytes(),
            registration.schema_version.as_bytes(),
            &registration.descriptor_sha256,
            &registration.validator_manifest_sha256,
        ],
    )
}

fn registry_snapshot_sha256(entry_hashes: &[[u8; 32]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(SCHEMA_REGISTRY_HASH_DOMAIN);
    hasher.update(
        u64::try_from(entry_hashes.len())
            .expect("schema registration count fits u64")
            .to_be_bytes(),
    );
    for entry_hash in entry_hashes {
        hasher.update(entry_hash);
    }
    hasher.finalize().into()
}

fn hash_length_prefixed(domain: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    for part in parts {
        hasher.update(
            u64::try_from(part.len())
                .expect("schema artifact field length fits u64")
                .to_be_bytes(),
        );
        hasher.update(part);
    }
    hasher.finalize().into()
}

fn validate_size(actual: usize) -> Result<(), EventValidationError> {
    if actual > MAX_EVENT_ENVELOPE_BYTES {
        return Err(EventValidationError::EnvelopeTooLarge {
            actual,
            maximum: MAX_EVENT_ENVELOPE_BYTES,
        });
    }
    Ok(())
}

fn validate_fields(
    event: &EventEnvelope,
    admission: &SchemaAdmission<'_>,
) -> Result<SchemaAdmissionReceipt, EventValidationError> {
    for (field, value) in [
        (EventField::EventId, event.event_id.as_slice()),
        (EventField::TenantId, event.tenant_id.as_slice()),
        (EventField::SiteId, event.site_id.as_slice()),
        (EventField::SourceActorId, event.source_actor_id.as_slice()),
    ] {
        validate_uuid_v7(field, value)?;
    }

    match (
        event.robot_id.is_empty(),
        event.robot_boot_id.is_empty(),
        event.source_sequence,
    ) {
        (true, true, None) => {}
        (false, false, Some(_)) => {
            validate_uuid_v7(EventField::RobotId, &event.robot_id)?;
            validate_uuid_v7(EventField::RobotBootId, &event.robot_boot_id)?;
        }
        _ => return Err(EventValidationError::IncompleteRobotIdentity),
    }

    validate_required_timestamp(EventField::ObservedAt, event.observed_at.as_ref())?;
    validate_required_timestamp(EventField::RecordedAt, event.recorded_at.as_ref())?;
    let hlc = event
        .hlc
        .as_ref()
        .ok_or(EventValidationError::MissingField(
            EventField::HybridLogicalClock,
        ))?;
    if hlc.node_id.is_empty() {
        return Err(EventValidationError::InvalidHybridLogicalClock);
    }

    require_text(EventField::EventType, &event.event_type)?;
    require_text(EventField::SchemaVersion, &event.schema_version)?;
    let payload = event
        .payload
        .as_ref()
        .ok_or(EventValidationError::MissingField(EventField::Payload))?;
    require_text(EventField::PayloadTypeUrl, &payload.type_url)?;

    let schema = EventSchemaKey {
        event_type: &event.event_type,
        payload_type_url: &payload.type_url,
        schema_version: &event.schema_version,
    };
    let schema_receipt =
        admission.validate_payload(schema, &payload.value, DEFAULT_PAYLOAD_RESOURCE_LIMITS)?;

    validate_causal_parents(event)?;
    for (index, reference) in event.evidence_refs.iter().enumerate() {
        validate_evidence_reference(index, reference)?;
    }

    if event.trace_id.len() != 16 || event.trace_id.iter().all(|byte| *byte == 0) {
        return Err(EventValidationError::InvalidTraceId);
    }
    if !event.content_hash.is_empty() && event.content_hash.len() != 32 {
        return Err(EventValidationError::InvalidContentHash);
    }
    if let Some(signature) = event.signature.as_ref() {
        if event.content_hash.is_empty() {
            return Err(EventValidationError::InvalidSignature(
                SignatureViolation::ContentHashRequired,
            ));
        }
        require_signature_text(SignatureViolation::Algorithm, &signature.algorithm)?;
        if signature.key_id.is_empty() {
            return Err(EventValidationError::InvalidSignature(
                SignatureViolation::KeyId,
            ));
        }
        if signature.value.is_empty() {
            return Err(EventValidationError::InvalidSignature(
                SignatureViolation::Value,
            ));
        }
        validate_timestamp(EventField::RecordedAt, signature.signed_at.as_ref())
            .map_err(|_| EventValidationError::InvalidSignature(SignatureViolation::SignedAt))?;
    }
    validate_classifications(event)?;
    Ok(schema_receipt)
}

fn validate_collection_limits(event: &EventEnvelope) -> Result<(), EventValidationError> {
    check_resource(
        EnvelopeResource::CausalParentIds,
        event.causal_parent_ids.len(),
        MAX_CAUSAL_PARENT_IDS,
    )?;
    check_resource(
        EnvelopeResource::EvidenceReferences,
        event.evidence_refs.len(),
        MAX_EVIDENCE_REFERENCES,
    )?;
    let mut budget = MetadataBudget::default();
    for reference in &event.evidence_refs {
        if let Some(metadata) = reference.metadata.as_ref() {
            walk_struct(metadata, 1, &mut budget)?;
        }
    }
    Ok(())
}

fn check_resource(
    resource: EnvelopeResource,
    actual: usize,
    maximum: usize,
) -> Result<(), EventValidationError> {
    if actual > maximum {
        return Err(EventValidationError::ResourceLimit {
            resource,
            actual,
            maximum,
        });
    }
    Ok(())
}

fn validate_uuid_v7(field: EventField, value: &[u8]) -> Result<(), EventValidationError> {
    if !is_uuid_v7(value) {
        return Err(EventValidationError::InvalidUuidV7(field));
    }
    Ok(())
}

fn is_uuid_v7(value: &[u8]) -> bool {
    value.len() == 16 && value[6] >> 4 == 7 && value[8] & 0b1100_0000 == 0b1000_0000
}

fn validate_required_timestamp(
    field: EventField,
    value: Option<&Timestamp>,
) -> Result<(), EventValidationError> {
    if value.is_none() {
        return Err(EventValidationError::MissingField(field));
    }
    validate_timestamp(field, value)
}

fn validate_timestamp(
    field: EventField,
    value: Option<&Timestamp>,
) -> Result<(), EventValidationError> {
    let Some(timestamp) = value else {
        return Err(EventValidationError::InvalidTimestamp(field));
    };
    if !(MIN_TIMESTAMP_SECONDS..=MAX_TIMESTAMP_SECONDS).contains(&timestamp.seconds)
        || !(0..1_000_000_000).contains(&timestamp.nanos)
    {
        return Err(EventValidationError::InvalidTimestamp(field));
    }
    Ok(())
}

fn require_text(field: EventField, value: &str) -> Result<(), EventValidationError> {
    if value.is_empty() {
        return Err(EventValidationError::MissingField(field));
    }
    if has_surrounding_ascii_whitespace(value) {
        return Err(EventValidationError::InvalidText(field));
    }
    Ok(())
}

fn require_signature_text(
    violation: SignatureViolation,
    value: &str,
) -> Result<(), EventValidationError> {
    if value.is_empty() || has_surrounding_ascii_whitespace(value) {
        return Err(EventValidationError::InvalidSignature(violation));
    }
    Ok(())
}

fn has_surrounding_ascii_whitespace(value: &str) -> bool {
    value
        .as_bytes()
        .first()
        .is_some_and(|byte| is_protocol_ascii_whitespace(*byte))
        || value
            .as_bytes()
            .last()
            .is_some_and(|byte| is_protocol_ascii_whitespace(*byte))
}

const fn is_protocol_ascii_whitespace(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | 0x0b | 0x0c | b'\r' | b' ')
}

fn validate_causal_parents(event: &EventEnvelope) -> Result<(), EventValidationError> {
    for (index, parent) in event.causal_parent_ids.iter().enumerate() {
        if !is_uuid_v7(parent) {
            return Err(EventValidationError::InvalidCausalParentId { index });
        }
        if parent == &event.event_id {
            return Err(EventValidationError::SelfCausalParent);
        }
    }
    if event
        .causal_parent_ids
        .windows(2)
        .any(|pair| pair[0] >= pair[1])
    {
        return Err(EventValidationError::NonCanonicalCausalParents);
    }
    Ok(())
}

fn validate_evidence_reference(
    index: usize,
    reference: &EvidenceReference,
) -> Result<(), EventValidationError> {
    if !is_uuid_v7(&reference.evidence_id) {
        return evidence_error(index, EvidenceViolation::InvalidEvidenceId);
    }
    validate_evidence_interval(index, reference)?;

    if has_surrounding_ascii_whitespace(&reference.coordinate_frame) {
        return evidence_error(index, EvidenceViolation::InvalidCoordinateFrame);
    }

    if reference.region_2d.is_some() && reference.region_3d.is_some() {
        return evidence_error(index, EvidenceViolation::ConflictingRegions);
    }
    if let Some(region) = reference.region_2d.as_ref() {
        let values = [region.x, region.y, region.width, region.height];
        if values.iter().any(|value| !value.is_finite())
            || region.width < 0.0
            || region.height < 0.0
        {
            return evidence_error(index, EvidenceViolation::InvalidRegion2d);
        }
    }
    if let Some(region) = reference.region_3d.as_ref() {
        let values = [
            region.min_x_m,
            region.min_y_m,
            region.min_z_m,
            region.max_x_m,
            region.max_y_m,
            region.max_z_m,
        ];
        if values.iter().any(|value| !value.is_finite())
            || region.min_x_m > region.max_x_m
            || region.min_y_m > region.max_y_m
            || region.min_z_m > region.max_z_m
        {
            return evidence_error(index, EvidenceViolation::InvalidRegion3d);
        }
        if region.coordinate_frame.is_empty()
            || has_surrounding_ascii_whitespace(&region.coordinate_frame)
        {
            return evidence_error(index, EvidenceViolation::InvalidRegion3dCoordinateFrame);
        }
        if !reference.coordinate_frame.is_empty()
            && reference.coordinate_frame != region.coordinate_frame
        {
            return evidence_error(index, EvidenceViolation::ConflictingCoordinateFrames);
        }
    }
    Ok(())
}

fn validate_evidence_interval(
    index: usize,
    reference: &EvidenceReference,
) -> Result<(), EventValidationError> {
    if reference.end_time.is_some() && reference.start_time.is_none() {
        return evidence_error(index, EvidenceViolation::EndTimeWithoutStart);
    }
    if let Some(start) = reference.start_time.as_ref() {
        if validate_timestamp(EventField::ObservedAt, Some(start)).is_err() {
            return evidence_error(index, EvidenceViolation::InvalidStartTime);
        }
        if let Some(end) = reference.end_time.as_ref() {
            if validate_timestamp(EventField::ObservedAt, Some(end)).is_err() {
                return evidence_error(index, EvidenceViolation::InvalidEndTime);
            }
            if timestamp_key(start) > timestamp_key(end) {
                return evidence_error(index, EvidenceViolation::EndTimeBeforeStart);
            }
        }
    }
    if reference.frame_end.is_some() && reference.frame_start.is_none() {
        return evidence_error(index, EvidenceViolation::EndFrameWithoutStart);
    }
    if let (Some(start), Some(end)) = (reference.frame_start, reference.frame_end) {
        if start > end {
            return evidence_error(index, EvidenceViolation::EndFrameBeforeStart);
        }
    }
    Ok(())
}

const fn timestamp_key(timestamp: &Timestamp) -> (i64, i32) {
    (timestamp.seconds, timestamp.nanos)
}

fn evidence_error<T>(
    index: usize,
    violation: EvidenceViolation,
) -> Result<T, EventValidationError> {
    Err(EventValidationError::InvalidEvidenceReference { index, violation })
}

fn validate_classifications(event: &EventEnvelope) -> Result<(), EventValidationError> {
    if event.privacy_class == PrivacyClass::Unspecified as i32
        || PrivacyClass::try_from(event.privacy_class).is_err()
    {
        return Err(EventValidationError::InvalidClassification(
            EventField::PrivacyClass,
        ));
    }
    if event.retention_class == RetentionClass::Unspecified as i32
        || RetentionClass::try_from(event.retention_class).is_err()
    {
        return Err(EventValidationError::InvalidClassification(
            EventField::RetentionClass,
        ));
    }
    Ok(())
}

#[derive(Default)]
struct MetadataBudget {
    nodes: usize,
}

impl MetadataBudget {
    fn add_node(&mut self) -> Result<(), EventValidationError> {
        self.nodes += 1;
        check_resource(
            EnvelopeResource::MetadataNodes,
            self.nodes,
            MAX_METADATA_NODES,
        )
    }
}

fn walk_struct(
    value: &Struct,
    depth: usize,
    budget: &mut MetadataBudget,
) -> Result<(), EventValidationError> {
    check_resource(
        EnvelopeResource::MetadataNestingDepth,
        depth,
        MAX_METADATA_NESTING_DEPTH,
    )?;
    for child in value.fields.values() {
        budget.add_node()?;
        walk_value(child, depth, budget)?;
    }
    Ok(())
}

fn walk_value(
    value: &Value,
    depth: usize,
    budget: &mut MetadataBudget,
) -> Result<(), EventValidationError> {
    match value.kind.as_ref() {
        Some(Kind::StructValue(inner)) => walk_struct(inner, depth + 1, budget),
        Some(Kind::ListValue(inner)) => {
            check_resource(
                EnvelopeResource::MetadataNestingDepth,
                depth + 1,
                MAX_METADATA_NESTING_DEPTH,
            )?;
            for child in &inner.values {
                budget.add_node()?;
                walk_value(child, depth + 1, budget)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[derive(Clone, Copy, Debug)]
enum PreflightError {
    Malformed(WireViolation),
    Resource {
        resource: EnvelopeResource,
        actual: usize,
        maximum: usize,
    },
}

impl From<PreflightError> for EventValidationError {
    fn from(error: PreflightError) -> Self {
        match error {
            PreflightError::Malformed(violation) => Self::DecodeFailed(violation),
            PreflightError::Resource {
                resource,
                actual,
                maximum,
            } => Self::ResourceLimit {
                resource,
                actual,
                maximum,
            },
        }
    }
}

struct WireBudget {
    metadata_nodes: usize,
    max_metadata_nodes: usize,
    max_metadata_nesting_depth: usize,
}

impl WireBudget {
    const fn new(max_metadata_nodes: usize, max_metadata_nesting_depth: usize) -> Self {
        Self {
            metadata_nodes: 0,
            max_metadata_nodes,
            max_metadata_nesting_depth,
        }
    }

    fn add_metadata_node(&mut self) -> Result<(), PreflightError> {
        self.metadata_nodes += 1;
        if self.metadata_nodes > self.max_metadata_nodes {
            return Err(PreflightError::Resource {
                resource: EnvelopeResource::MetadataNodes,
                actual: self.metadata_nodes,
                maximum: self.max_metadata_nodes,
            });
        }
        Ok(())
    }

    fn check_metadata_depth(&self, depth: usize) -> Result<(), PreflightError> {
        if depth > self.max_metadata_nesting_depth {
            return Err(PreflightError::Resource {
                resource: EnvelopeResource::MetadataNestingDepth,
                actual: depth,
                maximum: self.max_metadata_nesting_depth,
            });
        }
        Ok(())
    }
}

struct WireCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> WireCursor<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn is_empty(&self) -> bool {
        self.offset == self.bytes.len()
    }

    fn read_varint(&mut self) -> Result<u64, PreflightError> {
        let mut value = 0_u64;
        for shift in (0..70).step_by(7) {
            let byte = *self
                .bytes
                .get(self.offset)
                .ok_or(PreflightError::Malformed(WireViolation::TruncatedVarint))?;
            self.offset += 1;
            if shift == 63 && byte > 1 {
                return Err(PreflightError::Malformed(WireViolation::OverflowingVarint));
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Ok(value);
            }
        }
        Err(PreflightError::Malformed(WireViolation::OverflowingVarint))
    }

    fn read_key(&mut self) -> Result<(u32, u8), PreflightError> {
        let key = self.read_varint()?;
        let tag = u32::try_from(key >> 3)
            .map_err(|_| PreflightError::Malformed(WireViolation::FieldTagOverflow))?;
        if tag == 0 {
            return Err(PreflightError::Malformed(WireViolation::ZeroFieldTag));
        }
        Ok((tag, (key & 0x07) as u8))
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], PreflightError> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or(PreflightError::Malformed(WireViolation::LengthOverflow))?;
        let value = self
            .bytes
            .get(self.offset..end)
            .ok_or(PreflightError::Malformed(WireViolation::TruncatedField))?;
        self.offset = end;
        Ok(value)
    }

    fn take_length_delimited(&mut self) -> Result<&'a [u8], PreflightError> {
        let length = usize::try_from(self.read_varint()?)
            .map_err(|_| PreflightError::Malformed(WireViolation::LengthDoesNotFitUsize))?;
        self.take(length)
    }

    fn skip_field(
        &mut self,
        tag: u32,
        wire_type: u8,
        group_depth: usize,
        max_group_depth: usize,
    ) -> Result<(), PreflightError> {
        match wire_type {
            0 => {
                self.read_varint()?;
            }
            1 => {
                self.take(8)?;
            }
            2 => {
                self.take_length_delimited()?;
            }
            3 => {
                check_group_depth(group_depth + 1, max_group_depth)?;
                loop {
                    let (inner_tag, inner_wire_type) = self.read_key()?;
                    if inner_wire_type == 4 {
                        if inner_tag != tag {
                            return Err(PreflightError::Malformed(
                                WireViolation::MismatchedEndGroupTag,
                            ));
                        }
                        break;
                    }
                    self.skip_field(inner_tag, inner_wire_type, group_depth + 1, max_group_depth)?;
                }
            }
            4 => return Err(PreflightError::Malformed(WireViolation::UnexpectedEndGroup)),
            5 => {
                self.take(4)?;
            }
            _ => return Err(PreflightError::Malformed(WireViolation::UnknownWireType)),
        }
        Ok(())
    }
}

fn check_group_depth(depth: usize, maximum: usize) -> Result<(), PreflightError> {
    if depth > maximum {
        return Err(PreflightError::Resource {
            resource: EnvelopeResource::UnknownGroupNestingDepth,
            actual: depth,
            maximum,
        });
    }
    Ok(())
}

fn preflight_envelope_wire(wire: &[u8]) -> Result<(), EventValidationError> {
    let mut cursor = WireCursor::new(wire);
    let mut causal_parents = 0_usize;
    let mut evidence_references = 0_usize;
    let mut budget = WireBudget::new(MAX_METADATA_NODES, MAX_METADATA_NESTING_DEPTH);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key()?;
        match (tag, wire_type) {
            (15, 2) => {
                causal_parents += 1;
                if causal_parents > MAX_CAUSAL_PARENT_IDS {
                    return Err(EventValidationError::ResourceLimit {
                        resource: EnvelopeResource::CausalParentIds,
                        actual: causal_parents,
                        maximum: MAX_CAUSAL_PARENT_IDS,
                    });
                }
                cursor.take_length_delimited()?;
            }
            (16, 2) => {
                evidence_references += 1;
                if evidence_references > MAX_EVIDENCE_REFERENCES {
                    return Err(EventValidationError::ResourceLimit {
                        resource: EnvelopeResource::EvidenceReferences,
                        actual: evidence_references,
                        maximum: MAX_EVIDENCE_REFERENCES,
                    });
                }
                scan_evidence_reference(cursor.take_length_delimited()?, &mut budget)?;
            }
            _ => cursor.skip_field(tag, wire_type, 0, MAX_UNKNOWN_GROUP_NESTING_DEPTH)?,
        }
    }
    Ok(())
}

fn scan_evidence_reference(wire: &[u8], budget: &mut WireBudget) -> Result<(), PreflightError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key()?;
        if tag == 11 && wire_type == 2 {
            scan_struct(cursor.take_length_delimited()?, 1, budget)?;
        } else {
            cursor.skip_field(tag, wire_type, 0, MAX_UNKNOWN_GROUP_NESTING_DEPTH)?;
        }
    }
    Ok(())
}

fn scan_struct(wire: &[u8], depth: usize, budget: &mut WireBudget) -> Result<(), PreflightError> {
    budget.check_metadata_depth(depth)?;
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key()?;
        if tag == 1 && wire_type == 2 {
            budget.add_metadata_node()?;
            scan_struct_entry(cursor.take_length_delimited()?, depth, budget)?;
        } else {
            cursor.skip_field(tag, wire_type, 0, budget.max_metadata_nesting_depth)?;
        }
    }
    Ok(())
}

fn scan_struct_entry(
    wire: &[u8],
    depth: usize,
    budget: &mut WireBudget,
) -> Result<(), PreflightError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key()?;
        if tag == 2 && wire_type == 2 {
            scan_value(cursor.take_length_delimited()?, depth, budget)?;
        } else {
            cursor.skip_field(tag, wire_type, 0, budget.max_metadata_nesting_depth)?;
        }
    }
    Ok(())
}

fn scan_value(wire: &[u8], depth: usize, budget: &mut WireBudget) -> Result<(), PreflightError> {
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key()?;
        match (tag, wire_type) {
            (5, 2) => scan_struct(cursor.take_length_delimited()?, depth + 1, budget)?,
            (6, 2) => scan_list(cursor.take_length_delimited()?, depth + 1, budget)?,
            _ => cursor.skip_field(tag, wire_type, 0, budget.max_metadata_nesting_depth)?,
        }
    }
    Ok(())
}

fn scan_list(wire: &[u8], depth: usize, budget: &mut WireBudget) -> Result<(), PreflightError> {
    budget.check_metadata_depth(depth)?;
    let mut cursor = WireCursor::new(wire);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key()?;
        if tag == 1 && wire_type == 2 {
            budget.add_metadata_node()?;
            scan_value(cursor.take_length_delimited()?, depth, budget)?;
        } else {
            cursor.skip_field(tag, wire_type, 0, budget.max_metadata_nesting_depth)?;
        }
    }
    Ok(())
}

fn preflight_payload_struct_fields(
    wire: &[u8],
    struct_tags: &[u32],
    limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    let mut cursor = WireCursor::new(wire);
    let mut budget = WireBudget::new(limits.max_collection_items, limits.max_nesting_depth);
    while !cursor.is_empty() {
        let (tag, wire_type) = cursor.read_key().map_err(payload_preflight_error)?;
        if struct_tags.contains(&tag) && wire_type == 2 {
            scan_struct(
                cursor
                    .take_length_delimited()
                    .map_err(payload_preflight_error)?,
                1,
                &mut budget,
            )
            .map_err(payload_preflight_error)?;
        } else {
            cursor
                .skip_field(tag, wire_type, 0, limits.max_nesting_depth)
                .map_err(payload_preflight_error)?;
        }
    }
    Ok(())
}

fn payload_preflight_error(error: PreflightError) -> PayloadValidationError {
    match error {
        PreflightError::Malformed(_) => PayloadValidationError::Malformed,
        PreflightError::Resource {
            resource:
                EnvelopeResource::MetadataNestingDepth | EnvelopeResource::UnknownGroupNestingDepth,
            actual,
            maximum,
        } => PayloadValidationError::ResourceLimit {
            resource: PayloadResource::NestingDepth,
            actual,
            maximum,
        },
        PreflightError::Resource {
            actual, maximum, ..
        } => PayloadValidationError::ResourceLimit {
            resource: PayloadResource::CollectionItems,
            actual,
            maximum,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use prost_types::{value::Kind, ListValue, Value};

    use super::*;
    use crate::proto::{
        scalar_value, CorrectMemoryRequest, CorrectionAssertion, EvidenceObject, Region3D,
        RequestContext, ScalarValue, Scope, Signature, TimeInterval,
    };

    const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/golden_event.pb"
    ));
    const GOLDEN_CONTENT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/golden_event.content.pb"
    ));
    const GOLDEN_EVENT_TYPE: &str = EVIDENCE_OBJECT_EVENT_TYPE;
    const GOLDEN_TYPE_URL: &str = EVIDENCE_OBJECT_TYPE_URL;
    const GOLDEN_SCHEMA_VERSION: &str = EVIDENCE_OBJECT_SCHEMA_VERSION;
    const GOLDEN_ADMISSION_PROFILE_SHA256: [u8; 32] = [
        0x53, 0x9b, 0x19, 0xb1, 0x01, 0x99, 0xbb, 0xb8, 0x30, 0xe3, 0xf4, 0xbc, 0x19, 0x54, 0xd7,
        0xc8, 0xb6, 0xc0, 0x68, 0x69, 0xbe, 0xac, 0x9e, 0x45, 0x7e, 0x23, 0xfb, 0xbf, 0x0e, 0xb9,
        0x71, 0xc8,
    ];
    const GOLDEN_VALIDATOR_MANIFEST_SHA256: [u8; 32] = [
        0xa6, 0x92, 0xce, 0x06, 0xb2, 0xfc, 0xcd, 0x0e, 0xd0, 0x04, 0x65, 0xb5, 0xf1, 0x84, 0x11,
        0x4f, 0x95, 0xe4, 0x69, 0xe4, 0x66, 0x39, 0x62, 0x83, 0xa8, 0x72, 0x86, 0xce, 0x00, 0x86,
        0x19, 0xdd,
    ];
    const GOLDEN_SCHEMA_ENTRY_SHA256: [u8; 32] = [
        0x28, 0x21, 0xcd, 0xad, 0x75, 0xdf, 0x0e, 0x85, 0xd8, 0x38, 0xe4, 0x4d, 0x5f, 0x20, 0xd5,
        0x31, 0x5d, 0x3a, 0xc5, 0xbc, 0xbb, 0xd3, 0xbd, 0xe1, 0xf4, 0x48, 0x91, 0xfe, 0xfc, 0x0b,
        0xbc, 0xdf,
    ];
    const GOLDEN_REGISTRY_SNAPSHOT_SHA256: [u8; 32] = [
        0x89, 0x39, 0xb6, 0xd5, 0xcc, 0xde, 0x5e, 0x17, 0x7a, 0x98, 0x9e, 0x7f, 0x43, 0x02, 0x60,
        0x1e, 0x50, 0xa1, 0xba, 0x6c, 0xe2, 0x32, 0xad, 0x3e, 0xb7, 0x39, 0x05, 0x87, 0x16, 0x8d,
        0x75, 0xa3,
    ];

    fn registry() -> [EventSchemaRegistration<'static>; 1] {
        [evidence_object_schema_registration()]
    }

    fn event() -> EventEnvelope {
        EventEnvelope::decode(GOLDEN_WIRE).unwrap()
    }

    fn validate(event: &EventEnvelope) -> Result<(), EventValidationError> {
        validate_event(event, registry().as_slice())
    }

    fn error(event: &EventEnvelope) -> EventValidationError {
        validate(event).expect_err("hostile event must fail")
    }

    fn correction_payload() -> CorrectMemoryRequest {
        CorrectMemoryRequest {
            context: Some(RequestContext {
                request_id: uuid_v7_for_index(1),
                trace_id: vec![0x11; 16],
                span_id: vec![0x22; 8],
                principal_id: uuid_v7_for_index(2),
                tenant_id: uuid_v7_for_index(3),
                site_id: uuid_v7_for_index(4),
                purpose: "memory-correction".to_owned(),
                ..RequestContext::default()
            }),
            target_claim_ids: vec![uuid_v7_for_index(5)],
            target_belief_ids: vec![],
            correction: Some(CorrectionAssertion {
                subject_entity_id: uuid_v7_for_index(6),
                predicate: "owned_by".to_owned(),
                corrected_value: Some(ScalarValue {
                    value: Some(scalar_value::Value::EntityId(uuid_v7_for_index(7))),
                }),
            }),
            scope: Some(Scope {
                tenant_id: uuid_v7_for_index(3),
                site_id: uuid_v7_for_index(4),
                purpose: "memory-correction".to_owned(),
                privacy_class: PrivacyClass::RestrictedOperational as i32,
                ..Scope::default()
            }),
            valid_time: Some(TimeInterval {
                start: Some(Timestamp {
                    seconds: 1_700_000_000,
                    nanos: 123,
                }),
                end: None,
            }),
            evidence_refs: vec![],
            reason: "corrected after direct inspection".to_owned(),
        }
    }

    #[test]
    fn model_run_json_receipts_reject_more_than_256_properties_at_admission() {
        assert_eq!(
            model_proposal_run_schema_registration().validator_manifest_sha256,
            [
                0x9b, 0x22, 0x9e, 0x44, 0x4e, 0x1a, 0xed, 0xd2, 0x1f, 0xcc, 0xd3, 0xff, 0xa6, 0x47,
                0x91, 0xf5, 0xa6, 0x61, 0xaf, 0x6e, 0x83, 0x7f, 0xb8, 0x20, 0xf9, 0xcd, 0xff, 0x56,
                0x3b, 0xc4, 0xc3, 0x26,
            ]
        );
        let oversized = model_run_json_object(257);
        for field in ["sampling_parameters_json", "safety_filters_json"] {
            let (sampling_parameters, safety_filters) = if field == "sampling_parameters_json" {
                (oversized.as_str(), r#"{"enabled":true}"#)
            } else {
                (r#"{"temperature":0}"#, oversized.as_str())
            };
            assert_eq!(
                validate_model_proposal_run_payload(
                    &model_run_payload(sampling_parameters, safety_filters),
                    DEFAULT_PAYLOAD_RESOURCE_LIMITS,
                ),
                Err(PayloadValidationError::SchemaViolation(
                    "invalid_model_run_json_receipt"
                )),
                "{field} must be bounded by property count"
            );
        }
    }

    fn model_run_payload(sampling_parameters: &str, safety_filters: &str) -> Vec<u8> {
        Struct {
            fields: BTreeMap::from([
                string_value("cache_status", "MISS"),
                string_value("calibration_domain", "visual-relation-demo"),
                string_value("completion_tokens", "32"),
                string_value("contract_version", "engram.model-proposal-run/v1"),
                string_value("cost_microusd", "0"),
                string_value("disposition", "PROPOSED"),
                string_value("domain_policy_epoch", "1"),
                string_value(
                    "domain_policy_sha256",
                    "a3138468c29488980e99a19cd74172cad11d499cb857dbc0170d1839dce38ee0",
                ),
                string_value("latency_us", "125000"),
                string_value("media_units", "1"),
                string_value("prompt_template_id", "vlm-claim-proposals-v1"),
                string_value("prompt_tokens", "128"),
                string_value("proposal_batch_json", "{}"),
                string_value("safety_filters_json", safety_filters),
                string_value("sampling_parameters_json", sampling_parameters),
                string_value("serving_runtime", "llama.cpp-b10567"),
            ]),
        }
        .encode_to_vec()
    }

    fn model_run_json_object(properties: usize) -> String {
        let mut object = serde_json::Map::new();
        for index in 0..properties {
            object.insert(format!("key{index}"), serde_json::Value::Bool(true));
        }
        serde_json::to_string(&serde_json::Value::Object(object)).unwrap()
    }

    fn string_value(key: &str, value: &str) -> (String, Value) {
        (
            key.to_owned(),
            Value {
                kind: Some(Kind::StringValue(value.to_owned())),
            },
        )
    }

    #[test]
    fn correction_payload_registration_accepts_one_bounded_owned_by_correction() {
        let registration = correction_schema_registration();
        assert_eq!(registration.event_type, CORRECTION_EVENT_TYPE);
        assert_eq!(registration.payload_type_url, CORRECTION_TYPE_URL);
        assert_eq!(registration.schema_version, CORRECTION_SCHEMA_VERSION);
        assert_ne!(registration.descriptor_sha256, [0; 32]);
        assert_ne!(registration.validator_manifest_sha256, [0; 32]);
        assert_eq!(
            validate_correction_payload(
                &correction_payload().encode_to_vec(),
                DEFAULT_PAYLOAD_RESOURCE_LIMITS,
            ),
            Ok(())
        );
    }

    #[test]
    fn correction_payload_preflights_collection_limit_before_decode() {
        assert_eq!(
            validate_correction_payload(
                &correction_payload().encode_to_vec(),
                PayloadResourceLimits {
                    max_nesting_depth: MAX_METADATA_NESTING_DEPTH,
                    max_collection_items: 0,
                },
            ),
            Err(PayloadValidationError::ResourceLimit {
                resource: PayloadResource::CollectionItems,
                actual: 1,
                maximum: 0,
            })
        );
    }

    #[test]
    fn correction_payload_preflights_nesting_limit_before_decode() {
        assert_eq!(
            validate_correction_payload(
                &correction_payload().encode_to_vec(),
                PayloadResourceLimits {
                    max_nesting_depth: 1,
                    max_collection_items: MAX_METADATA_NODES,
                },
            ),
            Err(PayloadValidationError::ResourceLimit {
                resource: PayloadResource::NestingDepth,
                actual: 2,
                maximum: 1,
            })
        );
    }

    #[test]
    fn correction_payload_registration_rejects_multi_target_and_scope_mismatch() {
        let mut multiple = correction_payload();
        multiple.target_claim_ids.push(uuid_v7_for_index(8));
        assert_eq!(
            validate_correction_payload(&multiple.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "one_target_claim_required"
            ))
        );

        let mut mismatched = correction_payload();
        mismatched.scope.as_mut().unwrap().purpose = "other-purpose".to_owned();
        assert_eq!(
            validate_correction_payload(
                &mismatched.encode_to_vec(),
                DEFAULT_PAYLOAD_RESOURCE_LIMITS,
            ),
            Err(PayloadValidationError::SchemaViolation(
                "context_scope_mismatch"
            ))
        );
    }

    #[test]
    fn correction_payload_rejects_missing_claim_target() {
        let mut payload = correction_payload();
        payload.target_claim_ids.clear();

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "one_target_claim_required"
            ))
        );
    }

    #[test]
    fn correction_payload_rejects_belief_target() {
        let mut payload = correction_payload();
        payload.target_belief_ids.push(uuid_v7_for_index(8));

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "belief_targets_unsupported"
            ))
        );
    }

    #[test]
    fn correction_payload_rejects_inline_evidence_reference() {
        let mut payload = correction_payload();
        payload.evidence_refs.push(EvidenceReference::default());

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "inline_evidence_unsupported"
            ))
        );
    }

    #[test]
    fn correction_payload_enforces_rationale_byte_boundary() {
        let mut payload = correction_payload();
        payload.reason = "r".repeat(MAX_CORRECTION_REASON_BYTES);
        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Ok(())
        );

        payload.reason.push('r');
        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("reason_invalid"))
        );
    }

    #[test]
    fn correction_payload_accepts_bounded_multiline_rationale() {
        let mut payload = correction_payload();
        payload.reason = "line one\nline two".to_owned();

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Ok(())
        );
    }

    #[test]
    fn correction_payload_rejects_empty_rationale() {
        let mut payload = correction_payload();
        payload.reason.clear();

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("reason_invalid"))
        );
    }

    #[test]
    fn correction_payload_rejects_non_entity_owned_by_value() {
        let mut payload = correction_payload();
        payload
            .correction
            .as_mut()
            .unwrap()
            .corrected_value
            .as_mut()
            .unwrap()
            .value = Some(scalar_value::Value::StringValue("Bob".to_owned()));

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "owned_by_entity_correction_required"
            ))
        );
    }

    #[test]
    fn correction_payload_rejects_empty_world_valid_interval() {
        let mut payload = correction_payload();
        let start = payload.valid_time.as_ref().unwrap().start;
        payload.valid_time.as_mut().unwrap().end = start;

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "valid_time_invalid"
            ))
        );
    }

    #[test]
    fn correction_payload_rejects_invalid_actor_identity() {
        let mut payload = correction_payload();
        payload.context.as_mut().unwrap().principal_id = vec![0x41; 16];

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("required_uuid_v7"))
        );
    }

    #[test]
    fn correction_payload_rejects_delegation_until_authority_can_bind_it() {
        let mut payload = correction_payload();
        payload.context.as_mut().unwrap().on_behalf_of_id = uuid_v7_for_index(8);

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "delegation_unsupported"
            ))
        );
    }

    #[test]
    fn correction_payload_rejects_missing_request_trace_identity() {
        let mut payload = correction_payload();
        payload.context.as_mut().unwrap().trace_id.clear();

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "request_trace_invalid"
            ))
        );
    }

    #[test]
    fn correction_payload_rejects_invalid_optional_scope_identity() {
        let mut payload = correction_payload();
        payload.scope.as_mut().unwrap().organization_id = vec![0x41; 16];

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("scope_invalid"))
        );
    }

    #[test]
    fn correction_payload_rejects_invalid_nested_scope_interval() {
        let mut payload = correction_payload();
        payload.scope.as_mut().unwrap().valid_time = Some(TimeInterval {
            start: Some(Timestamp {
                seconds: 1_700_000_000,
                nanos: -1,
            }),
            end: None,
        });

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("scope_invalid"))
        );
    }

    #[test]
    fn correction_payload_rejects_invalid_visibility_group() {
        let mut payload = correction_payload();
        payload.scope.as_mut().unwrap().visibility_groups = vec![String::new()];

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("scope_invalid"))
        );
    }

    #[test]
    fn correction_payload_rejects_duplicate_visibility_group() {
        let mut payload = correction_payload();
        payload.scope.as_mut().unwrap().visibility_groups =
            vec!["operators".to_owned(), "operators".to_owned()];

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("scope_invalid"))
        );
    }

    #[test]
    fn correction_payload_rejects_too_many_visibility_groups() {
        let mut payload = correction_payload();
        payload.scope.as_mut().unwrap().visibility_groups = (0..=MAX_VISIBILITY_GROUPS)
            .map(|index| format!("operators-{index}"))
            .collect();

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("scope_invalid"))
        );
    }

    #[test]
    fn correction_payload_rejects_unspecified_scope_privacy() {
        let mut payload = correction_payload();
        payload.scope.as_mut().unwrap().privacy_class = PrivacyClass::Unspecified as i32;

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation("scope_invalid"))
        );
    }

    #[test]
    fn correction_payload_rejects_mismatched_context_robot_identity() {
        let mut payload = correction_payload();
        payload.context.as_mut().unwrap().robot_id = uuid_v7_for_index(8);
        payload.scope.as_mut().unwrap().robot_id = uuid_v7_for_index(9);

        assert_eq!(
            validate_correction_payload(&payload.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS,),
            Err(PayloadValidationError::SchemaViolation(
                "context_scope_mismatch"
            ))
        );
    }

    #[test]
    fn correction_payload_rejects_missing_or_malformed_required_fields() {
        let mut invalid_target = correction_payload();
        invalid_target.target_claim_ids[0] = vec![0x41; 16];
        let mut invalid_subject = correction_payload();
        invalid_subject
            .correction
            .as_mut()
            .unwrap()
            .subject_entity_id = vec![0x41; 16];
        let mut wrong_predicate = correction_payload();
        wrong_predicate.correction.as_mut().unwrap().predicate = "located_at".to_owned();
        let mut invalid_entity = correction_payload();
        invalid_entity
            .correction
            .as_mut()
            .unwrap()
            .corrected_value
            .as_mut()
            .unwrap()
            .value = Some(scalar_value::Value::EntityId(vec![0x41; 16]));
        let mut tenant_mismatch = correction_payload();
        tenant_mismatch.context.as_mut().unwrap().tenant_id = uuid_v7_for_index(8);
        let mut missing_context = correction_payload();
        missing_context.context = None;
        let mut missing_scope = correction_payload();
        missing_scope.scope = None;
        let mut missing_correction = correction_payload();
        missing_correction.correction = None;
        let mut missing_interval = correction_payload();
        missing_interval.valid_time = None;

        for (index, (payload, code)) in [
            (invalid_target, "required_uuid_v7"),
            (invalid_subject, "owned_by_entity_correction_required"),
            (wrong_predicate, "owned_by_entity_correction_required"),
            (invalid_entity, "owned_by_entity_correction_required"),
            (tenant_mismatch, "context_scope_mismatch"),
            (missing_context, "context_required"),
            (missing_scope, "scope_required"),
            (missing_correction, "correction_required"),
            (missing_interval, "valid_time_required"),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                validate_correction_payload(
                    &payload.encode_to_vec(),
                    DEFAULT_PAYLOAD_RESOURCE_LIMITS,
                ),
                Err(PayloadValidationError::SchemaViolation(code)),
                "hostile case {index}"
            );
        }
    }

    #[test]
    fn golden_fixture_is_schema_valid_lossless_and_debug_redacted() {
        let validated = decode_and_validate(GOLDEN_WIRE, registry().as_slice()).unwrap();
        assert_eq!(validated.original_wire(), GOLDEN_WIRE);
        assert_eq!(
            immutable_content_projection(validated.event()).encode_to_vec(),
            GOLDEN_CONTENT
        );
        let debug = format!("{validated:?}");
        assert_eq!(
            debug,
            "SchemaValidatedEventEnvelope { wire_len: 901, event: \"<redacted>\", schema_receipt: \"<redacted>\" }"
        );
        assert!(!debug.contains("mcap://"));
    }

    #[test]
    fn schema_admission_carries_fixed_declared_artifact_provenance() {
        let registrations = [EventSchemaRegistration {
            event_type: GOLDEN_EVENT_TYPE,
            payload_type_url: GOLDEN_TYPE_URL,
            schema_version: GOLDEN_SCHEMA_VERSION,
            descriptor_sha256: [0x22; 32],
            validator_manifest_sha256: [0x33; 32],
            validator: validate_evidence_object_payload,
        }];
        let admission = SchemaAdmission::new(&registrations).unwrap();

        let from_wire = admission.decode(GOLDEN_WIRE).unwrap();
        let from_typed = admission.validate(event()).unwrap();
        let receipt = from_wire.schema_receipt();

        assert_eq!(receipt.format_version(), 1);
        assert_ne!(receipt.admission_profile_sha256(), &[0; 32]);
        assert_ne!(receipt.registry_snapshot_sha256(), &[0; 32]);
        assert_ne!(receipt.schema_entry_sha256(), &[0; 32]);
        assert_eq!(receipt.descriptor_sha256(), &[0x22; 32]);
        assert_eq!(receipt.validator_manifest_sha256(), &[0x33; 32]);
        assert_eq!(from_typed.schema_receipt(), receipt);
        assert_eq!(from_wire.original_wire(), GOLDEN_WIRE);
    }

    #[test]
    fn shared_schema_admission_receipt_matches_independent_known_vectors() {
        let registrations = registry();
        let admission = SchemaAdmission::new(&registrations).unwrap();
        let validated = admission.decode(GOLDEN_WIRE).unwrap();
        let receipt = validated.schema_receipt();

        assert_eq!(
            receipt.admission_profile_sha256(),
            &GOLDEN_ADMISSION_PROFILE_SHA256
        );
        assert_eq!(
            receipt.registry_snapshot_sha256(),
            &GOLDEN_REGISTRY_SNAPSHOT_SHA256
        );
        assert_eq!(receipt.schema_entry_sha256(), &GOLDEN_SCHEMA_ENTRY_SHA256);
        assert_eq!(
            receipt.descriptor_sha256(),
            &EVIDENCE_OBJECT_DESCRIPTOR_SHA256
        );
        assert_eq!(
            receipt.validator_manifest_sha256(),
            &GOLDEN_VALIDATOR_MANIFEST_SHA256
        );
    }

    #[test]
    fn registry_snapshot_is_order_independent_and_tracks_entry_revisions() {
        let primary = evidence_object_schema_registration();
        let secondary = EventSchemaRegistration {
            event_type: "engram.evidence.image.secondary",
            ..primary
        };
        let forward = [primary, secondary];
        let reverse = [secondary, primary];
        let forward_event = SchemaAdmission::new(&forward)
            .unwrap()
            .decode(GOLDEN_WIRE)
            .unwrap();
        let reverse_event = SchemaAdmission::new(&reverse)
            .unwrap()
            .decode(GOLDEN_WIRE)
            .unwrap();
        assert_eq!(
            forward_event.schema_receipt().registry_snapshot_sha256(),
            reverse_event.schema_receipt().registry_snapshot_sha256()
        );

        let mut changed = primary;
        changed.validator_manifest_sha256[0] ^= 1;
        let changed_registry = [changed, secondary];
        let changed_event = SchemaAdmission::new(&changed_registry)
            .unwrap()
            .decode(GOLDEN_WIRE)
            .unwrap();
        assert_ne!(
            changed_event.schema_receipt().schema_entry_sha256(),
            forward_event.schema_receipt().schema_entry_sha256()
        );
        assert_ne!(
            changed_event.schema_receipt().registry_snapshot_sha256(),
            forward_event.schema_receipt().registry_snapshot_sha256()
        );
    }

    #[test]
    fn schema_admission_rejects_missing_provenance_with_redacted_diagnostics() {
        let descriptor_missing = EventSchemaRegistration {
            event_type: "private-event-name",
            descriptor_sha256: [0; 32],
            ..evidence_object_schema_registration()
        };
        let registrations = [descriptor_missing];
        let error = SchemaAdmission::new(&registrations).unwrap_err();
        assert!(matches!(
            error,
            SchemaAdmissionConfigError::MissingProvenance {
                field: SchemaProvenanceField::DescriptorSha256,
                ..
            }
        ));
        assert!(!format!("{error:?}").contains(descriptor_missing.event_type));
        assert!(!error.to_string().contains(descriptor_missing.event_type));

        let validator_missing = EventSchemaRegistration {
            event_type: "another-private-event-name",
            validator_manifest_sha256: [0; 32],
            ..evidence_object_schema_registration()
        };
        let registrations = [validator_missing];
        let error = SchemaAdmission::new(&registrations).unwrap_err();
        assert!(matches!(
            error,
            SchemaAdmissionConfigError::MissingProvenance {
                field: SchemaProvenanceField::ValidatorManifestSha256,
                ..
            }
        ));
        assert!(!format!("{error:?}").contains(validator_missing.event_type));
        assert!(!error.to_string().contains(validator_missing.event_type));

        let invalid_key = EventSchemaRegistration {
            event_type: " surrounding-space ",
            ..evidence_object_schema_registration()
        };
        let registrations = [invalid_key];
        let error = SchemaAdmission::new(&registrations).unwrap_err();
        assert!(matches!(
            error,
            SchemaAdmissionConfigError::InvalidSchemaKey(_)
        ));
        assert!(!format!("{error:?}").contains(invalid_key.event_type));
        assert!(!error.to_string().contains(invalid_key.event_type));
    }

    #[test]
    fn registry_requires_exact_event_type_type_url_and_version() {
        for mutation in 0..3 {
            let mut candidate = event();
            match mutation {
                0 => candidate.event_type.push_str(".other"),
                1 => candidate
                    .payload
                    .as_mut()
                    .unwrap()
                    .type_url
                    .push_str(".Other"),
                _ => candidate.schema_version = "draft-0002".to_owned(),
            }
            let payload = candidate.payload.as_ref().unwrap();
            assert_eq!(
                error(&candidate),
                EventValidationError::UnregisteredSchema(OwnedEventSchemaKey {
                    event_type: candidate.event_type.clone(),
                    payload_type_url: payload.type_url.clone(),
                    schema_version: candidate.schema_version.clone(),
                })
            );
        }
    }

    #[test]
    fn duplicate_static_registry_keys_fail_closed_before_payload_validation() {
        let registration = registry()[0];
        let duplicate_registry = [registration, registration];
        assert!(matches!(
            SchemaAdmission::new(&duplicate_registry),
            Err(SchemaAdmissionConfigError::DuplicateRegistration(_))
        ));
    }

    #[test]
    fn schema_error_formatting_redacts_attacker_controlled_key_strings() {
        let mut candidate = event();
        candidate.event_type = "private-event\nforged-log-line".to_owned();
        candidate.schema_version = "private\tversion".to_owned();
        candidate.payload.as_mut().unwrap().type_url =
            "type.googleapis.com/private\rPayload".to_owned();

        let validation_error = error(&candidate);
        let debug = format!("{validation_error:?}");
        let display = validation_error.to_string();
        for secret in [
            candidate.event_type.as_str(),
            candidate.schema_version.as_str(),
            candidate.payload.as_ref().unwrap().type_url.as_str(),
        ] {
            assert!(!debug.contains(secret));
            assert!(!display.contains(secret));
        }
        assert!(debug.contains("event_type_bytes"));
        assert_eq!(display, "event/payload schema is unregistered");
        assert!(matches!(
            validation_error,
            EventValidationError::UnregisteredSchema(OwnedEventSchemaKey {
                event_type,
                payload_type_url,
                schema_version,
            }) if event_type == candidate.event_type
                && payload_type_url == candidate.payload.as_ref().unwrap().type_url
                && schema_version == candidate.schema_version
        ));
    }

    #[test]
    fn borrowed_schema_key_debug_redacts_attacker_controlled_strings() {
        let key = EventSchemaKey {
            event_type: "private-event\nforged-log-line",
            payload_type_url: "type.googleapis.com/private\rPayload",
            schema_version: "private\tversion",
        };

        let debug = format!("{key:?}");
        for secret in [key.event_type, key.payload_type_url, key.schema_version] {
            assert!(!debug.contains(secret));
        }
        assert!(debug.contains("event_type_bytes: 29"));
        assert!(debug.contains("payload_type_url_bytes: 35"));
        assert!(debug.contains("schema_version_bytes: 15"));
    }

    #[test]
    fn schema_registration_debug_redacts_attacker_controlled_strings() {
        let registration = EventSchemaRegistration {
            event_type: "private-event\nforged-log-line",
            payload_type_url: "type.googleapis.com/private\rPayload",
            schema_version: "private\tversion",
            ..evidence_object_schema_registration()
        };

        let debug = format!("{registration:?}");
        for secret in [
            registration.event_type,
            registration.payload_type_url,
            registration.schema_version,
        ] {
            assert!(!debug.contains(secret));
        }
        assert!(debug.contains("event_type_bytes: 29"));
        assert!(debug.contains("payload_type_url_bytes: 35"));
        assert!(debug.contains("schema_version_bytes: 15"));
        assert!(debug.contains("validator: \"<function>\""));
    }

    #[test]
    fn registered_payload_bytes_are_decoded_and_schema_validated() {
        let mut candidate = event();
        candidate.payload.as_mut().unwrap().value = vec![0xff];
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidPayload {
                source: PayloadValidationError::Malformed,
                ..
            }
        ));

        let mut candidate = event();
        let any = candidate.payload.as_mut().unwrap();
        let mut payload = EvidenceObject::decode(any.value.as_slice()).unwrap();
        payload.metadata = Some(list_metadata(MAX_METADATA_NODES - 1));
        any.value = payload.encode_to_vec();
        validate(&candidate).unwrap();
        decode_and_validate(&candidate.encode_to_vec(), registry().as_slice()).unwrap();

        let mut candidate = event();
        let any = candidate.payload.as_mut().unwrap();
        let mut payload = EvidenceObject::decode(any.value.as_slice()).unwrap();
        payload.evidence_id.clear();
        any.value = payload.encode_to_vec();
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidPayload {
                source: PayloadValidationError::SchemaViolation("required_uuid_v7"),
                ..
            }
        ));

        let mut candidate = event();
        let any = candidate.payload.as_mut().unwrap();
        let mut payload = EvidenceObject::decode(any.value.as_slice()).unwrap();
        payload.metadata = Some(list_metadata(MAX_METADATA_NODES));
        any.value = payload.encode_to_vec();
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidPayload {
                source: PayloadValidationError::ResourceLimit {
                    resource: PayloadResource::CollectionItems,
                    actual,
                    maximum: MAX_METADATA_NODES,
                },
                ..
            } if actual > MAX_METADATA_NODES
        ));
    }

    #[test]
    fn missing_text_and_uuid_fields_are_typed() {
        let mut candidate = event();
        candidate.event_id[6] = 0x60;
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidUuidV7(EventField::EventId)
        );

        let mut candidate = event();
        candidate.payload = None;
        assert_eq!(
            error(&candidate),
            EventValidationError::MissingField(EventField::Payload)
        );

        let mut candidate = event();
        candidate.event_type.push(' ');
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidText(EventField::EventType)
        );
    }

    #[test]
    fn robot_identity_and_sequence_require_complete_valid_tuple() {
        let mut candidate = event();
        candidate.robot_boot_id.clear();
        assert_eq!(
            error(&candidate),
            EventValidationError::IncompleteRobotIdentity
        );

        let mut candidate = event();
        candidate.robot_id[6] = 0x40;
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidUuidV7(EventField::RobotId)
        );

        let mut candidate = event();
        candidate.source_sequence = None;
        assert_eq!(
            error(&candidate),
            EventValidationError::IncompleteRobotIdentity
        );

        let mut candidate = event();
        candidate.robot_id.clear();
        candidate.robot_boot_id.clear();
        assert_eq!(
            error(&candidate),
            EventValidationError::IncompleteRobotIdentity
        );

        let mut candidate = event();
        candidate.robot_id.clear();
        candidate.robot_boot_id.clear();
        candidate.source_sequence = None;
        validate(&candidate).unwrap();

        let mut candidate = event();
        candidate.source_sequence = Some(0);
        validate(&candidate).unwrap();
    }

    #[test]
    fn text_boundaries_use_the_pinned_ascii_whitespace_set() {
        for boundary in [' ', '\t', '\n', '\u{000b}', '\u{000c}', '\r'] {
            assert!(has_surrounding_ascii_whitespace(&format!(
                "{boundary}value"
            )));
            assert!(has_surrounding_ascii_whitespace(&format!(
                "value{boundary}"
            )));
        }

        for boundary in ['\u{00a0}', '\u{2003}'] {
            assert!(!has_surrounding_ascii_whitespace(&format!(
                "{boundary}value{boundary}"
            )));
        }

        let mut candidate = event();
        candidate.event_type = format!("\u{00a0}{GOLDEN_EVENT_TYPE}\u{2003}");
        let exact_registration = [EventSchemaRegistration {
            event_type: &candidate.event_type,
            ..evidence_object_schema_registration()
        }];
        validate_event(&candidate, exact_registration.as_slice()).unwrap();
    }

    #[test]
    fn observed_and_recorded_timestamps_are_required_and_bounded() {
        let mut candidate = event();
        candidate.observed_at.as_mut().unwrap().nanos = 1_000_000_000;
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidTimestamp(EventField::ObservedAt)
        );

        let mut candidate = event();
        candidate.recorded_at = None;
        assert_eq!(
            error(&candidate),
            EventValidationError::MissingField(EventField::RecordedAt)
        );
    }

    #[test]
    fn hybrid_clock_is_required_and_named() {
        let mut candidate = event();
        candidate.hlc = None;
        assert_eq!(
            error(&candidate),
            EventValidationError::MissingField(EventField::HybridLogicalClock)
        );

        let mut candidate = event();
        candidate.hlc.as_mut().unwrap().node_id.clear();
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidHybridLogicalClock
        );
    }

    #[test]
    fn causal_parents_reject_invalid_self_duplicate_and_unsorted_ids() {
        let mut candidate = event();
        candidate.causal_parent_ids[0][6] = 0x60;
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidCausalParentId { index: 0 }
        );

        let mut candidate = event();
        candidate.causal_parent_ids[0] = candidate.event_id.clone();
        assert_eq!(error(&candidate), EventValidationError::SelfCausalParent);

        let mut candidate = event();
        candidate.causal_parent_ids[1] = candidate.causal_parent_ids[0].clone();
        assert_eq!(
            error(&candidate),
            EventValidationError::NonCanonicalCausalParents
        );

        let mut candidate = event();
        candidate.causal_parent_ids.swap(0, 1);
        assert_eq!(
            error(&candidate),
            EventValidationError::NonCanonicalCausalParents
        );
    }

    #[test]
    fn evidence_reference_rejects_hostile_ids_and_intervals() {
        let mut candidate = event();
        candidate.evidence_refs[0].evidence_id.clear();
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::InvalidEvidenceId,
                ..
            }
        ));

        let mut candidate = event();
        candidate.evidence_refs[0].start_time = None;
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::EndTimeWithoutStart,
                ..
            }
        ));

        let mut candidate = event();
        candidate.evidence_refs[0]
            .start_time
            .as_mut()
            .unwrap()
            .nanos = -1;
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::InvalidStartTime,
                ..
            }
        ));

        let mut candidate = event();
        let start_seconds = candidate.evidence_refs[0]
            .start_time
            .as_ref()
            .unwrap()
            .seconds;
        candidate.evidence_refs[0]
            .end_time
            .as_mut()
            .unwrap()
            .seconds = start_seconds - 1;
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::EndTimeBeforeStart,
                ..
            }
        ));

        let mut candidate = event();
        candidate.evidence_refs[0].frame_start = None;
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::EndFrameWithoutStart,
                ..
            }
        ));

        let mut candidate = event();
        candidate.evidence_refs[0].frame_start = Some(43);
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::EndFrameBeforeStart,
                ..
            }
        ));
    }

    #[test]
    fn evidence_reference_rejects_hostile_geometry() {
        let mut candidate = event();
        candidate.evidence_refs[0].region_2d.as_mut().unwrap().width = f64::NAN;
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::InvalidRegion2d,
                ..
            }
        ));

        let mut candidate = event();
        candidate.evidence_refs[0].region_3d = Some(Region3D {
            coordinate_frame: "frame".to_owned(),
            min_x_m: 0.0,
            min_y_m: 0.0,
            min_z_m: 0.0,
            max_x_m: 1.0,
            max_y_m: 1.0,
            max_z_m: 1.0,
        });
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::ConflictingRegions,
                ..
            }
        ));

        let mut candidate = event();
        candidate.evidence_refs[0].region_2d = None;
        candidate.evidence_refs[0].region_3d = Some(Region3D {
            coordinate_frame: "frame".to_owned(),
            min_x_m: 2.0,
            min_y_m: 0.0,
            min_z_m: 0.0,
            max_x_m: 1.0,
            max_y_m: 1.0,
            max_z_m: 1.0,
        });
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::InvalidRegion3d,
                ..
            }
        ));

        let mut candidate = event();
        candidate.evidence_refs[0].region_2d = None;
        candidate.evidence_refs[0].region_3d = Some(Region3D {
            coordinate_frame: " frame ".to_owned(),
            min_x_m: 0.0,
            min_y_m: 0.0,
            min_z_m: 0.0,
            max_x_m: 1.0,
            max_y_m: 1.0,
            max_z_m: 1.0,
        });
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::InvalidRegion3dCoordinateFrame,
                ..
            }
        ));

        let mut candidate = event();
        candidate.evidence_refs[0].coordinate_frame = " frame ".to_owned();
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::InvalidCoordinateFrame,
                ..
            }
        ));

        let mut candidate = event();
        let reference = &mut candidate.evidence_refs[0];
        reference.region_2d = None;
        reference.coordinate_frame = "map".to_owned();
        reference.region_3d = Some(Region3D {
            coordinate_frame: "map".to_owned(),
            min_x_m: 0.0,
            min_y_m: 0.0,
            min_z_m: 0.0,
            max_x_m: 1.0,
            max_y_m: 1.0,
            max_z_m: 1.0,
        });
        validate(&candidate).unwrap();
        candidate.evidence_refs[0]
            .region_3d
            .as_mut()
            .unwrap()
            .coordinate_frame = "odom".to_owned();
        assert!(matches!(
            error(&candidate),
            EventValidationError::InvalidEvidenceReference {
                violation: EvidenceViolation::ConflictingCoordinateFrames,
                ..
            }
        ));
    }

    #[test]
    fn trace_hash_signature_and_classifications_are_coupled_and_typed() {
        let mut candidate = event();
        candidate.trace_id.fill(0);
        assert_eq!(error(&candidate), EventValidationError::InvalidTraceId);

        let mut candidate = event();
        candidate.content_hash.truncate(31);
        assert_eq!(error(&candidate), EventValidationError::InvalidContentHash);

        let mut candidate = event();
        candidate.content_hash.clear();
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidSignature(SignatureViolation::ContentHashRequired)
        );

        let mut candidate = event();
        candidate.signature.as_mut().unwrap().algorithm.clear();
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidSignature(SignatureViolation::Algorithm)
        );

        let mut candidate = event();
        candidate.signature.as_mut().unwrap().key_id.clear();
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidSignature(SignatureViolation::KeyId)
        );

        let mut candidate = event();
        candidate.signature.as_mut().unwrap().value.clear();
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidSignature(SignatureViolation::Value)
        );

        let mut candidate = event();
        candidate.signature.as_mut().unwrap().signed_at = None;
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidSignature(SignatureViolation::SignedAt)
        );

        let mut candidate = event();
        candidate.privacy_class = PrivacyClass::Unspecified as i32;
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidClassification(EventField::PrivacyClass)
        );

        let mut candidate = event();
        candidate.retention_class = i32::MAX;
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidClassification(EventField::RetentionClass)
        );
    }

    #[test]
    fn unsigned_event_without_hash_or_signature_remains_structurally_valid() {
        let mut candidate = event();
        candidate.content_hash.clear();
        candidate.signature = None;
        validate(&candidate).unwrap();
    }

    #[test]
    fn raw_and_typed_envelope_size_boundaries_are_inclusive() {
        let mut at_limit = GOLDEN_WIRE.to_vec();
        at_limit.extend_from_slice(&[0xa2, 0x06]);
        let available = MAX_EVENT_ENVELOPE_BYTES - at_limit.len();
        let padding_len = available - encoded_varint_len(available);
        append_varint(&mut at_limit, padding_len);
        at_limit.resize(MAX_EVENT_ENVELOPE_BYTES, 0);
        assert_eq!(at_limit.len(), MAX_EVENT_ENVELOPE_BYTES);
        assert_eq!(
            decode_and_validate(&at_limit, registry().as_slice())
                .unwrap()
                .original_wire()
                .len(),
            MAX_EVENT_ENVELOPE_BYTES
        );

        let mut oversized = at_limit;
        oversized.push(0);
        assert_eq!(
            decode_and_validate(&oversized, registry().as_slice()).expect_err("oversized"),
            EventValidationError::EnvelopeTooLarge {
                actual: MAX_EVENT_ENVELOPE_BYTES + 1,
                maximum: MAX_EVENT_ENVELOPE_BYTES,
            }
        );

        let typed_at_limit = event_with_encoded_len(MAX_EVENT_ENVELOPE_BYTES);
        assert_eq!(typed_at_limit.encoded_len(), MAX_EVENT_ENVELOPE_BYTES);
        validate(&typed_at_limit).unwrap();

        let mut typed_oversized = typed_at_limit;
        let any = typed_oversized.payload.as_mut().unwrap();
        let mut payload = EvidenceObject::decode(any.value.as_slice()).unwrap();
        payload.uri.push('x');
        any.value = payload.encode_to_vec();
        let actual = typed_oversized.encoded_len();
        assert!(actual > MAX_EVENT_ENVELOPE_BYTES);
        assert_eq!(
            error(&typed_oversized),
            EventValidationError::EnvelopeTooLarge {
                actual,
                maximum: MAX_EVENT_ENVELOPE_BYTES,
            }
        );
    }

    #[test]
    fn typed_and_wire_collection_count_boundaries_are_inclusive() {
        let mut candidate = event();
        candidate.causal_parent_ids = canonical_causal_parent_ids(MAX_CAUSAL_PARENT_IDS);
        validate(&candidate).unwrap();
        decode_and_validate(&candidate.encode_to_vec(), registry().as_slice()).unwrap();
        candidate.causal_parent_ids.push(uuid_v7_for_index(
            u16::try_from(MAX_CAUSAL_PARENT_IDS).unwrap(),
        ));
        assert_eq!(
            error(&candidate),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::CausalParentIds,
                actual: MAX_CAUSAL_PARENT_IDS + 1,
                maximum: MAX_CAUSAL_PARENT_IDS,
            }
        );
        let wire = candidate.encode_to_vec();
        assert_eq!(
            decode_and_validate(&wire, registry().as_slice()).expect_err("causal count"),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::CausalParentIds,
                actual: MAX_CAUSAL_PARENT_IDS + 1,
                maximum: MAX_CAUSAL_PARENT_IDS,
            }
        );

        let mut candidate = event();
        candidate.evidence_refs = vec![candidate.evidence_refs[0].clone(); MAX_EVIDENCE_REFERENCES];
        validate(&candidate).unwrap();
        decode_and_validate(&candidate.encode_to_vec(), registry().as_slice()).unwrap();
        candidate
            .evidence_refs
            .push(candidate.evidence_refs[0].clone());
        assert_eq!(
            error(&candidate),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::EvidenceReferences,
                actual: MAX_EVIDENCE_REFERENCES + 1,
                maximum: MAX_EVIDENCE_REFERENCES,
            }
        );
        let wire = candidate.encode_to_vec();
        assert_eq!(
            decode_and_validate(&wire, registry().as_slice()).expect_err("evidence count"),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::EvidenceReferences,
                actual: MAX_EVIDENCE_REFERENCES + 1,
                maximum: MAX_EVIDENCE_REFERENCES,
            }
        );
    }

    #[test]
    fn unknown_group_depth_boundary_is_checked_before_prost_decode() {
        let mut at_limit = GOLDEN_WIRE.to_vec();
        append_nested_unknown_groups(&mut at_limit, MAX_UNKNOWN_GROUP_NESTING_DEPTH);
        let validated = decode_and_validate(&at_limit, registry().as_slice()).unwrap();
        assert_eq!(validated.original_wire(), at_limit);

        let mut over_limit = GOLDEN_WIRE.to_vec();
        append_nested_unknown_groups(&mut over_limit, MAX_UNKNOWN_GROUP_NESTING_DEPTH + 1);
        assert_eq!(
            decode_and_validate(&over_limit, registry().as_slice()).expect_err("group depth"),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::UnknownGroupNestingDepth,
                actual: MAX_UNKNOWN_GROUP_NESTING_DEPTH + 1,
                maximum: MAX_UNKNOWN_GROUP_NESTING_DEPTH,
            }
        );
    }

    #[test]
    fn recursive_metadata_depth_and_node_limits_are_preflighted() {
        let mut candidate = event();
        candidate.evidence_refs[0].metadata = Some(nested_struct(MAX_METADATA_NESTING_DEPTH));
        validate(&candidate).unwrap();
        decode_and_validate(&candidate.encode_to_vec(), registry().as_slice()).unwrap();

        candidate.evidence_refs[0].metadata = Some(nested_struct(MAX_METADATA_NESTING_DEPTH + 1));
        assert!(matches!(
            error(&candidate),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::MetadataNestingDepth,
                actual,
                maximum: MAX_METADATA_NESTING_DEPTH,
            } if actual > MAX_METADATA_NESTING_DEPTH
        ));
        let wire = candidate.encode_to_vec();
        assert!(matches!(
            decode_and_validate(&wire, registry().as_slice()).expect_err("metadata depth"),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::MetadataNestingDepth,
                actual,
                maximum: MAX_METADATA_NESTING_DEPTH,
            } if actual > MAX_METADATA_NESTING_DEPTH
        ));

        let mut candidate = event();
        candidate.evidence_refs[0].metadata = Some(list_metadata(MAX_METADATA_NODES - 1));
        validate(&candidate).unwrap();
        decode_and_validate(&candidate.encode_to_vec(), registry().as_slice()).unwrap();

        candidate.evidence_refs[0].metadata = Some(list_metadata(MAX_METADATA_NODES));
        assert!(matches!(
            error(&candidate),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::MetadataNodes,
                actual,
                maximum: MAX_METADATA_NODES,
            } if actual > MAX_METADATA_NODES
        ));
        let wire = candidate.encode_to_vec();
        assert!(matches!(
            decode_and_validate(&wire, registry().as_slice()).expect_err("metadata nodes"),
            EventValidationError::ResourceLimit {
                resource: EnvelopeResource::MetadataNodes,
                actual,
                maximum: MAX_METADATA_NODES,
            } if actual > MAX_METADATA_NODES
        ));
    }

    #[test]
    fn typed_depth_limit_precedes_recursive_prost_size_walk_on_a_small_stack() {
        let result = std::thread::Builder::new()
            .name("typed-depth-limit".to_owned())
            .stack_size(256 * 1024)
            .spawn(|| {
                let mut candidate = event();
                candidate.evidence_refs[0].metadata = Some(nested_struct(2_000));
                let result = validate(&candidate);
                // Dropping an intentionally hostile, caller-constructed tree is
                // itself recursive in generated Prost types. This regression is
                // scoped to proving that validation rejects it without walking
                // the unbounded tree through `encoded_len` first.
                std::mem::forget(candidate);
                result
            })
            .unwrap()
            .join()
            .expect("typed validation must not overflow the bounded test stack");
        assert_eq!(
            result,
            Err(EventValidationError::ResourceLimit {
                resource: EnvelopeResource::MetadataNestingDepth,
                actual: MAX_METADATA_NESTING_DEPTH + 1,
                maximum: MAX_METADATA_NESTING_DEPTH,
            })
        );
    }

    #[test]
    fn unknown_outer_fields_are_retained_but_not_claimed_as_canonical() {
        let mut unknown_wire = GOLDEN_WIRE.to_vec();
        unknown_wire.extend_from_slice(&[0xa0, 0x06, 0x01]);
        let validated = decode_and_validate(&unknown_wire, registry().as_slice()).unwrap();
        assert_eq!(validated.original_wire(), unknown_wire);
        assert_ne!(validated.event().encode_to_vec(), unknown_wire);
        assert_eq!(
            immutable_content_projection(validated.event()).encode_to_vec(),
            GOLDEN_CONTENT
        );
    }

    #[test]
    fn malformed_wire_is_a_decode_family_error() {
        let malformed = [0x0a, 0xff];
        assert!(matches!(
            decode_and_validate(&malformed, registry().as_slice()).expect_err("malformed"),
            EventValidationError::DecodeFailed(_)
        ));
    }

    #[test]
    fn into_unvalidated_parts_discards_receipt_and_validated_type_state() {
        let validated = decode_and_validate(GOLDEN_WIRE, registry().as_slice()).unwrap();
        let (event, wire) = validated.into_unvalidated_parts();
        assert_eq!(wire.as_ref(), GOLDEN_WIRE);
        assert_eq!(event.event_id, self::event().event_id);
    }

    fn list_metadata(list_items: usize) -> Struct {
        let values = vec![
            Value {
                kind: Some(Kind::NullValue(0)),
            };
            list_items
        ];
        let mut fields = BTreeMap::new();
        fields.insert(
            "items".to_owned(),
            Value {
                kind: Some(Kind::ListValue(ListValue { values })),
            },
        );
        Struct { fields }
    }

    const fn encoded_varint_len(mut value: usize) -> usize {
        let mut length = 1;
        while value >= 0x80 {
            value >>= 7;
            length += 1;
        }
        length
    }

    fn append_varint(output: &mut Vec<u8>, mut value: usize) {
        while value >= 0x80 {
            output.push(u8::try_from(value & 0x7f).unwrap() | 0x80);
            value >>= 7;
        }
        output.push(u8::try_from(value).unwrap());
    }

    fn append_nested_unknown_groups(output: &mut Vec<u8>, depth: usize) {
        let start_group_key = (100_usize << 3) | 3;
        let end_group_key = (100_usize << 3) | 4;
        for _ in 0..depth {
            append_varint(output, start_group_key);
        }
        for _ in 0..depth {
            append_varint(output, end_group_key);
        }
    }

    fn event_with_encoded_len(target: usize) -> EventEnvelope {
        let mut candidate = event();
        let mut payload =
            EvidenceObject::decode(candidate.payload.as_ref().unwrap().value.as_slice()).unwrap();
        for _ in 0..16 {
            candidate.payload.as_mut().unwrap().value = payload.encode_to_vec();
            let actual = candidate.encoded_len();
            if actual == target {
                return candidate;
            }
            if actual < target {
                payload.uri.push_str(&"x".repeat(target - actual));
            } else {
                payload.uri.truncate(
                    payload
                        .uri
                        .len()
                        .checked_sub(actual - target)
                        .expect("target must exceed the fixture's fixed-size fields"),
                );
            }
        }
        panic!("could not construct an event with encoded length {target}");
    }

    fn canonical_causal_parent_ids(count: usize) -> Vec<Vec<u8>> {
        (0..count)
            .map(|index| uuid_v7_for_index(u16::try_from(index).unwrap()))
            .collect()
    }

    fn uuid_v7_for_index(index: u16) -> Vec<u8> {
        let mut value = vec![0_u8; 16];
        value[6] = 0x70;
        value[8] = 0x80;
        value[14..].copy_from_slice(&index.to_be_bytes());
        value
    }

    fn nested_struct(depth: usize) -> Struct {
        let mut value = Value {
            kind: Some(Kind::NullValue(0)),
        };
        for index in 0..depth {
            let mut fields = BTreeMap::new();
            fields.insert(format!("level-{index}"), value);
            value = Value {
                kind: Some(Kind::StructValue(Struct { fields })),
            };
        }
        match value.kind.unwrap() {
            Kind::StructValue(value) => value,
            _ => unreachable!(),
        }
    }

    #[test]
    fn signature_without_content_hash_is_rejected_even_when_metadata_is_complete() {
        let mut candidate = event();
        candidate.content_hash.clear();
        candidate.signature = Some(Signature {
            algorithm: "Ed25519".to_owned(),
            key_id: vec![1; 16],
            value: vec![2; 64],
            signed_at: candidate.recorded_at,
        });
        assert_eq!(
            error(&candidate),
            EventValidationError::InvalidSignature(SignatureViolation::ContentHashRequired)
        );
    }
}
