//! Source-only material composition. No MODEL, mapping or qualification owner runs.

use super::access::{InstalledAccess, PreparedSourceAccess};
use super::{
    catalog_read_bytes, consent_error, database_time, evidence_id, preflight, ArtifactVersion,
    ConsentUseRequest, Error, EvidenceCatalogError, LocalHomewalkContext, NativeImportFailure,
    NativeImportOwner, NativeMaterialConsistency, NativeMaterialInputs, NativeSourceIo,
    RetainedNativeSources, ReviewAccess, SchemaAdmission, SourceAdmissionPolicySnapshot,
    Transaction, VerifiedNativeDocumentBytes, VerifiedNativeMemberBytes,
};
use crate::homewalk::admission::imports::{evidence_failure_value, ImportEvidenceVerifier};
use crate::homewalk::admission::native_evidence::{PreparedEvidence, SOURCE_INDEX_LIMITS};
use crate::homewalk::admission::native_sources::resolve_source_import_for_access;
use crate::homewalk::admission::{NativeEvidenceSelection, SourceImportEvidence};
use crate::homewalk::app_source_material::{
    verify_app_2271d48_source_material, verify_app_source_material,
    verify_personal_app_source_material, verify_personal_b830c82_app_source_material,
    verify_personal_bounded_app_source_material,
};
use crate::homewalk::native_profile::NativeProfile;
use engram_core::homewalk_native_material::personal::{
    PersonalMaterialConsistency, PersonalMaterialInputs,
};
use engram_core::homewalk_native_material::{verify_aa9_native_material, NativeSourceMaterial};
use engram_core::homewalk_source_import::SourceImportContract;
use engram_core::proto::{HomewalkSourceImportPhase as Phase, HomewalkSourceImportReceipt};
use engram_mcap_adapter::projection::ExactMcapProjection;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

pub(in crate::homewalk::admission) static EVIDENCE_WORK: Semaphore = Semaphore::const_new(3);

pub(in crate::homewalk::admission) struct SourceImportAttempt<'a, 'tx, 'registry> {
    pub tx: &'a Transaction<'tx>,
    pub context: &'a LocalHomewalkContext,
    pub admission: &'a SchemaAdmission<'registry>,
    pub policy: &'a SourceAdmissionPolicySnapshot,
    pub access: ReviewAccess<'a>,
    pub wire: &'a [u8],
    pub evidence: Option<&'a dyn ImportEvidenceVerifier>,
}
impl SourceImportAttempt<'_, '_, '_> {
    async fn resolve(
        &self,
        contract: SourceImportContract,
    ) -> Result<RetainedNativeSources, Error> {
        resolve_source_import_for_access(
            self.tx,
            self.context,
            self.admission,
            self.policy,
            self.access,
            self.wire,
            contract,
        )
        .await
    }
    fn io(&self) -> NativeSourceIo<'_, '_> {
        NativeSourceIo {
            tx: self.tx,
            evidence: self.evidence,
            read_only: matches!(self.access, ReviewAccess::MemoryRead(_)),
        }
    }
}

/// Point-in-time verification consumed only inside the holding transaction.
pub(in crate::homewalk::admission) struct SourceImportVerification {
    retained: RetainedNativeSources,
    material: SourceMaterial,
    installation: ArtifactVersion,
    evidence_ids: Vec<Vec<u8>>,
    selected: Option<(PreparedEvidence, ExactMcapProjection)>,
}

enum SourceMaterial {
    Participant {
        material: NativeMaterialConsistency,
        request: ConsentUseRequest,
    },
    Personal(PersonalMaterialConsistency),
}

impl SourceMaterial {
    fn source(&self) -> &NativeSourceMaterial {
        match self {
            Self::Participant { material, .. } => material.source_material(),
            Self::Personal(material) => material.source_material(),
        }
    }
}

impl SourceImportVerification {
    pub(in crate::homewalk::admission) fn exact_sources(
        &self,
    ) -> &std::collections::BTreeMap<Vec<u8>, Vec<u8>> {
        self.retained.exact_sources()
    }
    pub(in crate::homewalk::admission) fn take_image_projection(
        &mut self,
    ) -> Result<ExactMcapProjection, Error> {
        if !matches!(
            self.retained.profile(),
            NativeProfile::App2271d48
                | NativeProfile::Personal3def75f
                | NativeProfile::PersonalB830c82
                | NativeProfile::PersonalBounded22ba9d8
        ) {
            return Err(Error::AccessDenied);
        }
        self.selected
            .take()
            .map(|(_, projection)| projection)
            .ok_or(Error::AccessDenied)
    }

    pub(in crate::homewalk::admission) fn take_evidence(
        &mut self,
        at: engram_core::claim::ExactTimestamp,
        policy: [u8; 32],
        receipt: &HomewalkSourceImportReceipt,
    ) -> Result<SourceImportEvidence, Error> {
        if receipt.verified_evidence_ids != self.evidence_ids {
            return Err(Error::AccessDenied);
        }
        let (selected, projection) = self.selected.take().ok_or(Error::AccessDenied)?;
        Ok(SourceImportEvidence::new(
            selected.finish(at, *self.retained.request_sha256(), policy),
            receipt.receipt_revision,
            receipt
                .receipt_sha256
                .as_slice()
                .try_into()
                .map_err(|_| Error::Database)?,
            receipt.scope.clone().ok_or(Error::Database)?,
            projection,
        ))
    }
}

fn consent_request(
    context: &LocalHomewalkContext,
    retained: &RetainedNativeSources,
) -> Result<ConsentUseRequest, Error> {
    ConsentUseRequest::new(
        context.operator_actor_id(),
        context.purpose(),
        &retained.assertion().source_session_id,
        retained.assertion().imported_revision,
        *retained.manifest_sha256(),
        *retained.request_sha256(),
    )
    .map_err(consent_error)
}

impl NativeImportOwner {
    pub(in crate::homewalk::admission) async fn advance_source_receipt(
        &mut self,
        attempt: &SourceImportAttempt<'_, '_, '_>,
        receipt: &mut HomewalkSourceImportReceipt,
    ) -> Result<Option<SourceImportVerification>, Error> {
        match tokio::time::timeout(
            Duration::from_secs(20),
            self.prepare_source_import(attempt, None),
        )
        .await
        {
            Ok(Ok(verified)) => {
                self.recheck_source_import(attempt, &verified).await?;
                receipt.accepted_event_ids =
                    verified.retained.exact_sources().keys().cloned().collect();
                receipt
                    .verified_evidence_ids
                    .clone_from(&verified.evidence_ids);
                receipt.phase = Phase::SourceVerified as i32;
                receipt.failure = None;
                return Ok(Some(verified));
            }
            Ok(Err(NativeImportFailure::Admission(error))) => return Err(error),
            Ok(Err(NativeImportFailure::Evidence(error))) => set_failure(receipt, error)?,
            Err(_) => set_failure(receipt, EvidenceCatalogError::StorageUnavailable)?,
        }
        self.recheck_failed_source_import(attempt).await?;
        Ok(None)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "ordered current-source checks, bounded I/O and blocking material verification"
    )]
    pub(in crate::homewalk::admission) async fn prepare_source_import(
        &mut self,
        attempt: &SourceImportAttempt<'_, '_, '_>,
        selected: Option<NativeEvidenceSelection>,
    ) -> Result<SourceImportVerification, NativeImportFailure> {
        self.check_scope(attempt.context)?;
        let retained = attempt.resolve(self.source_import_contract()).await?;
        if let Some(selection) = selected {
            if !retained.assertion().members.iter().any(|member| {
                member.source.as_ref().is_some_and(|source| {
                    source.event_id == selection.event.as_bytes()
                        && source.evidence_ref_ordinal == Some(u32::from(selection.ordinal))
                })
            }) {
                return Err(Error::AccessDenied.into());
            }
        }
        // The permit survives cancellation inside blocking material/projection work.
        let permit = if selected.is_some()
            || matches!(
                retained.profile(),
                NativeProfile::App8f16d1b
                    | NativeProfile::App2271d48
                    | NativeProfile::Personal3def75f
                    | NativeProfile::PersonalB830c82
                    | NativeProfile::PersonalBounded22ba9d8
            ) {
            Some(EVIDENCE_WORK.acquire().await.map_err(|_| Error::Database)?)
        } else {
            None
        };
        let at = database_time(attempt.tx).await?;
        let installation = Arc::clone(&self.installation);
        let binding = installation
            .bind_sources(attempt.context, &retained, at)
            .map_err(|_| Error::AccessDenied)?;
        let assertion = binding.assertion();
        let catalog_bytes = catalog_read_bytes(&retained, assertion)?;
        preflight(
            assertion,
            retained.assertion_wire().len(),
            0,
            catalog_bytes,
            self.limits,
            retained.profile(),
        )?;
        let access = match &mut self.access {
            InstalledAccess::Participant(journal) => {
                let request = consent_request(attempt.context, &retained)?;
                let corpus = journal
                    .retained_before_io(&request)
                    .await
                    .map_err(consent_error)?;
                PreparedSourceAccess::Participant { request, corpus }
            }
            InstalledAccess::Personal(_) => {
                self.check_personal_access(attempt.context)?;
                PreparedSourceAccess::Personal
            }
        };
        preflight(
            assertion,
            retained.assertion_wire().len(),
            access.corpus_bytes(),
            catalog_bytes,
            self.limits,
            retained.profile(),
        )?;
        let documents = self
            .read_documents(
                &attempt.io(),
                &retained,
                assertion,
                access.io_use(attempt.context),
            )
            .await?;
        let (members, prepared) = self
            .read_members(
                &attempt.io(),
                &retained,
                assertion,
                access.io_use(attempt.context),
                selected,
            )
            .await?;
        let mut evidence_ids = Vec::new();
        for source in documents
            .iter()
            .map(VerifiedNativeDocumentBytes::source)
            .chain(members.iter().map(VerifiedNativeMemberBytes::source))
        {
            evidence_ids.push(evidence_id(&retained, source)?);
        }
        evidence_ids.sort();
        evidence_ids.dedup();
        let context = attempt.context.clone();
        let limits = self.limits;
        let source_index_limits = retained.profile().source_index_limits();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let binding = installation
                .bind_sources(&context, &retained, at)
                .map_err(|_| Error::AccessDenied)?;
            let document_slices = documents
                .iter()
                .map(VerifiedNativeDocumentBytes::bytes)
                .collect::<Vec<_>>();
            let member_slices = members
                .iter()
                .map(VerifiedNativeMemberBytes::bytes)
                .collect::<Vec<_>>();
            // Installed applicability and authenticated retained registration both
            // select this branch. Failed material never falls back to another profile.
            let material = match access {
                PreparedSourceAccess::Participant { request, corpus } => {
                    let inputs = NativeMaterialInputs {
                        assertion_wire: retained.assertion_wire(),
                        documents: document_slices
                            .try_into()
                            .map_err(|_| Error::InvalidEnvelope)?,
                        selected_members: &member_slices,
                        consent_corpus: corpus.exact_bytes(),
                        authentication: binding.authentication(),
                    };
                    let material = match retained.profile() {
                        NativeProfile::Aa9aad6 => verify_aa9_native_material(inputs, limits),
                        NativeProfile::App8f16d1b => {
                            verify_app_source_material(inputs, limits, &SOURCE_INDEX_LIMITS)
                        }
                        NativeProfile::App2271d48 => {
                            verify_app_2271d48_source_material(inputs, limits, &SOURCE_INDEX_LIMITS)
                        }
                        NativeProfile::Fceb11b
                        | NativeProfile::Personal3def75f
                        | NativeProfile::PersonalB830c82
                        | NativeProfile::PersonalBounded22ba9d8 => {
                            return Err(Error::AccessDenied.into())
                        }
                    }?;
                    if material.historical_request().tenant_id != binding.native_tenant_id()
                        || material.historical_request().site_id != binding.native_site_id()
                        || material.historical_request().purpose != binding.native_export_purpose()
                        || material.manifest().site_id() != binding.native_site_id()
                    {
                        return Err(Error::AccessDenied.into());
                    }
                    SourceMaterial::Participant { material, request }
                }
                PreparedSourceAccess::Personal => {
                    let verify = match retained.profile() {
                        NativeProfile::Personal3def75f => verify_personal_app_source_material,
                        NativeProfile::PersonalB830c82 => {
                            verify_personal_b830c82_app_source_material
                        }
                        NativeProfile::PersonalBounded22ba9d8 => {
                            verify_personal_bounded_app_source_material
                        }
                        _ => return Err(Error::AccessDenied.into()),
                    };
                    let material = verify(
                        PersonalMaterialInputs {
                            assertion_wire: retained.assertion_wire(),
                            documents: document_slices
                                .try_into()
                                .map_err(|_| Error::InvalidEnvelope)?,
                            selected_members: &member_slices,
                            authentication: binding.authentication(),
                        },
                        limits,
                        &source_index_limits,
                    )?;
                    installation
                        .check_personal_capture(&context, material.policy())
                        .map_err(|_| Error::AccessDenied)?;
                    SourceMaterial::Personal(material)
                }
            };
            let installation = binding.descriptor_reference().clone();
            let selected = if let Some(prepared) = prepared {
                let selection = selected.ok_or(Error::AccessDenied)?;
                let bytes = members
                    .iter()
                    .find(|member| {
                        member.source().event_id == selection.event.as_bytes()
                            && member.source().evidence_ref_ordinal
                                == Some(u32::from(selection.ordinal))
                    })
                    .ok_or(Error::AccessDenied)?;
                let projection = prepared.project(bytes.bytes(), &source_index_limits)?;
                Some((prepared, projection))
            } else {
                None
            };
            Ok(SourceImportVerification {
                retained,
                material,
                installation,
                evidence_ids,
                selected,
            })
        })
        .await
        .map_err(|_| NativeImportFailure::Evidence(EvidenceCatalogError::StorageUnavailable))?
    }

    pub(in crate::homewalk::admission) async fn recheck_source_import(
        &mut self,
        attempt: &SourceImportAttempt<'_, '_, '_>,
        verified: &SourceImportVerification,
    ) -> Result<(), Error> {
        self.check_scope(attempt.context)?;
        self.installation
            .check_installation_time(database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)?;
        self.check_source_material_access(attempt, &verified.material)
            .await?;
        // Re-resolve all retained provenance after the consent lock wait.
        let current = attempt.resolve(self.source_import_contract()).await?;
        if current.exact_sources() != verified.retained.exact_sources()
            || current.request_sha256() != verified.retained.request_sha256()
        {
            return Err(Error::AccessDenied);
        }
        self.recheck_evidence(
            &attempt.io(),
            &current,
            verified.material.source().assertion(),
        )
        .await?;
        let installation = Arc::clone(&self.installation);
        let binding = installation
            .bind_sources(attempt.context, &current, database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)?;
        if binding.assertion() != verified.material.source().assertion()
            || binding.descriptor_reference() != &verified.installation
        {
            return Err(Error::AccessDenied);
        }
        self.check_source_material_access(attempt, &verified.material)
            .await?;
        binding
            .recheck_time(database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)
    }

    pub(in crate::homewalk::admission) async fn recheck_failed_source_import(
        &mut self,
        attempt: &SourceImportAttempt<'_, '_, '_>,
    ) -> Result<(), Error> {
        self.check_scope(attempt.context)?;
        let retained = attempt.resolve(self.source_import_contract()).await?;
        self.installation
            .bind_sources(attempt.context, &retained, database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)?;
        self.check_negative_source_access(attempt, &retained)
            .await?;
        let current = attempt.resolve(self.source_import_contract()).await?;
        if current.exact_sources() != retained.exact_sources()
            || current.request_sha256() != retained.request_sha256()
        {
            return Err(Error::AccessDenied);
        }
        let installation = Arc::clone(&self.installation);
        let binding = installation
            .bind_sources(attempt.context, &current, database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)?;
        self.check_negative_source_access(attempt, &current).await?;
        binding
            .recheck_time(database_time(attempt.tx).await?)
            .map_err(|_| Error::AccessDenied)
    }
    async fn check_source_material_access(
        &mut self,
        attempt: &SourceImportAttempt<'_, '_, '_>,
        material: &SourceMaterial,
    ) -> Result<(), Error> {
        match material {
            SourceMaterial::Participant { request, material } => self
                .access
                .participant()?
                .check_current_in_transaction(attempt.tx, request, material.manifest())
                .await
                .map_err(consent_error),
            SourceMaterial::Personal(material) => {
                self.check_personal_access(attempt.context)?;
                self.installation
                    .check_personal_capture(attempt.context, material.policy())
                    .map_err(|_| Error::AccessDenied)
            }
        }
    }

    async fn check_negative_source_access(
        &mut self,
        attempt: &SourceImportAttempt<'_, '_, '_>,
        retained: &RetainedNativeSources,
    ) -> Result<(), Error> {
        match &mut self.access {
            InstalledAccess::Participant(journal) => {
                let request = consent_request(attempt.context, retained)?;
                journal
                    .check_negative_receipt_in_transaction(attempt.tx, &request)
                    .await
                    .map_err(consent_error)
            }
            InstalledAccess::Personal(_) => self.check_personal_access(attempt.context),
        }
    }
}

fn set_failure(
    receipt: &mut HomewalkSourceImportReceipt,
    error: EvidenceCatalogError,
) -> Result<(), Error> {
    let failure = evidence_failure_value(error)?;
    receipt.phase = if failure.retryable {
        Phase::EvidencePending
    } else {
        Phase::Quarantined
    } as i32;
    receipt.failure = Some(failure);
    Ok(())
}
