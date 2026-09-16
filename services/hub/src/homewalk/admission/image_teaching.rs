//! Explicit new HUMAN image teaching source profile; semantic effects are separate.

use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    LocalHomewalkContext, SourceRole,
};
use crate::events::EventAppendResult;
use engram_core::homewalk_image_teaching::{
    decode_human_image_teaching, image_teaching_schema_registrations,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;

/// Independently selected receiver, preserving the old teaching source profile.
pub struct ImageTeachingAdmissionStore {
    store: HomewalkAdmissionStore<'static>,
}

impl ImageTeachingAdmissionStore {
    pub(crate) async fn authorize(&mut self, secret: &CapabilitySecret) -> Result<(), Error> {
        self.store
            .authorize(secret, CapabilityKind::Review)
            .await
            .map(|_| ())
    }

    /// Open explicitly installed source policy and scope without creating trust.
    /// # Errors
    /// Rejects incompatible configuration or unavailable storage.
    pub async fn open_local_candidate(
        database: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Ok(Self {
            store: HomewalkAdmissionStore::open_local_candidate(
                database,
                context,
                image_teaching_schema_registrations(),
                policy,
            )
            .await?,
        })
    }

    /// Retain one exact HUMAN-signed Event, without identity or Claim effects.
    /// # Errors
    /// Rejects unsupported or currently unauthorized source input.
    pub async fn append_image_teaching(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
    ) -> Result<EventAppendResult, Error> {
        self.store
            .append_profiled_source(
                secret,
                CapabilityKind::Review,
                wire,
                super::postgres::SourceProfile::ImageTeaching,
            )
            .await
    }
}

pub(super) fn allows_payload(
    role: SourceRole,
    kind: CapabilityKind,
    event: &engram_core::proto::EventEnvelope,
) -> bool {
    let schema = image_teaching_schema_registrations()[0];
    role == SourceRole::Human
        && kind == CapabilityKind::Review
        && event.event_type == schema.event_type
        && event.schema_version == schema.schema_version
        && event
            .payload
            .as_ref()
            .is_some_and(|payload| payload.type_url == schema.payload_type_url)
}

pub(super) fn require_scope(
    context: &LocalHomewalkContext,
    event: &engram_core::proto::EventEnvelope,
) -> Result<(), Error> {
    let payload = event.payload.as_ref().ok_or(Error::InvalidEnvelope)?;
    let intent = decode_human_image_teaching(&payload.value).map_err(|_| Error::InvalidEnvelope)?;
    if intent.scope.as_ref() != Some(&super::imports::receipt_scope(context)) {
        return Err(Error::AccessDenied);
    }
    Ok(())
}

/// Once-allocated canonical effects of one explicit HUMAN Event. This is not a Belief.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ImageTeachingResult {
    pub assertion_event_id: uuid::Uuid,
    pub source_import_id: uuid::Uuid,
    pub object_entity_id: uuid::Uuid,
    pub place_entity_id: uuid::Uuid,
    pub object_alias_id: Option<uuid::Uuid>,
    pub place_alias_id: Option<uuid::Uuid>,
    pub claim_id: uuid::Uuid,
}

mod claim;
mod consume;
mod correction;
mod effects;
mod history;
pub(super) mod image;
mod read;
pub use correction::{ImageCorrectionMemory, ImageCorrectionResult, ImageCorrectionSelection};
pub use image::ImageLineage;
pub use read::{ImageTeachingMemory, ImageTeachingQuery, ImageTeachingRead};

struct ImageSource {
    event: engram_core::proto::EventEnvelope,
    assertion: engram_core::proto::HomewalkHumanImageTeaching,
    wire_sha256: [u8; 32],
}
