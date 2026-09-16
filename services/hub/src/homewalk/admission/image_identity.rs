//! Explicit new HUMAN image identity source profile; semantic effects are separate.

use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    LocalHomewalkContext, SourceRole,
};
use crate::events::EventAppendResult;
use engram_core::homewalk_image_identity::{
    decode_human_image_identity, image_identity_schema_registrations,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;

/// Independently selected receiver, preserving the old teaching source profile.
pub struct ImageIdentityAdmissionStore {
    store: HomewalkAdmissionStore<'static>,
}

impl ImageIdentityAdmissionStore {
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
                image_identity_schema_registrations(),
                policy,
            )
            .await?,
        })
    }

    /// Retain one exact HUMAN-signed Event, without identity or Claim effects.
    /// # Errors
    /// Rejects unsupported or currently unauthorized source input.
    pub async fn append_image_identity(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
    ) -> Result<EventAppendResult, Error> {
        self.store
            .append_profiled_source(
                secret,
                CapabilityKind::Review,
                wire,
                super::postgres::SourceProfile::ImageIdentity,
            )
            .await
    }
}

pub(super) fn allows_payload(
    role: SourceRole,
    kind: CapabilityKind,
    event: &engram_core::proto::EventEnvelope,
) -> bool {
    let schema = image_identity_schema_registrations()[0];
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
    let intent = decode_human_image_identity(&payload.value).map_err(|_| Error::InvalidEnvelope)?;
    if intent.scope.as_ref() != Some(&super::imports::receipt_scope(context)) {
        return Err(Error::AccessDenied);
    }
    Ok(())
}

/// Once-allocated canonical identity effects, without a Claim or reusable permission.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ImageIdentityResult {
    pub assertion_event_id: uuid::Uuid,
    pub source_import_id: uuid::Uuid,
    pub entity_id: uuid::Uuid,
    pub alias_id: Option<uuid::Uuid>,
}

/// Fresh authorized original image lineage and an explicit HUMAN identity decision.
pub struct ImageIdentityMemory {
    pub effects: ImageIdentityResult,
    pub assertion: engram_core::proto::HomewalkHumanImageIdentity,
    pub reviewed_by_actor_id: uuid::Uuid,
    pub recorded_at: engram_core::claim::ExactTimestamp,
    pub checked_at: engram_core::claim::ExactTimestamp,
    pub original_image: super::image_teaching::ImageLineage,
}

struct ImageIdentitySource {
    event: engram_core::proto::EventEnvelope,
    assertion: engram_core::proto::HomewalkHumanImageIdentity,
    wire_sha256: [u8; 32],
}

impl ImageIdentitySource {
    fn kind(&self) -> Result<engram_core::entity::EntityType, Error> {
        match self.assertion.entity_type {
            3 => Ok(engram_core::entity::EntityType::ObjectInstance),
            4 => Ok(engram_core::entity::EntityType::Place),
            _ => Err(Error::InvalidEnvelope),
        }
    }
    fn endpoint(
        &self,
        effects: &ImageIdentityResult,
    ) -> Result<super::image_entities::ImageEntity<'_>, Error> {
        Ok(super::image_entities::ImageEntity {
            intent: self
                .assertion
                .identity
                .as_ref()
                .ok_or(Error::InvalidEnvelope)?,
            id: effects.entity_id,
            alias: effects.alias_id,
            kind: self.kind()?,
            assertion_event_id: effects.assertion_event_id,
        })
    }
}

mod effects;
mod transaction;
