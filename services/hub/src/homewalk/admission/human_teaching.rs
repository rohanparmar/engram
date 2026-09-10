//! Explicit one-entry HUMAN assertion receiver; never a Claim/qualification owner.

use engram_core::homewalk_human_teaching::{
    decode_human_teaching_assertion, human_teaching_schema_registrations,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;

use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    LocalHomewalkContext, SourceRole,
};
use crate::events::EventAppendResult;

/// Explicit local receiver retaining separate registry identity and role ceiling.
pub struct HumanTeachingAdmissionStore {
    store: HomewalkAdmissionStore<'static>,
}

impl HumanTeachingAdmissionStore {
    pub(crate) async fn authorize(&mut self, secret: &CapabilitySecret) -> Result<(), Error> {
        self.store
            .authorize(secret, CapabilityKind::Review)
            .await
            .map(|_| ())
    }

    /// Open the one-entry profile without upgrading any installed source policy.
    ///
    /// # Errors
    /// Rejects unavailable local storage, incompatible policy or invalid scope.
    pub async fn open_local_candidate(
        database_url: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Ok(Self {
            store: HomewalkAdmissionStore::open_local_candidate(
                database_url,
                context,
                human_teaching_schema_registrations(),
                policy,
            )
            .await?,
        })
    }

    /// Append one newly HUMAN-signed complete assertion Event without rewriting bytes.
    ///
    /// # Errors
    /// Denies invalid/currently unauthorized input without any Claim/Belief effects.
    pub async fn append_human_teaching_assertion(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
    ) -> Result<EventAppendResult, Error> {
        self.store
            .append_profiled_source(
                secret,
                CapabilityKind::Review,
                wire,
                super::postgres::SourceProfile::HumanTeaching,
            )
            .await
    }
}

pub(super) fn allows_payload(
    role: SourceRole,
    kind: CapabilityKind,
    event: &engram_core::proto::EventEnvelope,
) -> bool {
    let registration = human_teaching_schema_registrations()[0];
    role == SourceRole::Human
        && kind == CapabilityKind::Review
        && event.event_type == registration.event_type
        && event.schema_version == registration.schema_version
        && event
            .payload
            .as_ref()
            .is_some_and(|payload| payload.type_url == registration.payload_type_url)
}

pub(super) fn require_scope(
    context: &LocalHomewalkContext,
    event: &engram_core::proto::EventEnvelope,
) -> Result<(), Error> {
    let payload = event.payload.as_ref().ok_or(Error::InvalidEnvelope)?;
    let assertion =
        decode_human_teaching_assertion(&payload.value).map_err(|_| Error::InvalidEnvelope)?;
    let scope = assertion
        .teaching
        .as_ref()
        .and_then(|teaching| teaching.scope.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    if scope.tenant_id.as_slice() != context.tenant.as_bytes()
        || scope.site_id.as_slice() != context.site.as_bytes()
        || scope.purpose != context.purpose.as_str()
        || scope.privacy_class != context.privacy as i32
        || !scope.robot_id.is_empty()
    {
        return Err(Error::AccessDenied);
    }
    Ok(())
}
