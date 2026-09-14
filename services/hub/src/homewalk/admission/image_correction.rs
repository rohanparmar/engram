//! Explicit HUMAN correction source profile; canonical effects are separate.

use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    LocalHomewalkContext, SourceRole,
};
use crate::events::EventAppendResult;
use engram_core::homewalk_image_correction::{
    decode_human_image_correction, image_correction_schema_registrations,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;

/// Independently selected correction admission; old teaching profiles stay closed.
pub struct ImageCorrectionAdmissionStore {
    store: HomewalkAdmissionStore<'static>,
}

impl ImageCorrectionAdmissionStore {
    pub(crate) async fn authorize(&mut self, secret: &CapabilitySecret) -> Result<(), Error> {
        self.store
            .authorize(secret, CapabilityKind::Review)
            .await
            .map(|_| ())
    }

    /// Open the exact installed local policy; no new event-type permission is issued.
    /// # Errors
    /// Refuses incompatible policy/configuration or unavailable storage.
    pub async fn open_local_candidate(
        database: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Ok(Self {
            store: HomewalkAdmissionStore::open_local_candidate(
                database,
                context,
                image_correction_schema_registrations(),
                policy,
            )
            .await?,
        })
    }

    /// Retain a newly signed HUMAN correction Event without Claim/identity effects.
    /// # Errors
    /// Refuses missing current REVIEW/source permission or invalid exact input.
    pub async fn append_image_correction(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
    ) -> Result<EventAppendResult, Error> {
        self.store
            .append_profiled_source(
                secret,
                CapabilityKind::Review,
                wire,
                super::postgres::SourceProfile::ImageCorrection,
            )
            .await
    }
}

pub(super) fn allows_payload(
    role: SourceRole,
    kind: CapabilityKind,
    event: &engram_core::proto::EventEnvelope,
) -> bool {
    let schema = image_correction_schema_registrations()[0];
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
    let intent =
        decode_human_image_correction(&payload.value).map_err(|_| Error::InvalidEnvelope)?;
    if intent.scope.as_ref() != Some(&super::imports::receipt_scope(context)) {
        return Err(Error::AccessDenied);
    }
    Ok(())
}
