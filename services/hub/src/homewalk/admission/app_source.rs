//! Explicit unsigned-app BRIDGE ingress. Retention is not native verification.
use engram_core::homewalk_admission::app_source_verification_schema_registrations;
use engram_core::proto::EventEnvelope;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;

use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    LocalHomewalkContext, SourceRole,
};
use crate::events::EventAppendResult;

/// Independently selected app source registry; historical receipts remain exact.
pub struct AppSourceAdmissionStore {
    store: HomewalkAdmissionStore<'static>,
}

impl AppSourceAdmissionStore {
    /// Open the explicit app profile under the supplied current local policy.
    /// # Errors
    /// Refuses invalid configuration, incompatible policy or unavailable storage.
    pub async fn open_local_candidate(
        database_url: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Ok(Self {
            store: HomewalkAdmissionStore::open_local_candidate(
                database_url,
                context,
                app_source_verification_schema_registrations(),
                policy,
            )
            .await?,
        })
    }

    pub(crate) async fn authorize(&mut self, secret: &CapabilitySecret) -> Result<(), Error> {
        let source = self.store.authorize(secret, CapabilityKind::Import).await?;
        if source.role() != SourceRole::Bridge {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }

    /// Retain the exact complete signed BRIDGE Event through the canonical owner.
    /// # Errors
    /// Refuses wrong profile/role/scope/signature or unavailable current permission.
    pub async fn append_source_verification(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
    ) -> Result<EventAppendResult, Error> {
        self.store
            .append_profiled_source(
                secret,
                CapabilityKind::Import,
                wire,
                super::postgres::SourceProfile::AppVerification,
            )
            .await
    }
}

pub(super) fn allows_payload(
    role: SourceRole,
    kind: CapabilityKind,
    event: &EventEnvelope,
) -> bool {
    let registration = app_source_verification_schema_registrations()[0];
    role == SourceRole::Bridge
        && kind == CapabilityKind::Import
        && event.event_type == registration.event_type
        && event.schema_version == registration.schema_version
        && event
            .payload
            .as_ref()
            .is_some_and(|payload| payload.type_url == registration.payload_type_url)
}
