//! One-entry retained HUMAN source consumed only inside the native owner transaction.

use engram_core::event::SchemaAdmission;
use engram_core::homewalk_human_teaching::{
    decode_human_teaching_assertion, human_teaching_schema_registrations,
};
use engram_core::proto::{
    homewalk_predicate_teaching::TaughtValue, homewalk_world_candidate::ProposedValue,
    scalar_value::Value, EventEnvelope, HomewalkHumanTeachingAssertion, HomewalkWorldCandidate,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use prost::Message;
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::review::{check_stored_receipts, RetainedReviews};
use super::{CapabilityKind, HomewalkAdmissionError as Error, LocalHomewalkContext, SourceRole};

pub(super) struct HumanTeachingSource {
    pub(super) event: EventEnvelope,
    pub(super) assertion: HomewalkHumanTeachingAssertion,
    pub(super) wire_sha256: [u8; 32],
}

pub(super) async fn resolve(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    id: Uuid,
    retained: &RetainedReviews,
) -> Result<HumanTeachingSource, Error> {
    let (event, wire_sha256) = retained_human_event(
        tx,
        context,
        policy,
        id,
        human_teaching_schema_registrations(),
    )
    .await?;
    let event = &event;
    if !super::human_teaching::allows_payload(SourceRole::Human, CapabilityKind::Review, event) {
        return Err(Error::AccessDenied);
    }
    super::human_teaching::require_scope(context, event)?;
    let assertion =
        decode_human_teaching_assertion(&event.payload.as_ref().ok_or(Error::Database)?.value)
            .map_err(|_| Error::InvalidEnvelope)?;
    if assertion.teaching.as_ref().and_then(|t| t.scope.as_ref())
        != Some(&super::imports::receipt_scope(context))
    {
        return Err(Error::AccessDenied);
    }
    correlate(&assertion, retained)?;
    require_unique(tx, context, id, &assertion).await?;
    Ok(HumanTeachingSource {
        event: event.clone(),
        assertion,
        wire_sha256,
    })
}

fn correlate<'a>(
    assertion: &HomewalkHumanTeachingAssertion,
    retained: &'a RetainedReviews,
) -> Result<&'a HomewalkWorldCandidate, Error> {
    let teaching = assertion.teaching.as_ref().ok_or(Error::InvalidEnvelope)?;
    let reference = teaching.candidate.as_ref().ok_or(Error::InvalidEnvelope)?;
    let batch = retained.correlation().batch();
    let candidate = batch
        .candidates
        .iter()
        .find(|candidate| candidate.external_candidate_id == reference.external_candidate_id)
        .ok_or(Error::AccessDenied)?;
    let inner = retained
        .request()
        .request()
        .import_request
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let value_matches = matches!((&teaching.taught_value, &candidate.proposed_value),
        (Some(TaughtValue::CanonicalEntityId(left)), Some(ProposedValue::CanonicalValue(right)))
            if matches!(&right.value, Some(Value::EntityId(right)) if left == right));
    if reference.source_session_id != batch.source_session_id
        || reference.source_package_sha256 != batch.source_package_sha256
        || reference.imported_revision != batch.imported_revision
        || reference.candidate_batch_event_id
            != retained.request().request().candidate_batch_event_id
        || reference.candidate_batch_sha256 != inner.reviewed_candidate_batch_sha256
        || reference.candidate_sha256 != Sha256::digest(candidate.encode_to_vec()).as_slice()
        || teaching.subject_external_id != candidate.subject_external_id
        || teaching.predicate != "normal_location"
        || teaching.predicate != candidate.predicate
        || teaching.world_valid_time != candidate.world_valid_time
        || teaching.source_evidence != candidate.source_evidence
        || !value_matches
        || !teaching.supersedes_teaching_event_id.is_empty()
    {
        return Err(Error::AccessDenied);
    }
    Ok(candidate)
}

async fn require_unique(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    id: Uuid,
    assertion: &HomewalkHumanTeachingAssertion,
) -> Result<(), Error> {
    // Bound the local source scan; ambiguity is not latest-wins. The canonical
    // admitted payload is inspected only to conservatively refuse another source.
    let rows = tx
        .query(
            "SELECT s.event_id,e.payload FROM engram.homewalk_source_admissions s
        JOIN engram.events e USING(tenant_id,site_id,event_id)
        WHERE s.profile_sha256=$1 AND s.producer_namespace=$2 AND s.purpose=$3
          AND e.event_type=$4 ORDER BY s.event_id LIMIT 513",
            &[
                &&context.fingerprint[..],
                &context.producer.as_str(),
                &context.purpose.as_str(),
                &human_teaching_schema_registrations()[0].event_type,
            ],
        )
        .await
        .map_err(|_| Error::Database)?;
    if rows.len() > 512 {
        return Err(Error::AccessDenied);
    }
    let reference = assertion
        .teaching
        .as_ref()
        .and_then(|t| t.candidate.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    for row in rows {
        if row.get::<_, Uuid>(0) == id {
            continue;
        }
        let payload = prost_types::Any::decode(row.get::<_, Vec<u8>>(1).as_slice())
            .map_err(|_| Error::Database)?;
        let other = decode_human_teaching_assertion(&payload.value).map_err(|_| Error::Database)?;
        let teaching = other.teaching.as_ref().ok_or(Error::Database)?;
        let candidate = teaching.candidate.as_ref().ok_or(Error::Database)?;
        if teaching.supersedes_teaching_event_id == id.as_bytes()
            || (candidate.source_session_id == reference.source_session_id
                && candidate.source_package_sha256 == reference.source_package_sha256
                && candidate.imported_revision == reference.imported_revision
                && candidate.external_candidate_id == reference.external_candidate_id)
        {
            return Err(Error::AccessDenied);
        }
    }
    Ok(())
}

pub(crate) async fn retained_human_event(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    id: Uuid,
    registrations: &[engram_core::event::EventSchemaRegistration<'_>],
) -> Result<(EventEnvelope, [u8; 32]), Error> {
    let row = tx.query_opt("SELECT s.event_id,s.wire_sha256,g.actor_id,g.source_role,g.capability_kind,
        r.protobuf,r.schema_receipt,r.integrity_profile,r.integrity_receipt,r.source_policy_profile,
        r.source_policy_receipt,r.policy_snapshot_sha256,r.policy_epoch::text,
        r.payload_type_url,r.admission_scope,r.purpose_scope AS admission_purposes,
        e.event_type,e.schema_version,e.payload,e.content_hash,e.privacy_class::text,e.purpose_scope
        FROM engram.homewalk_source_admissions s
        JOIN engram.homewalk_capability_grants g USING (tenant_id,site_id,grant_id)
        JOIN engram.actors a ON (a.tenant_id,a.site_id,a.actor_id,a.actor_type)=(g.tenant_id,g.site_id,g.actor_id,g.actor_type)
        JOIN engram.events e ON (e.tenant_id,e.site_id,e.event_id,e.source_actor_id)=(s.tenant_id,s.site_id,s.event_id,g.actor_id)
        JOIN engram.event_admission_records r ON (r.tenant_id,r.site_id,r.event_id)=(s.tenant_id,s.site_id,s.event_id)
        WHERE s.event_id=$1 AND s.profile_sha256=$2 AND s.producer_namespace=$3 AND s.purpose=$4",
        &[&id, &&context.fingerprint[..], &context.producer.as_str(), &context.purpose.as_str()])
        .await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
    let wire: Vec<u8> = row.get("protobuf");
    let wire_sha256: [u8; 32] = Sha256::digest(&wire).into();
    let registry = SchemaAdmission::new(registrations).map_err(|_| Error::Database)?;
    // First enforce the exact expected HUMAN payload family. Its admission
    // receipt must still be reopened under the original complete registry.
    registry.decode(&wire).map_err(|_| Error::AccessDenied)?;
    let validated = super::schemas::decode_configured_or_retained_source(
        &registry,
        &wire,
        &row.get::<_, Vec<u8>>("schema_receipt"),
    )?;
    let matched = policy
        .evaluate(validated)
        .map_err(|_| Error::AccessDenied)?;
    check_stored_receipts(&row, context, policy, &matched)?;
    let event = matched.event();
    if row.get::<_, Vec<u8>>("wire_sha256") != wire_sha256
        || row.get::<_, &str>("source_role") != SourceRole::Human.as_str()
        || row.get::<_, &str>("capability_kind") != CapabilityKind::Review.as_str()
        || event.event_id != id.as_bytes()
        || event.source_actor_id != row.get::<_, Uuid>("actor_id").as_bytes()
        || event.tenant_id != context.tenant.as_bytes()
        || event.site_id != context.site.as_bytes()
        || event.privacy_class != context.privacy as i32
        || !event.robot_id.is_empty()
        || !event.robot_boot_id.is_empty()
        || event.source_sequence.is_some()
    {
        return Err(Error::AccessDenied);
    }
    Ok((event.clone(), wire_sha256))
}

/// Hold the revocation latch for the retained author's original REVIEW grant.
/// A historical source admission cannot authorize a new canonical mutation.
pub(super) async fn require_current_human_review(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    event: &EventEnvelope,
) -> Result<(), Error> {
    let id = Uuid::from_slice(&event.event_id).map_err(|_| Error::AccessDenied)?;
    let actor = Uuid::from_slice(&event.source_actor_id).map_err(|_| Error::AccessDenied)?;
    let digest: Vec<u8> = tx.query_opt("SELECT g.token_sha256 FROM engram.homewalk_source_admissions s
        JOIN engram.homewalk_capability_grants g USING(tenant_id,site_id,grant_id)
        WHERE s.tenant_id=$1 AND s.site_id=$2 AND s.event_id=$3 AND s.profile_sha256=$4 AND s.purpose=$5",
        &[&context.tenant_id(), &context.site_id(), &id, &&context.profile_sha256()[..], &context.purpose()])
        .await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?.get(0);
    super::postgres::lock(tx, &digest).await?;
    let row = tx.query_opt("SELECT g.grant_id FROM engram.homewalk_capability_grants g
        JOIN engram.actors a ON (a.tenant_id,a.site_id,a.actor_id,a.actor_type)=(g.tenant_id,g.site_id,g.actor_id,g.actor_type)
        WHERE g.token_sha256=$1 AND g.tenant_id=$2 AND g.site_id=$3 AND g.profile_sha256=$4
        AND g.producer_namespace=$5 AND g.purpose=$6 AND g.actor_id=$7 AND g.source_role='HUMAN'
        AND g.capability_kind='REVIEW' AND g.issued_at<=clock_timestamp() AND g.expires_at>clock_timestamp()
        AND NOT EXISTS (SELECT 1 FROM engram.homewalk_capability_revocations r WHERE r.grant_id=g.grant_id)",
        &[&digest, &context.tenant_id(), &context.site_id(), &&context.profile_sha256()[..],
            &context.producer_namespace(), &context.purpose(), &actor])
        .await.map_err(|_| Error::Database)?;
    row.ok_or(Error::AccessDenied).map(|_| ())
}
