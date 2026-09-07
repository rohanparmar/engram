//! Reuse canonical Event/evidence retention; source-policy matching is not consent.

use chrono::{DateTime, Utc};
use ed25519_dalek::VerifyingKey;
use engram_core::event::{
    evidence_object_schema_registration, SchemaAdmission, SchemaValidatedEventEnvelope,
};
use engram_core::proto::{EvidenceKind, EvidenceObject, PrivacyClass, RetentionClass};
use engram_core::signature::{
    verify, IntegrityVerifiedEventEnvelope, KeyValidity, VerificationKeyRecord,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use prost::Message as _;
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{validation, wire, ConsentError as Error, InstalledConsentAuthority};
use crate::events::{
    encode_integrity_receipt, encode_schema_receipt, encode_source_policy_receipt,
    scope_transaction, SiteEventContext,
};

pub(super) struct RetainedSource {
    pub event_id: Uuid,
    pub evidence_id: Uuid,
    pub wire_sha256: [u8; 32],
    pub sha256: [u8; 32],
    pub bytes: i64,
}

pub(super) async fn enrollment_sources(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    body: &wire::EnrollmentCommand,
    now: DateTime<Utc>,
) -> Result<Vec<RetainedSource>, Error> {
    let p = &authority.profile;
    let mut sources = vec![
        resolve(
            tx,
            authority,
            &body.corpus,
            &p.enrollment_key,
            p.maximum_corpus_bytes,
        )
        .await?,
        resolve(tx, authority, &body.coverage, &p.verifier_key, 1_048_576).await?,
    ];
    for person in &body.participant_authorities {
        validation::current_key(&person.key, now)?;
        sources.push(
            resolve(
                tx,
                authority,
                &person.attestation,
                &person.key,
                4 * 1_048_576,
            )
            .await?,
        );
        sources.push(
            resolve(
                tx,
                authority,
                &person.verification,
                &p.verifier_key,
                1_048_576,
            )
            .await?,
        );
    }
    Ok(sources)
}

pub(super) async fn resolve_known(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    body: &wire::EnrollmentCommand,
    source: &wire::Source,
) -> Result<RetainedSource, Error> {
    let p = &authority.profile;
    scope_transaction(
        tx,
        &SiteEventContext::new(
            super::uuid(&p.tenant_id)?,
            super::uuid(&p.site_id)?,
            super::uuid(&p.receiver_actor_id)?,
            &p.source_purpose,
        )
        .map_err(|_| Error::InvalidConfiguration)?,
    )
    .await
    .map_err(|_| Error::Database)?;
    let row = tx
        .query_opt(
            "SELECT protobuf,schema_receipt FROM engram.event_admission_records WHERE event_id=$1",
            &[&super::uuid(&source.event_id)?],
        )
        .await
        .map_err(|_| Error::Database)?
        .ok_or(Error::AccessDenied)?;
    let event = decode(&row.get::<_, Vec<u8>>(0), &row.get::<_, Vec<u8>>(1))?;
    let actor = Uuid::from_slice(&event.event().source_actor_id)
        .map_err(|_| Error::AccessDenied)?
        .to_string();
    let key = std::iter::once(&p.enrollment_key)
        .chain(body.participant_authorities.iter().map(|a| &a.key))
        .find(|k| k.actor_id == actor)
        .ok_or(Error::AccessDenied)?;
    resolve(tx, authority, source, key, p.maximum_corpus_bytes).await
}

fn decode(wire: &[u8], receipt: &[u8]) -> Result<SchemaValidatedEventEnvelope, Error> {
    let registrations = [evidence_object_schema_registration()];
    let event = SchemaAdmission::new(&registrations)
        .map_err(|_| Error::Database)?
        .decode(wire)
        .map_err(|_| Error::AccessDenied)?;
    if encode_schema_receipt(event.schema_receipt()) == receipt {
        return Ok(event);
    }
    crate::homewalk::admission::decode_retained_source(wire, receipt)
        .map_err(|_| Error::AccessDenied)
}

fn verify_source(
    exact: &[u8],
    schema: &[u8],
    key: &wire::Key,
) -> Result<IntegrityVerifiedEventEnvelope, Error> {
    let public = VerifyingKey::from_bytes(&super::hex::<32>(&key.public_key_hex)?)
        .map_err(|_| Error::AccessDenied)?;
    let start = super::timestamp(&key.not_before_utc)?;
    let end = super::timestamp(&key.not_after_utc)?;
    let validity = KeyValidity::new(
        start.timestamp(),
        start.timestamp_subsec_nanos(),
        end.timestamp(),
        end.timestamp_subsec_nanos(),
    )
    .map_err(|_| Error::InvalidConfiguration)?;
    verify(
        decode(exact, schema)?,
        &VerificationKeyRecord::new(&public, validity),
    )
    .map_err(|_| Error::AccessDenied)
}

async fn source_scope(tx: &Transaction<'_>, p: &wire::Profile) -> Result<(), Error> {
    scope_transaction(
        tx,
        &SiteEventContext::new(
            super::uuid(&p.tenant_id)?,
            super::uuid(&p.site_id)?,
            super::uuid(&p.receiver_actor_id)?,
            &p.source_purpose,
        )
        .map_err(|_| Error::InvalidConfiguration)?,
    )
    .await
    .map_err(|_| Error::Database)
}

pub(super) async fn resolve(
    tx: &Transaction<'_>,
    authority: &InstalledConsentAuthority,
    source: &wire::Source,
    key: &wire::Key,
    maximum: usize,
) -> Result<RetainedSource, Error> {
    let p = &authority.profile;
    let tenant = super::uuid(&p.tenant_id)?;
    let site = super::uuid(&p.site_id)?;
    source_scope(tx, p).await?;
    let bytes = validation::source_bytes(source, maximum)?;
    let event_id = super::uuid(&source.event_id)?;
    let evidence_id = super::uuid(&source.evidence_id)?;
    let row=tx.query_opt("SELECT r.protobuf,r.schema_receipt,r.integrity_receipt,r.source_policy_receipt,r.policy_snapshot_sha256,r.policy_epoch::text,r.integrity_profile,r.source_policy_profile,r.admission_scope,r.payload_type_url,
        e.event_type,e.schema_version,e.payload,e.content_hash,e.privacy_class::text,e.purpose_scope,
        a.actor_type,o.sha256,o.byte_size::text,o.source_actor_id,o.kind::text,o.uri,o.mime_type,o.created_at,o.encrypted,o.key_reference,o.retention_class::text,o.privacy_class::text AS evidence_privacy,o.purpose_scope AS evidence_purpose
        FROM engram.event_admission_records r JOIN engram.events e USING (tenant_id,site_id,event_id)
        JOIN engram.actors a ON (a.tenant_id,a.site_id,a.actor_id)=(e.tenant_id,e.site_id,e.source_actor_id)
        JOIN engram.evidence_objects o ON o.tenant_id=e.tenant_id AND o.site_id=e.site_id AND o.evidence_id=$2
        WHERE r.event_id=$1",&[&event_id,&evidence_id]).await.map_err(|_|Error::Database)?.ok_or(Error::AccessDenied)?;
    let exact: Vec<u8> = row.get("protobuf");
    let schema: Vec<u8> = row.get("schema_receipt");
    let verified = verify_source(&exact, &schema, key)?;
    let policy_row=tx.query_opt("SELECT exact_policy,policy_snapshot_sha256,policy_epoch::text FROM engram.site_event_local_policy WHERE tenant_id=$1 AND site_id=$2",&[&tenant,&site]).await.map_err(|_|Error::Database)?.ok_or(Error::AccessDenied)?;
    let policy =
        SourceAdmissionPolicySnapshot::compile(policy_row.get::<_, Vec<u8>>(0).into_boxed_slice())
            .map_err(|_| Error::AccessDenied)?;
    let matched = policy
        .evaluate(decode(&exact, &schema)?)
        .map_err(|_| Error::AccessDenied)?;
    let event = verified.event();
    let payload = event.payload.as_ref().ok_or(Error::AccessDenied)?;
    let evidence =
        EvidenceObject::decode(payload.value.as_slice()).map_err(|_| Error::AccessDenied)?;
    let expected_actor = super::uuid(&key.actor_id)?;
    let privacy = PrivacyClass::try_from(event.privacy_class)
        .map_err(|_| Error::AccessDenied)?
        .as_str_name()
        .trim_start_matches("PRIVACY_CLASS_");
    let evidence_privacy = PrivacyClass::try_from(evidence.privacy_class)
        .map_err(|_| Error::AccessDenied)?
        .as_str_name()
        .trim_start_matches("PRIVACY_CLASS_");
    let retention = RetentionClass::try_from(evidence.retention_class)
        .map_err(|_| Error::AccessDenied)?
        .as_str_name()
        .trim_start_matches("RETENTION_CLASS_");
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    if event.tenant_id != tenant.as_bytes()
        || event.site_id != site.as_bytes()
        || event.source_actor_id != expected_actor.as_bytes()
        || !event.robot_id.is_empty()
        || !event.robot_boot_id.is_empty()
        || event.source_sequence.is_some()
        || !["HUMAN", "SERVICE"].contains(&row.get::<_, &str>("actor_type"))
        || payload.type_url != evidence_object_schema_registration().payload_type_url
        || row.get::<_, Vec<u8>>("integrity_receipt")
            != encode_integrity_receipt(verified.integrity_receipt())
        || row.get::<_, String>("integrity_profile") != verified.integrity_receipt().profile()
        || row.get::<_, Vec<u8>>("source_policy_receipt")
            != encode_source_policy_receipt(matched.source_policy_match_receipt())
        || row.get::<_, String>("source_policy_profile")
            != matched.source_policy_match_receipt().profile()
        || row.get::<_, Vec<u8>>("policy_snapshot_sha256") != policy.sha256()
        || row.get::<_, String>("policy_epoch") != policy.policy_epoch().to_string()
        || policy_row.get::<_, Vec<u8>>(1) != policy.sha256()
        || policy_row.get::<_, String>(2) != policy.policy_epoch().to_string()
        || row.get::<_, String>("admission_scope") != "local-development-only"
        || row.get::<_, String>("payload_type_url") != payload.type_url
        || row.get::<_, String>("event_type") != event.event_type
        || row.get::<_, String>("schema_version") != event.schema_version
        || row.get::<_, Vec<u8>>("payload") != payload.encode_to_vec()
        || row.get::<_, Vec<u8>>("content_hash") != event.content_hash
        || row.get::<_, String>("privacy_class") != privacy
        || row.get::<_, Vec<String>>("purpose_scope") != [p.source_purpose.clone()]
        || evidence.evidence_id != evidence_id.as_bytes()
        || evidence.site_id != site.as_bytes()
        || evidence.source_actor_id != expected_actor.as_bytes()
        || evidence.sha256 != digest
        || evidence.byte_size != bytes.len() as u64
        || row.get::<_, Vec<u8>>("sha256") != digest
        || row.get::<_, String>("byte_size") != bytes.len().to_string()
        || row.get::<_, Uuid>("source_actor_id") != expected_actor
        || row.get::<_, String>("uri") != evidence.uri
        || row.get::<_, String>("mime_type") != evidence.mime_type
        || row.get::<_, bool>("encrypted") != evidence.encrypted
        || row.get::<_, String>("evidence_privacy") != evidence_privacy
        || row.get::<_, String>("retention_class") != retention
        || row.get::<_, Vec<String>>("evidence_purpose") != [p.source_purpose.clone()]
    {
        return Err(Error::AccessDenied);
    }
    check_metadata(&row, &evidence)?;
    Ok(RetainedSource {
        event_id,
        evidence_id,
        wire_sha256: Sha256::digest(&exact).into(),
        sha256: digest,
        bytes: i64::try_from(bytes.len()).map_err(|_| Error::InvalidCommand)?,
    })
}

fn check_metadata(row: &tokio_postgres::Row, evidence: &EvidenceObject) -> Result<(), Error> {
    let created = evidence.created_at.as_ref().ok_or(Error::AccessDenied)?;
    let kind = EvidenceKind::try_from(evidence.kind).map_err(|_| Error::AccessDenied)?;
    let key_reference = match (evidence.encrypted, evidence.key_reference.is_empty()) {
        (false, true) => None,
        (true, false) => Some(evidence.key_reference.as_slice()),
        _ => return Err(Error::AccessDenied),
    };
    if row.get::<_, DateTime<Utc>>("created_at").timestamp_micros()
        != created.seconds * 1_000_000 + i64::from(created.nanos / 1000)
        || row.get::<_, String>("kind") != kind.as_str_name().trim_start_matches("EVIDENCE_KIND_")
        || row.get::<_, Option<Vec<u8>>>("key_reference").as_deref() != key_reference
    {
        return Err(Error::AccessDenied);
    }
    Ok(())
}
