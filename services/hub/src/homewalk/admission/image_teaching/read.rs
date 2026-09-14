//! Fresh bounded canonical queries; no catalog, normalization or Claim repair.
use super::super::{
    imports::retained_source_import,
    native::{database_time, SourceImportAttempt},
    review::{recheck_review_access, ReviewAccess},
    NativeEvidenceReadError as ReadError, NativeEvidenceSelection, NativeImportOwner,
};
use super::{
    claim, consume::resolve, effects, history, image, CapabilitySecret, Error,
    HomewalkAdmissionStore, ImageLineage, ImageSource, ImageTeachingResult,
};
use crate::events::scope_transaction;
use crate::homewalk::identities::reopen_identity_evidence_in_transaction;
use engram_core::{
    claim::{Claim, ExactTimestamp},
    entity::{EntityId, PrivacyScope},
    proto::HomewalkHumanImageTeaching,
};
use std::collections::BTreeMap;
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

/// Exact named-alias search or explicit canonical selection; neither merges identities.
pub enum ImageTeachingQuery {
    ObjectName(String),
    ObjectId(Uuid),
}
impl ImageTeachingQuery {
    fn checked(&self) -> Result<(Option<&str>, Option<Uuid>), Error> {
        match self {
            Self::ObjectName(name)
                if !name.is_empty()
                    && name.len() <= 256
                    && name.trim() == name
                    && !name.chars().any(char::is_control) =>
            {
                Ok((Some(name), None))
            }
            Self::ObjectId(id) if EntityId::from_bytes(*id.as_bytes()).is_ok() => {
                Ok((None, Some(*id)))
            }
            _ => Err(Error::InvalidEnvelope),
        }
    }
}

/// A current scoped query result, containing no reusable authorization.
pub struct ImageTeachingRead {
    pub checked_at: ExactTimestamp,
    pub scope: engram_core::proto::Scope,
    pub items: Vec<ImageTeachingMemory>,
}

/// Canonical testimony plus its exact original image lineage under current access.
/// A caller must make a new authorized read for reuse; this is no permission token.
pub struct ImageTeachingMemory {
    pub effects: ImageTeachingResult,
    pub claim: Claim,
    pub assertion: HomewalkHumanImageTeaching,
    pub original_image: ImageLineage,
    pub corrections: Vec<super::ImageCorrectionMemory>,
}

impl HomewalkAdmissionStore<'_> {
    /// Query all bounded teachings of exact matching canonical objects, with current
    /// source permission and participant consent. Ambiguous names remain multiple IDs.
    /// # Errors
    /// Refuses unavailable/changed/denied originals, missing canonical indexes, more
    /// than 32 teachings or eight distinct source selectors, and the total deadline.
    pub async fn read_image_teachings(
        &mut self,
        secret: &CapabilitySecret,
        query: &ImageTeachingQuery,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
    ) -> Result<ImageTeachingRead, ReadError> {
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Box::pin(self.query_image_sources(secret, query, privacy, native, false)),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    /// Read the original testimony and complete correction lineage with fresh access.
    /// # Errors
    /// Refuses inaccessible originals, hidden or incomplete history and response bounds.
    pub async fn read_image_teaching_history(
        &mut self,
        secret: &CapabilitySecret,
        query: &ImageTeachingQuery,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
    ) -> Result<ImageTeachingRead, ReadError> {
        if native.source_import_contract()
            != engram_core::homewalk_source_import::SourceImportContract::Personal
        {
            return Err(Error::UnsupportedContract.into());
        }
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Box::pin(self.query_image_sources(secret, query, privacy, native, true)),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one read transaction orders bounded source groups before final canonical and current-authority checks"
    )]
    async fn query_image_sources(
        &mut self,
        secret: &CapabilitySecret,
        query: &ImageTeachingQuery,
        privacy: &PrivacyScope,
        native: &mut NativeImportOwner,
        include_history: bool,
    ) -> Result<ImageTeachingRead, ReadError> {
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
        let access = ReviewAccess::MemoryRead(secret);
        recheck_review_access(&tx, &self.context, policy, access).await?;
        if include_history {
            history::lock(&tx, &self.context, false).await?;
        }
        let (name, object) = query.checked()?;
        let ids = assertion_ids(&tx, &self.context, name, object).await?;
        if ids.len() > 32 {
            return Err(ReadError::ResourceLimit);
        }
        if !include_history {
            history::require_originals(&tx, &self.context, &ids).await?;
        }
        let mut groups: BTreeMap<(Uuid, Uuid, u8), Vec<(ImageSource, ImageTeachingResult)>> =
            BTreeMap::new();
        for id in ids {
            let source = resolve(&tx, &self.context, policy, id).await?;
            let effect = effects::existing(&tx, &self.context, &source, privacy)
                .await?
                .ok_or(Error::AccessDenied)?;
            let selected = source
                .assertion
                .image
                .as_ref()
                .and_then(|i| i.source.as_ref())
                .ok_or(Error::InvalidEnvelope)?;
            let key = (
                effect.source_import_id,
                effects::uuid(&selected.event_id)?,
                selected
                    .evidence_ref_ordinal
                    .and_then(|v| u8::try_from(v).ok())
                    .ok_or(Error::InvalidEnvelope)?,
            );
            groups.entry(key).or_default().push((source, effect));
        }
        if groups.len() > 8 {
            return Err(ReadError::ResourceLimit);
        }
        let mut checked = Vec::new();
        for ((import, event, ordinal), inputs) in groups {
            let (wire, receipt) =
                retained_source_import(&tx, &self.context, import, native.source_import_contract())
                    .await?;
            if inputs.iter().any(|(source, _)| {
                source.assertion.source_import_request_sha256 != receipt.request_sha256
            }) {
                return Err(Error::AccessDenied.into());
            }
            let attempt = SourceImportAttempt {
                tx: &tx,
                context: &self.context,
                admission: &self.ledger.schema_admission,
                policy,
                access,
                wire: &wire,
                evidence: self.evidence.as_deref(),
            };
            let mut prepared = native
                .prepare_source_import(
                    &attempt,
                    Some(NativeEvidenceSelection::new(import, event, ordinal)?),
                )
                .await?;
            let images = inputs
                .iter()
                .map(|(source, _)| source.assertion.image.clone().ok_or(Error::InvalidEnvelope))
                .collect::<Result<Vec<_>, _>>()?;
            let lineage = image::verify_many(prepared.take_image_projection()?, images).await?;
            let selection = inputs[0]
                .0
                .assertion
                .image
                .as_ref()
                .and_then(|i| i.source.as_ref())
                .ok_or(Error::InvalidEnvelope)?;
            let verifier = self.evidence.as_deref().ok_or(Error::AccessDenied)?;
            let normalized = reopen_identity_evidence_in_transaction(
                &tx,
                verifier.access_context(),
                prepared.exact_sources(),
                verifier,
                std::slice::from_ref(selection),
            )
            .await
            .map_err(|e| match e {
                crate::evidence::EvidenceCatalogError::StorageUnavailable => Error::Database,
                _ => Error::AccessDenied,
            })?
            .ok_or(Error::AccessDenied)?;
            let segment = normalized
                .get(selection)
                .ok_or(Error::AccessDenied)?
                .segment_id();
            for (source, effect) in &inputs {
                effects::retain(&tx, &self.context, source, effect, privacy, segment, false)
                    .await?;
            }
            checked.push((import, wire, receipt, prepared, inputs, lineage));
        }
        // Acquire every current-authority lock before the canonical reads. Entity
        // locks below can still wait, so repeat current checks after those reads.
        for (import, wire, receipt, prepared, _, _) in &checked {
            let attempt = SourceImportAttempt {
                tx: &tx,
                context: &self.context,
                admission: &self.ledger.schema_admission,
                policy,
                access,
                wire,
                evidence: self.evidence.as_deref(),
            };
            native.recheck_source_import(&attempt, prepared).await?;
            if retained_source_import(&tx, &self.context, *import, native.source_import_contract())
                .await?
                != (wire.clone(), receipt.clone())
            {
                return Err(Error::AccessDenied.into());
            }
        }
        let mut result = Vec::new();
        for (_, _, _, _, inputs, lineage) in &mut checked {
            for ((source, effect), original_image) in std::mem::take(inputs)
                .into_iter()
                .zip(std::mem::take(lineage))
            {
                if resolve(&tx, &self.context, policy, effect.assertion_event_id)
                    .await?
                    .wire_sha256
                    != source.wire_sha256
                    || effects::existing(&tx, &self.context, &source, privacy)
                        .await?
                        .as_ref()
                        != Some(&effect)
                {
                    return Err(Error::AccessDenied.into());
                }
                effects::endpoints(&tx, &self.context, &source, &effect, privacy, false).await?;
                let (claim, corrections) = if include_history {
                    history::read(
                        &tx,
                        &self.context,
                        &source,
                        &effect,
                        privacy,
                        policy,
                        &original_image.coordinate,
                    )
                    .await?
                } else {
                    (
                        claim::read(
                            &tx,
                            &self.context,
                            &source,
                            &effect,
                            &original_image.coordinate,
                        )
                        .await?,
                        Vec::new(),
                    )
                };
                result.push(ImageTeachingMemory {
                    effects: effect,
                    claim,
                    assertion: source.assertion,
                    original_image,
                    corrections,
                });
            }
        }
        result.sort_by_key(|item| {
            (
                item.claim.recorded_at().timestamp(),
                item.effects.assertion_event_id,
            )
        });
        // All source/consent and Entity locks are already held. Evaluate expiry
        // again with the database clock after the last potentially blocking read.
        for (_, wire, _, prepared, _, _) in &checked {
            native
                .recheck_source_import(
                    &SourceImportAttempt {
                        tx: &tx,
                        context: &self.context,
                        admission: &self.ledger.schema_admission,
                        policy,
                        access,
                        wire,
                        evidence: self.evidence.as_deref(),
                    },
                    prepared,
                )
                .await?;
        }
        let at = database_time(&tx).await?;
        recheck_review_access(&tx, &self.context, policy, access).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(ImageTeachingRead {
            checked_at: at,
            scope: super::super::imports::receipt_scope(&self.context),
            items: result,
        })
    }
}

async fn assertion_ids(
    tx: &Transaction<'_>,
    context: &super::LocalHomewalkContext,
    name: Option<&str>,
    object: Option<Uuid>,
) -> Result<Vec<Uuid>, Error> {
    // A name resolves only through the canonical sourced alias of a prior image
    // creation. Its teaching is included and reauthorized along with every later
    // selected-object teaching, so revoked naming evidence cannot leak a mapping.
    let rows = tx.query("SELECT t.assertion_event_id FROM engram.homewalk_image_teachings t
        WHERE t.tenant_id=$1 AND t.site_id=$2 AND t.purpose=$3 AND t.profile_sha256=$4 AND t.producer_namespace=$5
        AND (($6::uuid IS NOT NULL AND t.object_entity_id=$6) OR ($7::text IS NOT NULL AND EXISTS (
            SELECT 1 FROM engram.homewalk_image_teachings naming
            JOIN engram.entity_aliases a ON (a.tenant_id,a.site_id,a.alias_id,a.entity_id,a.source_event_id)=
                (naming.tenant_id,naming.site_id,naming.object_alias_id,naming.object_entity_id,naming.assertion_event_id)
            WHERE naming.tenant_id=t.tenant_id AND naming.site_id=t.site_id AND naming.purpose=t.purpose
              AND naming.profile_sha256=t.profile_sha256 AND naming.producer_namespace=t.producer_namespace
              AND naming.object_entity_id=t.object_entity_id AND a.alias_kind='NAME' AND a.alias_value=$7
              AND a.purpose_scope=ARRAY[t.purpose]))) ORDER BY t.assertion_event_id LIMIT 33",
        &[&context.tenant_id(),&context.site_id(),&context.purpose(),&&context.profile_sha256()[..],
            &context.producer_namespace(),&object,&name]).await.map_err(history::database)?;
    Ok(rows.iter().map(|row| row.get(0)).collect())
}
