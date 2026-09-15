//! Explicit unsigned-app BRIDGE ingress. Retention is not native verification.
use engram_core::homewalk_admission::{
    app_2271d48_source_verification_schema_registrations,
    app_source_verification_schema_registrations,
    personal_b830c82_source_verification_schema_registrations,
    personal_bounded_source_verification_schema_registrations,
    personal_source_verification_schema_registrations,
};
use engram_core::proto::EventEnvelope;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;

use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    LocalHomewalkContext, SourceRole,
};
use crate::events::EventAppendResult;
use crate::homewalk::native_profile::NativeProfile;

/// Independently selected app source registry; historical receipts remain exact.
pub struct AppSourceAdmissionStore {
    store: HomewalkAdmissionStore<'static>,
    profile: NativeProfile,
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
        Self::open(database_url, context, policy, NativeProfile::App8f16d1b).await
    }

    /// Open only the independently registered 2271d48 app source profile.
    /// # Errors
    /// Refuses invalid configuration, incompatible policy or unavailable storage.
    pub async fn open_local_2271d48_candidate(
        database_url: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Self::open(database_url, context, policy, NativeProfile::App2271d48).await
    }

    /// Open only the separately registered personal 3def source assertion.
    /// # Errors
    /// Refuses incompatible scope/policy or unavailable canonical storage.
    pub async fn open_local_personal_candidate(
        database_url: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Self::open(
            database_url,
            context,
            policy,
            NativeProfile::Personal3def75f,
        )
        .await
    }

    /// Open only the separately registered personal b830c82 source assertion.
    /// # Errors
    /// Refuses incompatible scope/policy or unavailable canonical storage.
    pub async fn open_local_personal_b830c82_candidate(
        database_url: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Self::open(
            database_url,
            context,
            policy,
            NativeProfile::PersonalB830c82,
        )
        .await
    }

    /// Open only the separately registered bounded 22ba9d8 personal assertion.
    /// # Errors
    /// Refuses incompatible scope/policy or unavailable canonical storage.
    pub async fn open_local_personal_bounded_candidate(
        database_url: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Self::open(
            database_url,
            context,
            policy,
            NativeProfile::PersonalBounded22ba9d8,
        )
        .await
    }

    async fn open(
        database_url: &str,
        context: LocalHomewalkContext,
        policy: SourceAdmissionPolicySnapshot,
        profile: NativeProfile,
    ) -> Result<Self, Error> {
        Ok(Self {
            store: HomewalkAdmissionStore::open_local_candidate(
                database_url,
                context,
                match profile {
                    NativeProfile::App8f16d1b => app_source_verification_schema_registrations(),
                    NativeProfile::App2271d48 => {
                        app_2271d48_source_verification_schema_registrations()
                    }
                    NativeProfile::Personal3def75f => {
                        personal_source_verification_schema_registrations()
                    }
                    NativeProfile::PersonalB830c82 => {
                        personal_b830c82_source_verification_schema_registrations()
                    }
                    NativeProfile::PersonalBounded22ba9d8 => {
                        personal_bounded_source_verification_schema_registrations()
                    }
                    _ => return Err(Error::InvalidConfiguration),
                },
                policy,
            )
            .await?,
            profile,
        })
    }

    pub(crate) async fn authorize(
        &mut self,
        secret: &CapabilitySecret,
        current_2271d48: bool,
    ) -> Result<(), Error> {
        self.authorize_profile(
            secret,
            if current_2271d48 {
                NativeProfile::App2271d48
            } else {
                NativeProfile::App8f16d1b
            },
        )
        .await
    }

    pub(crate) async fn authorize_personal(
        &mut self,
        secret: &CapabilitySecret,
        profile: NativeProfile,
    ) -> Result<(), Error> {
        if !profile.is_personal() {
            return Err(Error::AccessDenied);
        }
        self.authorize_profile(secret, profile).await
    }

    async fn authorize_profile(
        &mut self,
        secret: &CapabilitySecret,
        profile: NativeProfile,
    ) -> Result<(), Error> {
        if self.profile != profile {
            return Err(Error::AccessDenied);
        }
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
    role == SourceRole::Bridge
        && kind == CapabilityKind::Import
        && [
            app_source_verification_schema_registrations()[0],
            app_2271d48_source_verification_schema_registrations()[0],
            personal_source_verification_schema_registrations()[0],
            personal_b830c82_source_verification_schema_registrations()[0],
            personal_bounded_source_verification_schema_registrations()[0],
        ]
        .iter()
        .any(|registration| {
            event.event_type == registration.event_type
                && event.schema_version == registration.schema_version
                && event
                    .payload
                    .as_ref()
                    .is_some_and(|payload| payload.type_url == registration.payload_type_url)
        })
}
