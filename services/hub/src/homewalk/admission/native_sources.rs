//! Authenticated retained native inputs. Construction requires checked source receipts.

use std::collections::BTreeMap;

use engram_core::event::SchemaAdmission;
use engram_core::homewalk_admission::{
    aa9_source_verification_schema_registrations,
    app_2271d48_source_verification_schema_registrations,
    app_source_verification_schema_registrations,
    personal_b830c82_source_verification_schema_registrations,
    personal_bounded_source_verification_schema_registrations,
    personal_source_verification_schema_registrations, source_verification_schema_registration,
};
use engram_core::homewalk_source_import::{
    decode_app_2271d48_source_import_verification, decode_app_source_import_verification,
    decode_personal_b830c82_source_import_verification,
    decode_personal_bounded_source_import_verification, decode_personal_source_import_verification,
    decode_source_import_verification, SourceImportContract,
};
use engram_core::proto::{EventEnvelope, HomewalkSourceVerification};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use tokio_postgres::Transaction;

use super::review::{checked_payloads, recheck_review_access, ReviewAccess};
use super::{HomewalkAdmissionError as Error, LocalHomewalkContext};
use crate::homewalk::native_profile::NativeProfile;

/// Transaction-local source facts, never a reusable current-access permit.
/// The private constructor follows exact retained schema/integrity/policy checks.
pub(crate) struct RetainedNativeSources {
    sources: BTreeMap<Vec<u8>, Vec<u8>>,
    events: BTreeMap<Vec<u8>, EventEnvelope>,
    assertion_id: Vec<u8>,
    assertion: HomewalkSourceVerification,
    request_sha256: [u8; 32],
    manifest_sha256: [u8; 32],
    profile: NativeProfile,
}

impl RetainedNativeSources {
    pub(super) fn from_checked(
        sources: BTreeMap<Vec<u8>, Vec<u8>>,
        events: BTreeMap<Vec<u8>, EventEnvelope>,
        assertion_id: Vec<u8>,
        assertion: HomewalkSourceVerification,
        request_sha256: [u8; 32],
        manifest_sha256: &[u8],
    ) -> Result<Self, Error> {
        let event = events.get(&assertion_id).ok_or(Error::AccessDenied)?;
        let profile = registered_profile(event)?;
        if assertion.native_profile != profile.verification() {
            return Err(Error::AccessDenied);
        }
        for source in assertion
            .documents
            .iter()
            .map(|document| document.source.as_ref())
            .chain(
                assertion
                    .members
                    .iter()
                    .map(|member| member.source.as_ref()),
            )
        {
            let source = source.ok_or(Error::InvalidEnvelope)?;
            let ordinal = source.evidence_ref_ordinal.ok_or(Error::InvalidEnvelope)? as usize;
            if events
                .get(&source.event_id)
                .and_then(|event| event.evidence_refs.get(ordinal))
                .is_none()
            {
                return Err(Error::InvalidEnvelope);
            }
        }
        Ok(Self {
            sources,
            events,
            assertion_id,
            assertion,
            request_sha256,
            manifest_sha256: manifest_sha256
                .try_into()
                .map_err(|_| Error::InvalidEnvelope)?,
            profile,
        })
    }

    pub(crate) fn exact_sources(&self) -> &BTreeMap<Vec<u8>, Vec<u8>> {
        &self.sources
    }
    pub(crate) fn events(&self) -> &BTreeMap<Vec<u8>, EventEnvelope> {
        &self.events
    }
    pub(crate) fn assertion_event(&self) -> &EventEnvelope {
        self.events
            .get(&self.assertion_id)
            .expect("checked retained assertion Event")
    }
    pub(crate) fn assertion_wire(&self) -> &[u8] {
        &self
            .assertion_event()
            .payload
            .as_ref()
            .expect("checked retained assertion payload")
            .value
    }
    pub(crate) const fn assertion(&self) -> &HomewalkSourceVerification {
        &self.assertion
    }
    pub(crate) const fn request_sha256(&self) -> &[u8; 32] {
        &self.request_sha256
    }
    pub(crate) const fn manifest_sha256(&self) -> &[u8; 32] {
        &self.manifest_sha256
    }
    pub(crate) const fn profile(&self) -> NativeProfile {
        self.profile
    }
}

fn registered_profile(event: &EventEnvelope) -> Result<NativeProfile, Error> {
    // Select provenance from the exact registered triple, after its original
    // full receipt and current source attribution have been reproduced.
    [
        (
            NativeProfile::Fceb11b,
            source_verification_schema_registration(),
        ),
        (
            NativeProfile::Aa9aad6,
            aa9_source_verification_schema_registrations()[0],
        ),
        (
            NativeProfile::App8f16d1b,
            app_source_verification_schema_registrations()[0],
        ),
        (
            NativeProfile::App2271d48,
            app_2271d48_source_verification_schema_registrations()[0],
        ),
        (
            NativeProfile::Personal3def75f,
            personal_source_verification_schema_registrations()[0],
        ),
        (
            NativeProfile::PersonalB830c82,
            personal_b830c82_source_verification_schema_registrations()[0],
        ),
        (
            NativeProfile::PersonalBounded22ba9d8,
            personal_bounded_source_verification_schema_registrations()[0],
        ),
    ]
    .into_iter()
    .find_map(|(profile, registration)| {
        (event.event_type == registration.event_type
            && event.schema_version == registration.schema_version
            && event
                .payload
                .as_ref()
                .is_some_and(|payload| payload.type_url == registration.payload_type_url))
        .then_some(profile)
    })
    .ok_or(Error::AccessDenied)
}

pub(super) async fn resolve_source_import_for_access(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    admission: &SchemaAdmission<'_>,
    policy: &SourceAdmissionPolicySnapshot,
    access: ReviewAccess<'_>,
    wire: &[u8],
    contract: SourceImportContract,
) -> Result<RetainedNativeSources, Error> {
    recheck_review_access(tx, context, policy, access).await?;
    let request = contract
        .decode_request(wire)
        .map_err(|_| Error::InvalidEnvelope)?;
    let body = request.request();
    let sources =
        super::imports::accepted_sources(tx, context, admission, &body.source_event_ids).await?;
    if sources.len() != body.source_event_ids.len() {
        return Err(Error::AccessDenied);
    }
    let checked = checked_payloads(tx, context, admission, policy, &sources, true).await?;
    let profile = registered_profile(
        checked
            .events
            .get(&body.source_verification_event_id)
            .ok_or(Error::AccessDenied)?,
    )?;
    let decode = match profile {
        NativeProfile::Aa9aad6 => decode_source_import_verification,
        NativeProfile::App8f16d1b => decode_app_source_import_verification,
        NativeProfile::App2271d48 => decode_app_2271d48_source_import_verification,
        NativeProfile::Personal3def75f => decode_personal_source_import_verification,
        NativeProfile::PersonalB830c82 => decode_personal_b830c82_source_import_verification,
        NativeProfile::PersonalBounded22ba9d8 => decode_personal_bounded_source_import_verification,
        NativeProfile::Fceb11b => return Err(Error::AccessDenied),
    };
    let assertion = decode(
        checked
            .payloads
            .get(&body.source_verification_event_id)
            .ok_or(Error::AccessDenied)?,
        &request,
    )
    .map_err(|_| Error::InvalidEnvelope)?;
    let retained = RetainedNativeSources::from_checked(
        sources,
        checked.events,
        body.source_verification_event_id.clone(),
        assertion,
        *request.request_sha256(),
        &body.source_manifest_sha256,
    )?;
    recheck_review_access(tx, context, policy, access).await?;
    Ok(retained)
}
