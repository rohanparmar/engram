//! Consume a separate retained HUMAN source; never confer Review authority.

use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::{claim::Claim, proto::HomewalkSourceSelection};
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

use super::super::{
    human_teaching_resolution,
    imports::retained_native_import,
    postgres::authorize_in_transaction,
    review::{recheck_review_access, ReviewAccess},
    CapabilityKind,
};
use super::human_teaching_claim::{place, HumanClaimAppend};
use super::{
    CapabilitySecret, Error, HomewalkAdmissionStore, NativeImportAttempt, NativeImportOwner,
};
use crate::claims::ClaimAppendReceipt;
use crate::events::scope_transaction;

#[cfg(test)]
#[path = "human_teaching_vectors.rs"]
mod vectors;

/// The retained canonical HUMAN Claim and its exact source coordinates, consumed
/// under current access. This is neither a Belief nor an observed location.
pub struct NativeHumanTeaching {
    claim: Claim,
    source_evidence: Vec<HomewalkSourceSelection>,
}
impl NativeHumanTeaching {
    #[must_use]
    pub const fn claim(&self) -> &Claim {
        &self.claim
    }
    #[must_use]
    pub fn source_evidence(&self) -> &[HomewalkSourceSelection] {
        &self.source_evidence
    }
}

#[derive(Clone, Copy)]
enum HumanOperation {
    Append,
    Read { subject: Uuid },
}
enum HumanConsumption {
    Appended(ClaimAppendReceipt),
    Read(NativeHumanTeaching),
}

impl HomewalkAdmissionStore<'_> {
    /// Consume an existing native import and an independently admitted assertion.
    /// The assertion is not part of the original import key or receipt.
    ///
    /// # Errors
    /// Refuses unavailable, stale, ambiguous or inexact source/current-use inputs.
    pub async fn append_native_human_teaching_claim(
        &mut self,
        secret: &CapabilitySecret,
        import_id: Uuid,
        assertion_event_id: Uuid,
        profile: &WorldMemoryProfile,
        owner: &mut NativeImportOwner,
    ) -> Result<ClaimAppendReceipt, Error> {
        owner.require_writable()?;
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Box::pin(self.consume_human_source(
                secret,
                import_id,
                assertion_event_id,
                profile,
                owner,
                HumanOperation::Append,
            )),
        )
        .await
        .map_err(|_| Error::Database)??;
        match result {
            HumanConsumption::Appended(receipt) => Ok(receipt),
            HumanConsumption::Read(_) => Err(Error::Database),
        }
    }

    /// Read an already stored teaching with a keyless, existing-only native owner.
    /// The server-installed subject must own the current `MemoryRead` grant.
    /// # Errors
    /// Refuses absent or changed Claims, unavailable originals, revoked access,
    /// unresolved identity, or an owner that could repair catalog bindings.
    pub async fn read_native_human_teaching(
        &mut self,
        secret: &CapabilitySecret,
        subject: Uuid,
        import_id: Uuid,
        assertion_event_id: Uuid,
        profile: &WorldMemoryProfile,
        owner: &mut NativeImportOwner,
    ) -> Result<NativeHumanTeaching, Error> {
        if !owner.read_only {
            return Err(Error::InvalidConfiguration);
        }
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Box::pin(self.consume_human_source(
                secret,
                import_id,
                assertion_event_id,
                profile,
                owner,
                HumanOperation::Read { subject },
            )),
        )
        .await
        .map_err(|_| Error::Database)??;
        match result {
            HumanConsumption::Read(teaching) => Ok(teaching),
            HumanConsumption::Appended(_) => Err(Error::Database),
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "Keep current authorization, source consumption, canonical effect/read and final rechecks in one ordered transaction"
    )]
    async fn consume_human_source(
        &mut self,
        secret: &CapabilitySecret,
        import_id: Uuid,
        assertion_event_id: Uuid,
        profile: &WorldMemoryProfile,
        owner: &mut NativeImportOwner,
        operation: HumanOperation,
    ) -> Result<HumanConsumption, Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        let operator = self.context.event_context(self.context.operator)?;
        scope_transaction(&tx, &operator)
            .await
            .map_err(|_| Error::Database)?;
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        tx.batch_execute("SET LOCAL lock_timeout='5s'; SET LOCAL statement_timeout='10s'")
            .await
            .map_err(|_| Error::Database)?;
        // The independently retained HUMAN/Review source is attribution, not a grant.
        let access = match operation {
            HumanOperation::Append => ReviewAccess::Import(secret),
            HumanOperation::Read { subject } => {
                let caller = authorize_in_transaction(
                    &tx,
                    &self.context,
                    secret,
                    CapabilityKind::MemoryRead,
                )
                .await?;
                if caller.actor_id() != subject {
                    return Err(Error::AccessDenied);
                }
                ReviewAccess::MemoryRead(secret)
            }
        };
        recheck_review_access(&tx, &self.context, policy, access).await?;
        let key = format!(
            "engram.native-human-normal-location-claim/v1/{}/{}/{}/{}",
            self.context.tenant_id(),
            self.context.site_id(),
            self.context.purpose(),
            assertion_event_id
        );
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
            &[&key],
        )
        .await
        .map_err(|_| Error::Database)?;
        recheck_review_access(&tx, &self.context, policy, access).await?;
        let (wire, prior) = retained_native_import(&tx, &self.context, import_id).await?;
        let attempt = NativeImportAttempt {
            tx: &tx,
            context: &self.context,
            admission: &self.ledger.schema_admission,
            policy,
            access,
            wire: &wire,
            profile,
            evidence: self.evidence.as_deref(),
        };
        let mut verified =
            owner
                .verify_sources(&attempt)
                .await
                .map_err(|failure| match failure {
                    super::NativeImportFailure::Admission(error) => error,
                    super::NativeImportFailure::Evidence(
                        super::EvidenceCatalogError::StorageUnavailable,
                    ) => Error::Database,
                    super::NativeImportFailure::Evidence(_) => Error::AccessDenied,
                })?;
        let source = human_teaching_resolution::resolve(
            &tx,
            &self.context,
            policy,
            assertion_event_id,
            &verified.retained,
        )
        .await?;
        let place = place(&source)?;
        let read = owner
            .read_human_mapping(&attempt, &mut verified, &source, &prior, place)
            .await?;
        let append = HumanClaimAppend {
            context: &self.context,
            import_id,
            request_sha256: verified.retained.request().request_sha256(),
            source: &source,
            input: &read.input,
            mapping: &read.mapping,
            resolution: read.resolution,
        };
        let result = match operation {
            HumanOperation::Append => HumanConsumption::Appended(
                append
                    .append_as_source(&tx, &read.evidence, &operator)
                    .await?,
            ),
            HumanOperation::Read { .. } => HumanConsumption::Read(NativeHumanTeaching {
                claim: append.read_existing(&tx, &read.evidence).await?,
                source_evidence: source
                    .assertion
                    .teaching
                    .as_ref()
                    .ok_or(Error::InvalidEnvelope)?
                    .source_evidence
                    .clone(),
            }),
        };
        let current = human_teaching_resolution::resolve(
            &tx,
            &self.context,
            policy,
            assertion_event_id,
            &verified.retained,
        )
        .await?;
        if current.wire_sha256 != source.wire_sha256 {
            return Err(Error::AccessDenied);
        }
        owner
            .recheck_human_mapping(&attempt, &verified, &read, place)
            .await?;
        recheck_review_access(&tx, &self.context, policy, access).await?;
        owner.recheck(&attempt, &verified).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(result)
    }
}
