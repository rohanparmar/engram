//! Immutable correlation only; Entity/alias writes belong to the canonical registry.
use super::super::image_entities::{scope_strings, uuid};
use super::{Error, ImageIdentityResult, ImageIdentitySource, LocalHomewalkContext};
use engram_core::{claim::ExactTimestamp, entity::PrivacyScope};
use tokio_postgres::Transaction;
use uuid::Uuid;

pub(super) struct RetainedIdentity {
    pub effects: ImageIdentityResult,
    pub segment: Uuid,
    pub recorded_at: ExactTimestamp,
}

pub(super) async fn existing(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageIdentitySource,
    privacy: &PrivacyScope,
) -> Result<Option<RetainedIdentity>, Error> {
    let id = uuid(&source.event.event_id)?;
    let row = tx.query_opt("SELECT * FROM engram.homewalk_image_identities WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND assertion_event_id=$4",
        &[&context.tenant_id(), &context.site_id(), &context.purpose(), &id]).await.map_err(|_| Error::Database)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let selected = source
        .assertion
        .image
        .as_ref()
        .and_then(|i| i.source.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    if row.get::<_, Vec<u8>>("profile_sha256") != context.profile_sha256()
        || row.get::<_, String>("producer_namespace") != context.producer_namespace()
        || row.get::<_, Vec<u8>>("assertion_wire_sha256") != source.wire_sha256
        || row.get::<_, Vec<u8>>("source_import_request_sha256")
            != source.assertion.source_import_request_sha256
        || row.get::<_, Uuid>("source_import_id") != uuid(&source.assertion.source_import_id)?
        || row.get::<_, Uuid>("source_event_id") != uuid(&selected.event_id)?
        || row.get::<_, i32>("reference_ordinal") != ordinal(source)?
        || row.get::<_, String>("entity_type") != source.kind()?.as_str()
        || row.get::<_, Vec<String>>("entity_privacy_scope") != scope_strings(privacy)
    {
        return Err(Error::Conflict);
    }
    let at: chrono::DateTime<chrono::Utc> = row.get("recorded_at");
    Ok(Some(RetainedIdentity {
        effects: ImageIdentityResult {
            assertion_event_id: id,
            source_import_id: row.get("source_import_id"),
            entity_id: row.get("entity_id"),
            alias_id: row.get("alias_id"),
        },
        segment: row.get("evidence_segment_id"),
        recorded_at: ExactTimestamp::new(at.timestamp(), at.timestamp_subsec_nanos())
            .map_err(|_| Error::Database)?,
    }))
}

pub(super) fn allocate(source: &ImageIdentitySource) -> Result<ImageIdentityResult, Error> {
    let (entity_id, alias_id) = super::super::image_entities::allocate(
        source
            .assertion
            .identity
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?,
    )?;
    Ok(ImageIdentityResult {
        assertion_event_id: uuid(&source.event.event_id)?,
        source_import_id: uuid(&source.assertion.source_import_id)?,
        entity_id,
        alias_id,
    })
}

pub(super) async fn insert(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageIdentitySource,
    effects: &ImageIdentityResult,
    privacy: &PrivacyScope,
    segment: Uuid,
) -> Result<(), Error> {
    let selection = source
        .assertion
        .image
        .as_ref()
        .and_then(|i| i.source.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    tx.execute("INSERT INTO engram.homewalk_image_identities (tenant_id,site_id,purpose,purpose_scope,profile_sha256,producer_namespace,
        assertion_event_id,assertion_wire_sha256,source_import_id,source_import_request_sha256,source_event_id,reference_ordinal,evidence_segment_id,
        entity_id,alias_id,entity_type,entity_privacy_scope)
        VALUES ($1,$2,$3,ARRAY[$3::text],$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)",
        &[&context.tenant_id(),&context.site_id(),&context.purpose(),&&context.profile_sha256()[..],&context.producer_namespace(),
            &effects.assertion_event_id,&&source.wire_sha256[..],&effects.source_import_id,&source.assertion.source_import_request_sha256,
            &uuid(&selection.event_id)?,&ordinal(source)?,&segment,&effects.entity_id,&effects.alias_id,&source.kind()?.as_str(),&scope_strings(privacy)])
        .await.map_err(|_| Error::Database)?;
    Ok(())
}

fn ordinal(source: &ImageIdentitySource) -> Result<i32, Error> {
    source
        .assertion
        .image
        .as_ref()
        .and_then(|i| i.source.as_ref())
        .and_then(|s| s.evidence_ref_ordinal)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or(Error::InvalidEnvelope)
}
