//! Owner-held buffered reads. Unlike `with_current_use`, the trusted consumer may
//! perform a subordinate read-only snapshot; no streaming or detached work.
use std::future::Future;
use std::time::Duration;

use engram_core::claim::ClaimScope;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

use super::postgres::authorize_in_transaction;
use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    MeasurementProfile, NativeImportOwner, NativeReviewQualification,
};
use crate::claims::ClaimStoreContext;
use crate::events::{require_current_local_candidate, scope_transaction};

/// Server-installed read scope and bounded candidate references, never a permit.
pub struct NativeReadCandidates {
    context: ClaimStoreContext,
    scope: ClaimScope,
    subject: Uuid,
    imports: Vec<Uuid>,
}
impl NativeReadCandidates {
    /// # Errors
    /// Rejects mismatched context, duplicate imports or excessive candidate work.
    pub fn new(
        context: ClaimStoreContext,
        scope: ClaimScope,
        subject: Uuid,
        mut imports: Vec<Uuid>,
    ) -> Result<Self, Error> {
        if imports.len() > 32
            || (subject.get_version_num() != 7 || subject.get_variant() != uuid::Variant::RFC4122)
            || *scope.tenant_id().as_bytes() != *context.tenant_id().as_bytes()
            || *scope.site_id().as_bytes() != *context.site_id().as_bytes()
            || scope.purpose().as_str() != context.purpose()
        {
            return Err(Error::InvalidConfiguration);
        }
        imports.sort_unstable();
        if imports.windows(2).any(|pair| pair[0] == pair[1])
            || imports
                .iter()
                .any(|id| id.get_version_num() != 7 || id.get_variant() != uuid::Variant::RFC4122)
        {
            return Err(Error::InvalidEnvelope);
        }
        Ok(Self {
            context,
            scope,
            subject,
            imports,
        })
    }
}

/// Buffered trusted-consumer output and all canonical source coordinates.
/// Construction does not verify dependencies or authorize use of the output.
pub struct NativeReadConsumption<T> {
    value: T,
    dependencies: Vec<(Uuid, Option<u32>)>,
    claims: Vec<Uuid>,
}
impl<T> NativeReadConsumption<T> {
    #[must_use]
    pub const fn new(value: T, dependencies: Vec<(Uuid, Option<u32>)>, claims: Vec<Uuid>) -> Self {
        Self {
            value,
            dependencies,
            claims,
        }
    }
}

impl HomewalkAdmissionStore<'_> {
    /// Run one trusted in-process buffered read while current access is held.
    /// The callback may read an independent canonical RR snapshot, but may not
    /// stream, dispatch, do external I/O or spawn detached work. No witness or
    /// transaction escapes. This is not Claim/source qualification.
    /// # Errors
    /// Denies mismatched installed scope, unavailable dependencies or stale use.
    #[allow(
        clippy::too_many_lines,
        reason = "Keep authorization, preparation, buffered consumption and final rechecks in one ordered transaction"
    )]
    pub async fn consume_current_native_read<T, F, Fut>(
        &mut self,
        secret: &CapabilitySecret,
        candidates: &NativeReadCandidates,
        profile: &WorldMemoryProfile,
        measurements: Option<&MeasurementProfile>,
        mut native: Option<&mut NativeImportOwner>,
        consume: F,
    ) -> Result<(T, Vec<NativeReviewQualification>), Error>
    where
        T: Send + 'static,
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = Result<NativeReadConsumption<T>, Error>> + Send,
    {
        tokio::time::timeout(Duration::from_secs(30), async {
            let tx = self
                .ledger
                .client
                .build_transaction()
                .isolation_level(IsolationLevel::ReadCommitted)
                .start()
                .await
                .map_err(|_| Error::Database)?;
            let operator = self
                .context
                .event_context(self.context.operator_actor_id())?;
            scope_transaction(&tx, &operator)
                .await
                .map_err(|_| Error::Database)?;
            tx.batch_execute("SET LOCAL lock_timeout='5s'; SET LOCAL statement_timeout='10s'")
                .await
                .map_err(|_| Error::Database)?;
            let policy = self
                .ledger
                .local_candidate
                .as_ref()
                .ok_or(Error::InvalidConfiguration)?;
            require_current_local_candidate(&tx, &operator, policy)
                .await
                .map_err(|_| Error::AccessDenied)?;
            let before =
                authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::MemoryRead)
                    .await?;
            if before.actor_id() != candidates.subject
                || candidates.context.tenant_id() != self.context.tenant_id()
                || candidates.context.site_id() != self.context.site_id()
                || candidates.context.actor_id() != self.context.operator_actor_id()
                || candidates.context.purpose() != self.context.purpose()
                || Some(candidates.scope.privacy().as_str())
                    != self
                        .context
                        .privacy_class()
                        .as_str_name()
                        .strip_prefix("PRIVACY_CLASS_")
            {
                return Err(Error::AccessDenied);
            }
            let sources = super::native::ReadSourceContext {
                context: &self.context,
                admission: &self.ledger.schema_admission,
                policy,
                secret,
                profile,
                evidence: self.evidence.as_deref(),
            };
            // Finish every receiver-bound original-byte read before acquiring
            // any outer consent session lock, including shared-session imports.
            let prepared = if candidates.imports.is_empty() {
                None
            } else {
                Some(
                    native
                        .as_deref_mut()
                        .ok_or(Error::AccessDenied)?
                        .prepare_read_candidates(&tx, &sources, &candidates.imports)
                        .await?,
                )
            };
            if let Some(batch) = &prepared {
                native
                    .as_deref_mut()
                    .ok_or(Error::AccessDenied)?
                    .recheck_read_candidates(&tx, &sources, batch)
                    .await?;
            }
            let result = consume().await?;
            verify_legacy_dependencies(
                &tx,
                &self.context,
                &self.ledger.schema_admission,
                policy,
                &result.claims,
                &result.dependencies,
            )
            .await?;
            let explanations = if let Some(batch) = &prepared {
                native
                    .as_deref_mut()
                    .ok_or(Error::AccessDenied)?
                    .explain_read_candidates(&tx, &sources, batch, measurements)
                    .await?
            } else {
                Vec::new()
            };
            if let Some(batch) = &prepared {
                native
                    .as_deref_mut()
                    .ok_or(Error::AccessDenied)?
                    .recheck_read_candidates(&tx, &sources, batch)
                    .await?;
            }
            require_current_local_candidate(&tx, &operator, policy)
                .await
                .map_err(|_| Error::AccessDenied)?;
            let after =
                authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::MemoryRead)
                    .await?;
            if before.actor_id() != after.actor_id()
                || before.grant_id() != after.grant_id()
                || before.role() != after.role()
            {
                return Err(Error::AccessDenied);
            }
            tx.commit().await.map_err(|_| Error::Database)?;
            Ok((result.value, explanations))
        })
        .await
        .map_err(|_| Error::Database)?
    }

    /// Resolve one admitted MCAP selector while preserving current native access.
    /// All original-byte I/O completes before held consent locks; output is buffered.
    /// # Errors
    /// Refuses scope/selector/current-access mismatches, unavailable sources and bounded output overflow.
    #[allow(
        clippy::too_many_lines,
        reason = "keep evidence preparation and final current-use checks in one ordered transaction"
    )]
    pub async fn consume_current_native_evidence(
        &mut self,
        secret: &CapabilitySecret,
        candidates: &NativeReadCandidates,
        profile: &WorldMemoryProfile,
        native: &mut NativeImportOwner,
        selection: super::NativeEvidenceSelection,
    ) -> Result<super::NativeSourceEvidence, super::NativeEvidenceReadError> {
        use super::NativeEvidenceReadError;
        if candidates.imports.as_slice() != [selection.import] {
            return Err(Error::AccessDenied.into());
        }
        tokio::time::timeout(Duration::from_secs(30), async {
            let tx = self
                .ledger
                .client
                .build_transaction()
                .isolation_level(IsolationLevel::ReadCommitted)
                .start()
                .await
                .map_err(|_| Error::Database)?;
            let operator = self
                .context
                .event_context(self.context.operator_actor_id())?;
            scope_transaction(&tx, &operator)
                .await
                .map_err(|_| Error::Database)?;
            tx.batch_execute("SET LOCAL lock_timeout='5s'; SET LOCAL statement_timeout='10s'")
                .await
                .map_err(|_| Error::Database)?;
            let policy = self
                .ledger
                .local_candidate
                .as_ref()
                .ok_or(Error::InvalidConfiguration)?;
            require_current_local_candidate(&tx, &operator, policy)
                .await
                .map_err(|_| Error::AccessDenied)?;
            let before =
                authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::MemoryRead)
                    .await?;
            if before.actor_id() != candidates.subject
                || candidates.context.tenant_id() != self.context.tenant_id()
                || candidates.context.site_id() != self.context.site_id()
                || candidates.context.actor_id() != self.context.operator_actor_id()
                || candidates.context.purpose() != self.context.purpose()
                || Some(candidates.scope.privacy().as_str())
                    != self
                        .context
                        .privacy_class()
                        .as_str_name()
                        .strip_prefix("PRIVACY_CLASS_")
            {
                return Err(NativeEvidenceReadError::Admission(Error::AccessDenied));
            }
            let sources = super::native::ReadSourceContext {
                context: &self.context,
                admission: &self.ledger.schema_admission,
                policy,
                secret,
                profile,
                evidence: self.evidence.as_deref(),
            };
            let mut prepared = native
                .prepare_evidence_candidates(&tx, &sources, &candidates.imports, Some(selection))
                .await?;
            native
                .recheck_read_candidates(&tx, &sources, &prepared)
                .await?;
            // No callback or new I/O: only the exact already-verified projection is returned.
            let checked_at = super::native::database_time(&tx).await?;
            native
                .recheck_read_candidates(&tx, &sources, &prepared)
                .await?;
            require_current_local_candidate(&tx, &operator, policy)
                .await
                .map_err(|_| Error::AccessDenied)?;
            let after =
                authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::MemoryRead)
                    .await?;
            if before.actor_id() != after.actor_id()
                || before.grant_id() != after.grant_id()
                || before.role() != after.role()
            {
                return Err(NativeEvidenceReadError::Admission(Error::AccessDenied));
            }
            let evidence = prepared.take_evidence(checked_at, *policy.sha256())?;
            tx.commit().await.map_err(|_| Error::Database)?;
            Ok(evidence)
        })
        .await
        .map_err(|_| Error::Database)?
    }
}

// The canonical reader supplies coordinates, not permission. Reopen original
// admission bytes and retain the generic source-origin refusal under current RC
// authorization before releasing any buffered canonical revision.
async fn verify_legacy_dependencies(
    tx: &tokio_postgres::Transaction<'_>,
    context: &super::LocalHomewalkContext,
    admission: &engram_core::event::SchemaAdmission<'_>,
    policy: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
    claims: &[Uuid],
    dependencies: &[(Uuid, Option<u32>)],
) -> Result<(), Error> {
    if claims.len() > 1024 || dependencies.len() > 1024 {
        return Err(Error::InvalidEnvelope);
    }
    for claim in claims {
        tx.query_one(
            "SELECT engram.require_generic_projection_sources($1)",
            &[claim],
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
    }
    for (id, ordinal) in dependencies {
        tx.query_one(
            "SELECT engram.require_generic_projection_event($1,$2,$3,$4)",
            &[
                id,
                &context.tenant_id(),
                &context.site_id(),
                &context.purpose(),
            ],
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        let row = tx.query_opt("SELECT r.protobuf,r.schema_receipt,r.integrity_profile,r.integrity_receipt,
            r.source_policy_profile,r.source_policy_receipt,r.policy_snapshot_sha256,r.policy_epoch::text,
            r.payload_type_url,r.admission_scope,r.purpose_scope AS admission_purposes,
            e.event_type,e.schema_version,e.payload,e.content_hash,e.privacy_class::text,e.purpose_scope,
            e.source_actor_id
            FROM engram.events e JOIN engram.event_admission_records r USING (tenant_id,site_id,event_id)
            JOIN engram.actors a ON (a.tenant_id,a.site_id,a.actor_id)=(e.tenant_id,e.site_id,e.source_actor_id)
            WHERE e.event_id=$1 AND e.tenant_id=$2 AND e.site_id=$3",
            &[id, &context.tenant_id(), &context.site_id()]).await.map_err(|_| Error::Database)?
            .ok_or(Error::AccessDenied)?;
        let wire: Vec<u8> = row.get("protobuf");
        let checked = policy
            .evaluate(super::schemas::decode_configured_or_retained_source(
                admission,
                &wire,
                &row.get::<_, Vec<u8>>("schema_receipt"),
            )?)
            .map_err(|_| Error::AccessDenied)?;
        super::review::check_stored_receipts(&row, context, policy, &checked)?;
        let event = checked.event();
        if event.event_id != id.as_bytes()
            || event.tenant_id != context.tenant_id().as_bytes()
            || event.site_id != context.site_id().as_bytes()
            || event.source_actor_id != row.get::<_, Uuid>("source_actor_id").as_bytes()
            || ordinal.is_some_and(|value| event.evidence_refs.get(value as usize).is_none())
        {
            return Err(Error::AccessDenied);
        }
    }
    Ok(())
}
