//! Actual native-source owner; current checks are never detachable permits.

mod access;
use access::{InstalledAccess, SourceUse};
mod human_teaching;
pub use human_teaching::NativeHumanTeaching;
pub(super) mod human_teaching_claim;
mod human_teaching_sources;
mod identity_review;
mod mapping;
mod qualification;
mod read;
mod source_import;
pub(super) use read::ReadSourceContext;
pub(super) use source_import::{SourceImportAttempt, EVIDENCE_WORK};

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use engram_core::claim::ExactTimestamp;
use engram_core::event::SchemaAdmission;
use engram_core::homewalk_native_material::{
    verify_native_material, NativeMaterialConsistency, NativeMaterialError, NativeMaterialInputs,
    NativeMaterialLimits,
};
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::proto::{
    ArtifactVersion, EventEnvelope, EvidenceKind, EvidenceObject, HomewalkImportPhase,
    HomewalkImportReceipt, HomewalkSourceSelection, HomewalkSourceVerification,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use prost::Message;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::native_sources::RetainedNativeSources;
use super::review::{resolve_reviews_for_access, RetainedReviews, ReviewAccess};
use super::{
    CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore, LocalHomewalkContext,
};
use crate::evidence::native_documents::{LocalNativeDocumentReader, NativeDocumentReadError};
use crate::evidence::native_documents::{VerifiedNativeDocumentBytes, VerifiedNativeMemberBytes};
use crate::evidence::{EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalogError};
use crate::homewalk::consent::{ConsentError, ConsentUseRequest, CurrentConsentJournal};
use crate::homewalk::native_installation::NativeVerifierInstallation;
use crate::homewalk::native_profile::NativeProfile;

/// Immutable trusted startup composition and separately credentialed consent
/// receiver. No HTTP installation, hot rotation, native execution or authority.
pub struct NativeImportOwner {
    context: EvidenceAccessContext,
    reader: LocalNativeDocumentReader<Box<dyn EvidenceAccessPolicy + Send + Sync>>,
    installation: Arc<NativeVerifierInstallation>,
    access: InstalledAccess,
    limits: NativeMaterialLimits,
    mappings: Option<crate::homewalk::identities::NativeIdentityMappingOwner>,
    read_only: bool,
}

impl fmt::Debug for NativeImportOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeImportOwner([REDACTED])")
    }
}

impl NativeImportOwner {
    pub(super) fn native_profile(&self) -> NativeProfile {
        self.installation.native_profile()
    }

    pub(crate) fn bounded_source_index_limits(&self) -> Option<engram_mcap_adapter::IndexLimits> {
        let profile = self.installation.native_profile();
        (profile == NativeProfile::PersonalBounded22ba9d8).then(|| profile.source_index_limits())
    }

    /// Explicit immutable startup opt-in; does not activate policy or create keys.
    /// Installing a read-only mapping owner permanently disables mutations on this owner.
    #[must_use]
    pub fn with_reviewed_mappings(
        mut self,
        owner: crate::homewalk::identities::NativeIdentityMappingOwner,
    ) -> Self {
        self.read_only |= owner.is_read_only();
        self.mappings = Some(owner);
        self
    }

    pub(super) fn require_writable(&self) -> Result<(), Error> {
        if self.read_only {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }

    /// Install the existing whole-DOCUMENT reader for one exact operator scope.
    /// Quiesce the owner before replacement; construction grants no source use.
    ///
    /// # Errors
    /// Rejects invalid trusted local source configuration or zero budgets.
    pub fn from_local_sources(
        context: &LocalHomewalkContext,
        document_manifest: &[u8],
        root: &Path,
        policy: impl EvidenceAccessPolicy + Send + Sync + 'static,
        installation: NativeVerifierInstallation,
        consent: CurrentConsentJournal,
        limits: NativeMaterialLimits,
    ) -> Result<Self, Error> {
        if limits.max_corpus_bytes == 0 || installation.native_profile() != consent.native_profile()
        {
            return Err(Error::InvalidConfiguration);
        }
        Self::from_installed_access(
            context,
            document_manifest,
            root,
            policy,
            installation,
            InstalledAccess::Participant(Box::new(consent)),
            limits,
        )
    }

    /// Install only the explicit personal policy, without a participant receiver.
    /// Source authentication, current controller/read access and evidence checks
    /// remain required during use; this constructor provisions no authority.
    /// # Errors
    /// Rejects other installation profiles, scope/controller mismatch or invalid bounds.
    pub fn from_personal_local_sources(
        context: &LocalHomewalkContext,
        document_manifest: &[u8],
        root: &Path,
        policy: impl EvidenceAccessPolicy + Send + Sync + 'static,
        installation: NativeVerifierInstallation,
        limits: NativeMaterialLimits,
    ) -> Result<Self, Error> {
        if limits.max_corpus_bytes != 0 {
            return Err(Error::InvalidConfiguration);
        }
        let personal = installation
            .check_personal_context(context)
            .map_err(|_| Error::InvalidConfiguration)?
            .clone();
        Self::from_installed_access(
            context,
            document_manifest,
            root,
            policy,
            installation,
            InstalledAccess::Personal(personal),
            limits,
        )
    }

    fn from_installed_access(
        context: &LocalHomewalkContext,
        document_manifest: &[u8],
        root: &Path,
        policy: impl EvidenceAccessPolicy + Send + Sync + 'static,
        installation: NativeVerifierInstallation,
        access: InstalledAccess,
        limits: NativeMaterialLimits,
    ) -> Result<Self, Error> {
        let profile = installation.native_profile();
        if !valid_limits(limits, profile) {
            return Err(Error::InvalidConfiguration);
        }
        let context = EvidenceAccessContext::new(
            *context.tenant_id().as_bytes(),
            *context.site_id().as_bytes(),
            *context.operator_actor_id().as_bytes(),
            context.purpose(),
        )
        .map_err(|_| Error::InvalidConfiguration)?;
        let policy: Box<dyn EvidenceAccessPolicy + Send + Sync> = Box::new(policy);
        let construct = if profile == NativeProfile::PersonalBounded22ba9d8 {
            LocalNativeDocumentReader::from_personal_bounded_manifest
        } else {
            LocalNativeDocumentReader::from_manifest
        };
        let reader = construct(document_manifest, context.clone(), root, policy)
            .map_err(|_| Error::InvalidConfiguration)?;
        Ok(Self {
            context,
            reader,
            installation: Arc::new(installation),
            access,
            limits,
            mappings: None,
            read_only: false,
        })
    }
}

impl HomewalkAdmissionStore<'_> {
    /// Reconcile the existing exact v2 request and permanent import keys.
    /// Actual byte verification advances only to `REVIEW_PENDING`. Every retry
    /// rechecks current access; nonterminal retries also reopen original bytes.
    /// Terminal quarantine stays terminal; no receipt is a reusable use permit.
    /// Existing v1/v2 routes and their MCAP-only catalog behavior are unchanged.
    ///
    /// # Errors
    /// Denies invalid/currently unauthorized inputs. Missing or corrupt evidence
    /// produces the existing typed pending/quarantine receipt. The 30-second
    /// deadline withholds effects but does not hard-cancel running blocking work;
    /// retry exact bytes to reconcile an ambiguous commit response.
    pub async fn reconcile_native_import(
        &mut self,
        secret: &CapabilitySecret,
        key: &str,
        wire: &[u8],
        profile: &WorldMemoryProfile,
        owner: &mut NativeImportOwner,
    ) -> Result<Vec<u8>, Error> {
        owner.require_writable()?;
        tokio::time::timeout(
            Duration::from_secs(30),
            self.reconcile_versioned_import(secret, key, wire, true, Some((profile, owner))),
        )
        .await
        .map_err(|_| Error::Database)?
    }
}

/// All references remain inside the one journal/effects transaction.
pub(super) struct NativeImportAttempt<'a, 'tx, 'registry> {
    pub tx: &'a Transaction<'tx>,
    pub context: &'a LocalHomewalkContext,
    pub admission: &'a SchemaAdmission<'registry>,
    pub policy: &'a SourceAdmissionPolicySnapshot,
    pub access: ReviewAccess<'a>,
    pub wire: &'a [u8],
    pub profile: &'a WorldMemoryProfile,
    pub evidence: Option<&'a dyn super::imports::ImportEvidenceVerifier>,
}

/// Only transaction and catalog context for shared exact-byte I/O helpers.
#[derive(Clone, Copy)]
pub(super) struct NativeSourceIo<'a, 'tx> {
    pub tx: &'a Transaction<'tx>,
    pub evidence: Option<&'a dyn super::imports::ImportEvidenceVerifier>,
    pub read_only: bool,
}

impl NativeImportAttempt<'_, '_, '_> {
    fn io(&self) -> NativeSourceIo<'_, '_> {
        NativeSourceIo {
            tx: self.tx,
            evidence: self.evidence,
            read_only: matches!(self.access, ReviewAccess::MemoryRead(_)),
        }
    }

    async fn resolve(&self) -> Result<RetainedReviews, Error> {
        resolve_reviews_for_access(
            self.tx,
            self.context,
            self.admission,
            self.policy,
            self.access,
            self.wire,
            self.profile,
        )
        .await
    }
}

pub(super) enum NativeImportFailure {
    Admission(Error),
    Evidence(EvidenceCatalogError),
}
impl From<Error> for NativeImportFailure {
    fn from(error: Error) -> Self {
        Self::Admission(error)
    }
}
impl From<NativeDocumentReadError> for NativeImportFailure {
    fn from(error: NativeDocumentReadError) -> Self {
        use NativeDocumentReadError as D;
        match error {
            D::InvalidConfiguration => Self::Admission(Error::InvalidConfiguration),
            D::ScopeMismatch | D::PolicyDenied => Self::Admission(Error::AccessDenied),
            D::InvalidReference => Self::Evidence(EvidenceCatalogError::InvalidReference),
            D::NotFound => Self::Evidence(EvidenceCatalogError::NotFound),
            D::ContentChanged => Self::Evidence(EvidenceCatalogError::ContentChanged),
            D::ResourceLimit => Self::Evidence(EvidenceCatalogError::LimitExceeded),
            D::SourceUnavailable | D::StorageUnavailable => {
                Self::Evidence(EvidenceCatalogError::StorageUnavailable)
            }
        }
    }
}
impl From<NativeMaterialError> for NativeImportFailure {
    fn from(error: NativeMaterialError) -> Self {
        use NativeMaterialError as M;
        Self::Evidence(match error {
            M::ResourceLimit => EvidenceCatalogError::LimitExceeded,
            M::DocumentMismatch
            | M::DigestMismatch
            | M::ManifestMismatch
            | M::MemberMismatch
            | M::ReceiptMismatch => EvidenceCatalogError::ContentChanged,
            M::InvalidAssertion
            | M::InvalidDocument
            | M::NotManifestArtifact
            | M::AuthenticationMismatch
            | M::ConsentMismatch
            | M::PersonalPolicyMismatch
            | M::ExportMismatch => EvidenceCatalogError::InvalidReference,
        })
    }
}

/// Private transaction-local evidence, deliberately not publicly constructible.
pub(super) struct NativeImportVerification {
    retained: RetainedReviews,
    material: NativeMaterialConsistency,
    request: ConsentUseRequest,
    installation: ArtifactVersion,
    evidence_ids: Vec<Vec<u8>>,
    input_bytes: usize,
    ancillary: Vec<mapping::AncillarySource>,
    selected_evidence: Option<super::native_evidence::PreparedEvidence>,
}
impl NativeImportOwner {
    pub(super) async fn advance_receipt(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        receipt: &mut HomewalkImportReceipt,
    ) -> Result<Option<NativeImportVerification>, Error> {
        match tokio::time::timeout(Duration::from_secs(20), self.verify_sources(attempt)).await {
            Ok(Ok(mut result)) => {
                Box::pin(self.apply_reviewed_mappings(attempt, &mut result, receipt)).await?;
                receipt
                    .verified_evidence_ids
                    .clone_from(&result.evidence_ids);
                receipt.phase = HomewalkImportPhase::ReviewPending as i32;
                return Ok(Some(result));
            }
            Ok(Err(NativeImportFailure::Admission(error))) => return Err(error),
            Ok(Err(NativeImportFailure::Evidence(error))) => {
                super::imports::evidence_failure(receipt, error)?;
            }
            Err(_) => {
                super::imports::evidence_failure(
                    receipt,
                    EvidenceCatalogError::StorageUnavailable,
                )?;
            }
        }
        // A negative receipt is metadata only, but must not return through
        // withdrawn consent or hidden retained sources.
        self.recheck_failed_attempt(attempt).await?;
        Ok(None)
    }

    async fn verify_sources(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
    ) -> Result<NativeImportVerification, NativeImportFailure> {
        let verified = self.prepare_sources(attempt).await?;
        self.recheck(attempt, &verified).await?;
        Ok(verified)
    }

    // Receiver transactions must finish for every import before any outer
    // consent lock is acquired. Existing Import callers retain verify+recheck.
    async fn prepare_sources(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
    ) -> Result<NativeImportVerification, NativeImportFailure> {
        self.prepare_sources_selected(attempt, None).await
    }

    async fn prepare_sources_selected(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        selected: Option<super::NativeEvidenceSelection>,
    ) -> Result<NativeImportVerification, NativeImportFailure> {
        self.check_scope(attempt.context)?;
        let retained = attempt.resolve().await?;
        let at = database_time(attempt.tx).await?;
        let installation = Arc::clone(&self.installation);
        let profile = installation.native_profile();
        let binding = installation
            .bind(attempt.context, &retained, at)
            .map_err(|_| Error::AccessDenied)?;
        let assertion = binding.assertion();
        let sources = retained.native_sources();
        let assertion_bytes = assertion_wire(&retained)?;
        // Declared whole-object/repeated-member costs are charged before I/O.
        let catalog_bytes = catalog_read_bytes(sources, assertion)?;
        let assertion_len = assertion_bytes.len();
        preflight(
            assertion,
            assertion_len,
            0,
            catalog_bytes,
            self.limits,
            profile,
        )?;
        let request = consent_request(attempt.context, &retained, assertion)?;
        let corpus = self
            .access
            .participant()?
            .retained_before_io(&request)
            .await
            .map_err(consent_error)?;
        let input_bytes = preflight(
            assertion,
            assertion_len,
            corpus.exact_bytes().len(),
            catalog_bytes,
            self.limits,
            profile,
        )?;
        let io = attempt.io();
        let source_use = SourceUse::Participant(&request);
        let documents = self
            .read_documents(&io, sources, assertion, source_use)
            .await?;
        if let Some(selection) = selected {
            selection.require_membership(assertion, &retained)?;
        }
        let (members, selected_evidence) = self
            .read_members(&io, sources, assertion, source_use, selected)
            .await?;
        let evidence_ids = evidence_ids(sources, &documents, &members)?;
        let context = attempt.context.clone();
        let limits = self.limits;
        // The core parses bounded exact inputs off the async executor. Timing out
        // the caller withholds effects; already running CPU work is not cancelled.
        let verified = tokio::task::spawn_blocking(move || {
            let binding = installation
                .bind(&context, &retained, at)
                .map_err(|_| Error::AccessDenied)?;
            let document_slices: [&[u8]; 10] = documents
                .iter()
                .map(VerifiedNativeDocumentBytes::bytes)
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| Error::InvalidEnvelope)?;
            let member_slices = members
                .iter()
                .map(VerifiedNativeMemberBytes::bytes)
                .collect::<Vec<_>>();
            let material = verify_native_material(
                NativeMaterialInputs {
                    assertion_wire: assertion_wire(&retained)?,
                    documents: document_slices,
                    selected_members: &member_slices,
                    consent_corpus: corpus.exact_bytes(),
                    authentication: binding.authentication(),
                },
                limits,
            )?;
            if material.historical_request().tenant_id != binding.native_tenant_id()
                || material.historical_request().site_id != binding.native_site_id()
                || material.historical_request().purpose != binding.native_export_purpose()
                || material.manifest().site_id() != binding.native_site_id()
            {
                return Err(NativeImportFailure::Admission(Error::AccessDenied));
            }
            let installation = binding.descriptor_reference().clone();
            Ok(NativeImportVerification {
                retained,
                material,
                request,
                installation,
                evidence_ids,
                input_bytes,
                ancillary: Vec::new(),
                selected_evidence,
            })
        })
        .await
        .map_err(|_| NativeImportFailure::Evidence(EvidenceCatalogError::StorageUnavailable))??;
        Ok(verified)
    }

    pub(super) async fn recheck(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &NativeImportVerification,
    ) -> Result<(), Error> {
        self.check_scope(attempt.context)?;
        self.installation
            .check_installation_time(database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)?;
        // Acquire the consent session lock before re-resolving source visibility:
        // a withdrawal/owner-lock wait must not freeze an earlier policy read.
        self.access
            .participant()?
            .check_current_in_transaction(
                attempt.tx,
                &verified.request,
                verified.material.manifest(),
            )
            .await
            .map_err(consent_error)?;
        // Do not replace this with a controller-only recheck: every retained
        // source, Actor, policy receipt and exact evidence ordinal must survive.
        let current = attempt.resolve().await?;
        if current.exact_sources() != verified.retained.exact_sources()
            || current.request().original_wire() != verified.retained.request().original_wire()
        {
            return Err(Error::AccessDenied);
        }
        self.recheck_evidence(
            &attempt.io(),
            current.native_sources(),
            verified.material.assertion(),
        )
        .await?;
        Box::pin(self.recheck_mapping_sources(attempt, verified)).await?;
        let binding = self
            .installation
            .bind(attempt.context, &current, database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)?;
        if binding.assertion() != verified.material.assertion()
            || binding.descriptor_reference() != &verified.installation
        {
            return Err(Error::AccessDenied);
        }
        self.access
            .participant()?
            .check_current_in_transaction(
                attempt.tx,
                &verified.request,
                verified.material.manifest(),
            )
            .await
            .map_err(consent_error)?;
        // A fresh clock follows any consent lock wait and post-write validation.
        binding
            .recheck_time(database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)
    }

    async fn read_documents(
        &mut self,
        attempt: &NativeSourceIo<'_, '_>,
        retained: &RetainedNativeSources,
        assertion: &HomewalkSourceVerification,
        request: SourceUse<'_>,
    ) -> Result<Vec<VerifiedNativeDocumentBytes>, NativeImportFailure> {
        let mut documents = Vec::with_capacity(assertion.documents.len());
        for declared in &assertion.documents {
            self.check_source_io(attempt.tx, request).await?;
            let source = declared.source.as_ref().ok_or(Error::InvalidEnvelope)?;
            let exact = retained
                .exact_sources()
                .get(&source.event_id)
                .ok_or(Error::AccessDenied)?;
            let document = self
                .reader
                .read_in_transaction(attempt.tx, &self.context, declared, exact)
                .await?;
            self.check_source_io(attempt.tx, request).await?;
            if document.source() != source
                || document.role() as i32 != declared.role
                || document.sha256().as_slice() != declared.exact_sha256
                || document.byte_count() != declared.byte_count
            {
                return Err(NativeMaterialError::DocumentMismatch.into());
            }
            documents.push(document);
        }
        Ok(documents)
    }

    async fn recheck_evidence(
        &self,
        attempt: &NativeSourceIo<'_, '_>,
        retained: &RetainedNativeSources,
        assertion: &HomewalkSourceVerification,
    ) -> Result<(), Error> {
        let documents = assertion.documents.iter().map(|document| {
            (
                document.source.as_ref(),
                document.exact_sha256.as_slice(),
                document.byte_count,
            )
        });
        let members = assertion.members.iter().map(|member| {
            (
                member.source.as_ref(),
                member.exact_sha256.as_slice(),
                member.byte_count,
            )
        });
        for (source, digest, bytes) in documents.chain(members) {
            let source = source.ok_or(Error::InvalidEnvelope)?;
            let exact = retained
                .exact_sources()
                .get(&source.event_id)
                .ok_or(Error::AccessDenied)?;
            self.reader
                .recheck_in_transaction(attempt.tx, &self.context, source, digest, bytes, exact)
                .await
                .map_err(|_| Error::AccessDenied)?;
            if is_mcap_source(exact)? {
                recheck_catalog(attempt, &self.context, source, exact).await?;
            }
        }
        Ok(())
    }

    async fn read_members(
        &mut self,
        attempt: &NativeSourceIo<'_, '_>,
        retained: &RetainedNativeSources,
        assertion: &HomewalkSourceVerification,
        request: SourceUse<'_>,
        selected: Option<super::NativeEvidenceSelection>,
    ) -> Result<
        (
            Vec<VerifiedNativeMemberBytes>,
            Option<super::native_evidence::PreparedEvidence>,
        ),
        NativeImportFailure,
    > {
        let mut members = Vec::with_capacity(assertion.members.len());
        let mut selected_evidence = None;
        for declared in &assertion.members {
            self.check_source_io(attempt.tx, request).await?;
            let source = declared.source.as_ref().ok_or(Error::InvalidEnvelope)?;
            let exact = retained
                .exact_sources()
                .get(&source.event_id)
                .ok_or(Error::AccessDenied)?;
            let member = self
                .reader
                .read_member_in_transaction(attempt.tx, &self.context, declared, exact)
                .await?;
            if member.is_mcap() {
                self.check_source_io(attempt.tx, request).await?;
                let verifier = attempt.evidence.ok_or(NativeImportFailure::Evidence(
                    EvidenceCatalogError::StorageUnavailable,
                ))?;
                if verifier.access_context() != &self.context {
                    return Err(Error::AccessDenied.into());
                }
                let event =
                    Uuid::from_slice(&source.event_id).map_err(|_| Error::InvalidEnvelope)?;
                let ordinal = source.evidence_ref_ordinal.ok_or(Error::InvalidEnvelope)? as usize;
                let resolved = if attempt.read_only {
                    verifier.verify_existing(event, ordinal, exact).await
                } else {
                    verifier.verify(event, ordinal, exact).await
                }
                .map_err(NativeImportFailure::Evidence)?;
                if resolved.evidence_id().as_bytes().as_slice() != evidence_id(retained, source)?
                    || resolved.content().as_bytes() != member.sha256()
                    || resolved.file_bytes() != member.byte_count()
                {
                    return Err(NativeMaterialError::MemberMismatch.into());
                }
                if let Some(selection) = selected.filter(|selection| {
                    source.event_id == selection.event.as_bytes()
                        && source.evidence_ref_ordinal == Some(u32::from(selection.ordinal))
                }) {
                    let reference = retained
                        .events()
                        .get(&source.event_id)
                        .and_then(|event| event.evidence_refs.get(usize::from(selection.ordinal)))
                        .ok_or(Error::AccessDenied)?;
                    if selected_evidence.is_some() {
                        return Err(Error::AccessDenied.into());
                    }
                    selected_evidence = Some(super::native_evidence::PreparedEvidence::new(
                        selection, exact, reference, &resolved,
                    )?);
                }
                recheck_catalog(attempt, &self.context, source, exact).await?;
            }
            self.check_source_io(attempt.tx, request).await?;
            if member.source() != source
                || member.manifest_artifact_id() != declared.manifest_artifact_id
                || member.sha256().as_slice() != declared.exact_sha256
                || member.byte_count() != declared.byte_count
            {
                return Err(NativeMaterialError::MemberMismatch.into());
            }
            members.push(member);
        }
        if selected.is_some() && selected_evidence.is_none() {
            return Err(Error::AccessDenied.into());
        }
        Ok((members, selected_evidence))
    }

    pub(super) async fn recheck_failed_attempt(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
    ) -> Result<(), Error> {
        self.check_scope(attempt.context)?;
        let retained = attempt.resolve().await?;
        let binding = self
            .installation
            .bind(attempt.context, &retained, database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)?;
        let request = consent_request(attempt.context, &retained, binding.assertion())?;
        self.access
            .participant()?
            .check_negative_receipt_in_transaction(attempt.tx, &request)
            .await
            .map_err(consent_error)?;
        // The consent lock belongs to the receipt transaction. Re-resolve after
        // its wait, then refresh the clock after any further source lookup.
        let current = attempt.resolve().await?;
        if current.exact_sources() != retained.exact_sources()
            || current.request().original_wire() != retained.request().original_wire()
        {
            return Err(Error::AccessDenied);
        }
        self.access
            .participant()?
            .check_negative_receipt_in_transaction(attempt.tx, &request)
            .await
            .map_err(consent_error)?;
        binding
            .recheck_time(database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)
    }

    fn check_scope(&self, context: &LocalHomewalkContext) -> Result<(), Error> {
        if self.context.tenant_id() != context.tenant_id().as_bytes()
            || self.context.site_id() != context.site_id().as_bytes()
            || self.context.actor_id() != context.operator_actor_id().as_bytes()
            || self.context.purpose() != context.purpose()
        {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }
}

fn assertion_wire(retained: &RetainedReviews) -> Result<&[u8], Error> {
    retained
        .events()
        .get(&retained.request().request().source_verification_event_id)
        .and_then(|event| event.payload.as_ref())
        .map(|payload| payload.value.as_slice())
        .ok_or(Error::AccessDenied)
}

fn consent_request(
    context: &LocalHomewalkContext,
    retained: &RetainedReviews,
    assertion: &HomewalkSourceVerification,
) -> Result<ConsentUseRequest, Error> {
    let inner = retained
        .request()
        .request()
        .import_request
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    ConsentUseRequest::new(
        context.operator_actor_id(),
        context.purpose(),
        &assertion.source_session_id,
        assertion.imported_revision,
        inner
            .source_manifest_sha256
            .as_slice()
            .try_into()
            .map_err(|_| Error::InvalidEnvelope)?,
        *retained.request().request_sha256(),
    )
    .map_err(consent_error)
}

fn evidence_ids(
    retained: &RetainedNativeSources,
    documents: &[VerifiedNativeDocumentBytes],
    members: &[VerifiedNativeMemberBytes],
) -> Result<Vec<Vec<u8>>, Error> {
    let mut ids = Vec::new();
    for source in documents
        .iter()
        .map(VerifiedNativeDocumentBytes::source)
        .chain(members.iter().map(VerifiedNativeMemberBytes::source))
    {
        ids.push(evidence_id(retained, source)?);
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn evidence_id(
    retained: &RetainedNativeSources,
    source: &HomewalkSourceSelection,
) -> Result<Vec<u8>, Error> {
    let ordinal = source.evidence_ref_ordinal.ok_or(Error::InvalidEnvelope)? as usize;
    retained
        .events()
        .get(&source.event_id)
        .and_then(|event| event.evidence_refs.get(ordinal))
        .map(|reference| reference.evidence_id.clone())
        .ok_or(Error::AccessDenied)
}

pub(super) async fn database_time(tx: &Transaction<'_>) -> Result<ExactTimestamp, Error> {
    let at: DateTime<Utc> = tx
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .map_err(|_| Error::Database)?
        .get(0);
    ExactTimestamp::new(at.timestamp(), at.timestamp_subsec_nanos()).map_err(|_| Error::Database)
}

fn consent_error(error: ConsentError) -> Error {
    match error {
        ConsentError::InvalidConfiguration => Error::InvalidConfiguration,
        ConsentError::AuthorityUnavailable | ConsentError::Database => Error::Database,
        ConsentError::InvalidCommand | ConsentError::AccessDenied => Error::AccessDenied,
        ConsentError::Conflict => Error::Conflict,
    }
}

fn valid_limits(limits: NativeMaterialLimits, profile: NativeProfile) -> bool {
    limits.max_input_bytes > 0
        && limits.max_document_bytes > 0
        && (1..=profile.archive_byte_limit()).contains(&limits.archive.max_archive_bytes)
        && (1..=profile.archive_byte_limit()).contains(&limits.archive.max_decoded_bytes)
        && (1..=65_536).contains(&limits.archive.max_members)
        && limits.tree.max_document_bytes > 0
        && limits.tree.max_json_nodes > 0
        && limits.tree.max_json_depth > 0
        && limits.tree.max_leaves > 0
        && limits.tree.max_tree_nodes > 0
        && limits.tree.max_member_bytes > 0
        && limits.tree.max_selected_bytes > 0
        && limits.tree.max_leaf_bytes > 0
}

fn preflight(
    assertion: &HomewalkSourceVerification,
    assertion_bytes: usize,
    corpus_bytes: usize,
    catalog_bytes: usize,
    limits: NativeMaterialLimits,
    profile: NativeProfile,
) -> Result<usize, NativeMaterialError> {
    let mut total = assertion_bytes
        .checked_add(corpus_bytes)
        .and_then(|bytes| bytes.checked_add(catalog_bytes))
        .ok_or(NativeMaterialError::ResourceLimit)?;
    if corpus_bytes > limits.max_corpus_bytes.min(67_108_864) {
        return Err(NativeMaterialError::ResourceLimit);
    }
    for document in &assertion.documents {
        let bytes =
            usize::try_from(document.byte_count).map_err(|_| NativeMaterialError::ResourceLimit)?;
        let ceiling = match document.role {
            1 => limits.archive.max_archive_bytes,
            4 | 5 | 9..=13 => limits.max_document_bytes.min(1_048_576),
            6 | 7 => limits
                .max_document_bytes
                .min(limits.tree.max_document_bytes),
            _ => limits.max_document_bytes,
        };
        if bytes > ceiling {
            return Err(NativeMaterialError::ResourceLimit);
        }
        total = total
            .checked_add(bytes)
            .ok_or(NativeMaterialError::ResourceLimit)?;
    }
    for member in &assertion.members {
        // Every imported original is also a member of the complete decoded
        // archive/tree set. Reject an impossible declared member before I/O;
        // full decoded aggregate validation still belongs to the core parser.
        if member.byte_count > limits.archive.max_decoded_bytes as u64
            || member.byte_count
                > limits
                    .tree
                    .max_member_bytes
                    .min(profile.source_index_limits().max_file_bytes)
        {
            return Err(NativeMaterialError::ResourceLimit);
        }
        total = total
            .checked_add(
                usize::try_from(member.byte_count)
                    .map_err(|_| NativeMaterialError::ResourceLimit)?,
            )
            .ok_or(NativeMaterialError::ResourceLimit)?;
    }
    if total > limits.max_input_bytes {
        return Err(NativeMaterialError::ResourceLimit);
    }
    Ok(total)
}

fn catalog_read_bytes(
    retained: &RetainedNativeSources,
    assertion: &HomewalkSourceVerification,
) -> Result<usize, NativeImportFailure> {
    let mut total = 0_usize;
    for member in &assertion.members {
        let source = member.source.as_ref().ok_or(Error::InvalidEnvelope)?;
        let wire = retained
            .exact_sources()
            .get(&source.event_id)
            .ok_or(Error::AccessDenied)?;
        if is_mcap_source(wire)? {
            total = total
                .checked_add(
                    usize::try_from(member.byte_count)
                        .map_err(|_| NativeMaterialError::ResourceLimit)?,
                )
                .ok_or(NativeMaterialError::ResourceLimit)?;
        }
    }
    Ok(total)
}

fn is_mcap_source(wire: &[u8]) -> Result<bool, Error> {
    let event = EventEnvelope::decode(wire).map_err(|_| Error::InvalidEnvelope)?;
    let payload = event.payload.ok_or(Error::InvalidEnvelope)?;
    let object =
        EvidenceObject::decode(payload.value.as_slice()).map_err(|_| Error::InvalidEnvelope)?;
    Ok(object.kind == EvidenceKind::Mcap as i32)
}

async fn recheck_catalog(
    attempt: &NativeSourceIo<'_, '_>,
    context: &EvidenceAccessContext,
    source: &HomewalkSourceSelection,
    wire: &[u8],
) -> Result<(), Error> {
    let verifier = attempt.evidence.ok_or(Error::AccessDenied)?;
    if verifier.access_context() != context {
        return Err(Error::AccessDenied);
    }
    verifier
        .recheck(
            attempt.tx,
            Uuid::from_slice(&source.event_id).map_err(|_| Error::InvalidEnvelope)?,
            source.evidence_ref_ordinal.ok_or(Error::InvalidEnvelope)? as usize,
            wire,
        )
        .await
        .map_err(|_| Error::AccessDenied)
}
