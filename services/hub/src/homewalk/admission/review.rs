//! Current-scope retained review resolution. No Claim, receipt or effect writes.

use std::collections::{BTreeMap, BTreeSet};

use engram_core::event::SchemaAdmission;
use engram_core::homewalk_ingest::{
    decode_import_verification, decode_verified_import_request, ValidatedVerifiedImportRequest,
};
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::homewalk_review::{correlate_reviews, CorrelatedReviews};
use engram_core::proto::EventEnvelope;
use engram_core::source_admission::{
    SourceAdmissionPolicySnapshot, SourcePolicyMatchedEventEnvelope,
};
use prost::Message as _;
use tokio_postgres::{IsolationLevel, Row, Transaction};
use uuid::Uuid;

use super::imports::accepted_sources;
use super::postgres::{allows_reviewed_source_payload, authorize_in_transaction};
use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    LocalHomewalkContext, SourceRole,
};
use crate::events::{
    encode_integrity_receipt, encode_schema_receipt, encode_source_policy_receipt,
    require_current_local_candidate, scope_transaction,
};

/// Owner-created point-in-time source resolution, distinct from the pure,
/// unauthenticated correlation result. It is NOT a reusable current-access or
/// write permit; every subsequent effect must recheck its own current grant.
pub struct ResolvedReviews {
    correlation: CorrelatedReviews,
    request_sha256: [u8; 32],
}

/// Internal source-owner result created only after retained admission checks.
/// It is transaction-local evidence, never a reusable authorization token.
pub(crate) struct RetainedReviews {
    pub(super) resolved: ResolvedReviews,
    pub(super) request: ValidatedVerifiedImportRequest,
    native: Box<super::native_sources::RetainedNativeSources>,
}

impl RetainedReviews {
    pub(crate) fn correlation(&self) -> &CorrelatedReviews {
        self.resolved.correlation()
    }

    pub(crate) fn exact_sources(&self) -> &BTreeMap<Vec<u8>, Vec<u8>> {
        self.native.exact_sources()
    }

    pub(crate) fn request(&self) -> &ValidatedVerifiedImportRequest {
        &self.request
    }

    pub(crate) fn events(&self) -> &BTreeMap<Vec<u8>, EventEnvelope> {
        self.native.events()
    }

    pub(crate) fn native_sources(&self) -> &super::native_sources::RetainedNativeSources {
        &self.native
    }
}

impl ResolvedReviews {
    /// Complete exact payload correlations; qualification remains pending.
    #[must_use]
    pub const fn correlation(&self) -> &CorrelatedReviews {
        &self.correlation
    }
    /// Exact v2 request whose signed source records the owner resolved.
    #[must_use]
    pub const fn request_sha256(&self) -> &[u8; 32] {
        &self.request_sha256
    }
}

impl HomewalkAdmissionStore<'_> {
    /// Resolve source-bound review inputs under a current local controller grant.
    /// This is not a source-consent or action permit and does not run validators.
    ///
    /// # Errors
    /// Rejects unavailable or hidden sources, stale grants and invalid bindings.
    pub async fn resolve_reviews(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
        profile: &WorldMemoryProfile,
    ) -> Result<ResolvedReviews, Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        let context = self.context.event_context(self.context.operator)?;
        scope_transaction(&tx, &context)
            .await
            .map_err(|_| Error::Database)?;
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        let retained = resolve_reviews_in_transaction(
            &tx,
            &self.context,
            &self.ledger.schema_admission,
            policy,
            secret,
            wire,
            profile,
        )
        .await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(retained.resolved)
    }
}

/// Current caller operation, distinct from historical source grant provenance.
#[derive(Clone, Copy)]
pub(super) enum ReviewAccess<'a> {
    Import(&'a CapabilitySecret),
    MemoryRead(&'a CapabilitySecret),
}
impl ReviewAccess<'_> {
    async fn authorize(
        self,
        tx: &Transaction<'_>,
        context: &LocalHomewalkContext,
    ) -> Result<(), Error> {
        let (secret, kind) = match self {
            Self::Import(secret) => (secret, CapabilityKind::Import),
            Self::MemoryRead(secret) => (secret, CapabilityKind::MemoryRead),
        };
        let caller = authorize_in_transaction(tx, context, secret, kind).await?;
        if matches!(self, Self::Import(_))
            && !matches!(caller.role(), SourceRole::Bridge | SourceRole::Human)
        {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }
}

/// Caller owns READ COMMITTED scoping and commit/rollback, and must recheck
/// current authorization after any subsequent I/O/effects before committing.
pub(crate) async fn resolve_reviews_in_transaction(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    admission: &SchemaAdmission<'_>,
    policy: &SourceAdmissionPolicySnapshot,
    secret: &CapabilitySecret,
    wire: &[u8],
    profile: &WorldMemoryProfile,
) -> Result<RetainedReviews, Error> {
    resolve_reviews_for_access(
        tx,
        context,
        admission,
        policy,
        ReviewAccess::Import(secret),
        wire,
        profile,
    )
    .await
}

pub(super) async fn resolve_reviews_for_access(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    admission: &SchemaAdmission<'_>,
    policy: &SourceAdmissionPolicySnapshot,
    access: ReviewAccess<'_>,
    wire: &[u8],
    profile: &WorldMemoryProfile,
) -> Result<RetainedReviews, Error> {
    access.authorize(tx, context).await?;
    // Authentication precedes the closed command decoder.
    let request = decode_verified_import_request(wire).map_err(|_| Error::InvalidEnvelope)?;
    let inner = request
        .request()
        .import_request
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let ids: BTreeSet<_> = inner
        .source_event_ids
        .iter()
        .chain(&inner.review_receipt_event_ids)
        .cloned()
        .collect();
    if ids.len() > 512 {
        return Err(Error::InvalidEnvelope);
    }
    let ids: Vec<_> = ids.into_iter().collect();
    require_current_local_candidate(tx, &context.event_context(context.operator)?, policy)
        .await
        .map_err(|_| Error::AccessDenied)?;
    let sources = accepted_sources(tx, context, admission, &ids).await?;
    if sources.len() != ids.len() {
        return Err(Error::AccessDenied);
    }
    let checked = checked_payloads(tx, context, admission, policy, &sources, false).await?;
    let verification = decode_import_verification(
        checked
            .payloads
            .get(&request.request().source_verification_event_id)
            .ok_or(Error::AccessDenied)?,
        &request,
    )
    .map_err(|_| Error::InvalidEnvelope)?;
    let correlation = correlate_reviews(&request, &checked.payloads, profile)
        .map_err(|_| Error::InvalidEnvelope)?;
    let native = super::native_sources::RetainedNativeSources::from_checked(
        sources,
        checked.events,
        request.request().source_verification_event_id.clone(),
        verification.clone(),
        *request.request_sha256(),
        &inner.source_manifest_sha256,
    )?;
    let retained = RetainedReviews {
        resolved: ResolvedReviews {
            correlation,
            request_sha256: *request.request_sha256(),
        },
        request,
        native: Box::new(native),
    };
    for selection in retained
        .request()
        .request()
        .import_request
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?
        .source_evidence
        .iter()
        .map(Some)
        .chain(
            verification
                .documents
                .iter()
                .map(|document| document.source.as_ref()),
        )
    {
        let selection = selection.ok_or(Error::InvalidEnvelope)?;
        let event = retained
            .events()
            .get(&selection.event_id)
            .ok_or(Error::AccessDenied)?;
        let ordinal = selection
            .evidence_ref_ordinal
            .ok_or(Error::InvalidEnvelope)? as usize;
        if event.evidence_refs.get(ordinal).is_none() {
            return Err(Error::InvalidEnvelope);
        }
    }
    recheck_review_access(tx, context, policy, access).await?;
    Ok(retained)
}

pub(crate) async fn recheck_review_controller(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    secret: &CapabilitySecret,
) -> Result<(), Error> {
    recheck_review_access(tx, context, policy, ReviewAccess::Import(secret)).await
}

pub(super) async fn recheck_review_access(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    access: ReviewAccess<'_>,
) -> Result<(), Error> {
    require_current_local_candidate(tx, &context.event_context(context.operator)?, policy)
        .await
        .map_err(|_| Error::AccessDenied)?;
    access.authorize(tx, context).await
}

pub(super) struct CheckedPayloads {
    pub(super) payloads: BTreeMap<Vec<u8>, Vec<u8>>,
    pub(super) events: BTreeMap<Vec<u8>, EventEnvelope>,
}

pub(super) async fn checked_payloads(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    admission: &SchemaAdmission<'_>,
    policy: &SourceAdmissionPolicySnapshot,
    sources: &BTreeMap<Vec<u8>, Vec<u8>>,
    source_only: bool,
) -> Result<CheckedPayloads, Error> {
    let ids = sources
        .keys()
        .map(|id| Uuid::from_slice(id).map_err(|_| Error::Database))
        .collect::<Result<Vec<_>, _>>()?;
    // Attribution is the admission sidecar's original grant, not a caller role.
    // The canonical Event and immutable Actor must also remain RLS-visible.
    let rows = tx.query("SELECT s.event_id,g.actor_id,g.source_role,g.capability_kind,
        r.schema_receipt,r.integrity_profile,r.integrity_receipt,r.source_policy_profile,
        r.source_policy_receipt,r.policy_snapshot_sha256,r.policy_epoch::text,
        r.payload_type_url,r.admission_scope,r.purpose_scope AS admission_purposes,
        e.event_type,e.schema_version,e.payload,e.content_hash,e.privacy_class::text,e.purpose_scope
        FROM engram.homewalk_source_admissions s
        JOIN engram.homewalk_capability_grants g USING (tenant_id,site_id,grant_id)
        JOIN engram.actors a ON (a.tenant_id,a.site_id,a.actor_id,a.actor_type)=(g.tenant_id,g.site_id,g.actor_id,g.actor_type)
        JOIN engram.events e ON (e.tenant_id,e.site_id,e.event_id,e.source_actor_id)=(s.tenant_id,s.site_id,s.event_id,g.actor_id)
        JOIN engram.event_admission_records r ON (r.tenant_id,r.site_id,r.event_id)=(s.tenant_id,s.site_id,s.event_id)
        WHERE s.event_id=ANY($1) AND s.profile_sha256=$2 AND s.producer_namespace=$3 AND s.purpose=$4 ORDER BY s.event_id",
        &[&ids, &&context.fingerprint[..], &context.producer.as_str(), &context.purpose.as_str()]).await.map_err(|_| Error::Database)?;
    if rows.len() != sources.len() {
        return Err(Error::AccessDenied);
    }
    let mut payloads = BTreeMap::new();
    let mut events = BTreeMap::new();
    for row in rows {
        let id: Uuid = row.get(0);
        let exact = sources
            .get(id.as_bytes().as_slice())
            .ok_or(Error::Database)?;
        let event = policy
            .evaluate(super::schemas::decode_configured_or_retained_source(
                admission,
                exact,
                &row.get::<_, Vec<u8>>("schema_receipt"),
            )?)
            .map_err(|_| Error::AccessDenied)?;
        check_stored_receipts(&row, context, policy, &event)?;
        let role = SourceRole::from_str(row.get(2)).ok_or(Error::AccessDenied)?;
        let expected_kind = if role == SourceRole::Human {
            CapabilityKind::Review
        } else {
            CapabilityKind::Import
        };
        if event.event().source_actor_id != row.get::<_, Uuid>(1).as_bytes()
            || row.get::<_, &str>(3) != expected_kind.as_str()
            || !event.event().robot_id.is_empty()
            || !event.event().robot_boot_id.is_empty()
            || event.event().source_sequence.is_some()
            || !(if source_only {
                allows_native_source_payload(role, expected_kind, event.event())
            } else {
                allows_reviewed_source_payload(role, expected_kind, event.event())
            })
        {
            return Err(Error::AccessDenied);
        }
        payloads.insert(
            id.as_bytes().to_vec(),
            event
                .event()
                .payload
                .as_ref()
                .ok_or(Error::Database)?
                .value
                .clone(),
        );
        events.insert(id.as_bytes().to_vec(), event.event().clone());
    }
    Ok(CheckedPayloads { payloads, events })
}

fn allows_native_source_payload(
    role: SourceRole,
    kind: CapabilityKind,
    event: &EventEnvelope,
) -> bool {
    if super::app_source::allows_payload(role, kind, event) {
        return true;
    }
    let registration = match (role, kind) {
        (SourceRole::Capture, CapabilityKind::Import) => {
            engram_core::event::evidence_object_schema_registration()
        }
        (SourceRole::Bridge, CapabilityKind::Import) => {
            engram_core::homewalk_admission::aa9_source_verification_schema_registrations()[0]
        }
        _ => return false,
    };
    event.event_type == registration.event_type
        && event.schema_version == registration.schema_version
        && event
            .payload
            .as_ref()
            .is_some_and(|payload| payload.type_url == registration.payload_type_url)
}

pub(super) fn check_stored_receipts(
    row: &Row,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    matched: &SourcePolicyMatchedEventEnvelope,
) -> Result<(), Error> {
    let event = matched.event();
    let payload = event.payload.as_ref().ok_or(Error::Database)?;
    let purposes = vec![context.purpose.as_str().to_owned()];
    if row.get::<_, Vec<u8>>("schema_receipt") != encode_schema_receipt(matched.schema_receipt())
        || row.get::<_, String>("integrity_profile") != matched.integrity_receipt().profile()
        || row.get::<_, Vec<u8>>("integrity_receipt")
            != encode_integrity_receipt(matched.integrity_receipt())
        || row.get::<_, String>("source_policy_profile")
            != matched.source_policy_match_receipt().profile()
        || row.get::<_, Vec<u8>>("source_policy_receipt")
            != encode_source_policy_receipt(matched.source_policy_match_receipt())
        || row.get::<_, Vec<u8>>("policy_snapshot_sha256") != policy.sha256()
        || row.get::<_, String>("policy_epoch") != policy.policy_epoch().to_string()
        || row.get::<_, String>("payload_type_url") != payload.type_url
        || row.get::<_, String>("admission_scope") != "local-development-only"
        || row.get::<_, String>("event_type") != event.event_type
        || row.get::<_, String>("schema_version") != event.schema_version
        || row.get::<_, Vec<u8>>("payload") != payload.encode_to_vec()
        || row.get::<_, Vec<u8>>("content_hash") != event.content_hash
        || row.get::<_, String>("privacy_class")
            != context
                .privacy
                .as_str_name()
                .trim_start_matches("PRIVACY_CLASS_")
        || row.get::<_, Vec<String>>("purpose_scope") != purposes
        || row.get::<_, Vec<String>>("admission_purposes") != purposes
    {
        return Err(Error::Database);
    }
    Ok(())
}
