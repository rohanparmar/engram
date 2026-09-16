//! Once-allocated effect correlation; canonical Entity and alias owners do writes.
pub(super) use super::super::image_entities::uuid;
use super::super::image_entities::{self, scope_strings, ImageEntity};
use super::{Error, ImageSource, ImageTeachingResult, LocalHomewalkContext};
use engram_core::entity::{EntityType, PrivacyScope};
use engram_core::proto::HomewalkImageEntityIntent;
use tokio_postgres::Transaction;
use uuid::Uuid;

pub(super) async fn existing(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageSource,
    scope: &PrivacyScope,
) -> Result<Option<ImageTeachingResult>, Error> {
    let id = uuid(&source.event.event_id)?;
    let row = tx.query_opt("SELECT * FROM engram.homewalk_image_teachings WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND assertion_event_id=$4",
        &[&context.tenant_id(), &context.site_id(), &context.purpose(), &id]).await.map_err(database)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let image = source
        .assertion
        .image
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let selection = image.source.as_ref().ok_or(Error::InvalidEnvelope)?;
    if row.get::<_, Vec<u8>>("profile_sha256") != context.profile_sha256()
        || row.get::<_, String>("producer_namespace") != context.producer_namespace()
        || row.get::<_, Vec<u8>>("assertion_wire_sha256") != source.wire_sha256
        || row.get::<_, Vec<u8>>("source_import_request_sha256")
            != source.assertion.source_import_request_sha256
        || row.get::<_, Uuid>("source_import_id") != uuid(&source.assertion.source_import_id)?
        || row.get::<_, Uuid>("source_event_id") != uuid(&selection.event_id)?
        || row.get::<_, i32>("reference_ordinal") != ordinal(source)?
        || row.get::<_, Vec<String>>("entity_privacy_scope") != scope_strings(scope)
    {
        return Err(Error::Conflict);
    }
    Ok(Some(ImageTeachingResult {
        assertion_event_id: id,
        source_import_id: row.get("source_import_id"),
        object_entity_id: row.get("object_entity_id"),
        place_entity_id: row.get("place_entity_id"),
        object_alias_id: row.get("object_alias_id"),
        place_alias_id: row.get("place_alias_id"),
        claim_id: row.get("claim_id"),
    }))
}

pub(super) fn allocate(source: &ImageSource) -> Result<ImageTeachingResult, Error> {
    let endpoint =
        |intent: Option<&HomewalkImageEntityIntent>| -> Result<(Uuid, Option<Uuid>), Error> {
            image_entities::allocate(intent.ok_or(Error::InvalidEnvelope)?)
        };
    let (object_entity_id, object_alias_id) = endpoint(source.assertion.object.as_ref())?;
    let (place_entity_id, place_alias_id) = endpoint(source.assertion.place.as_ref())?;
    Ok(ImageTeachingResult {
        assertion_event_id: uuid(&source.event.event_id)?,
        source_import_id: uuid(&source.assertion.source_import_id)?,
        object_entity_id,
        place_entity_id,
        object_alias_id,
        place_alias_id,
        claim_id: Uuid::now_v7(),
    })
}

pub(super) async fn endpoints(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageSource,
    effects: &ImageTeachingResult,
    privacy: &PrivacyScope,
    create: bool,
) -> Result<(), Error> {
    image_entities::apply(
        tx,
        context,
        &[
            ImageEntity {
                intent: source
                    .assertion
                    .object
                    .as_ref()
                    .ok_or(Error::InvalidEnvelope)?,
                id: effects.object_entity_id,
                alias: effects.object_alias_id,
                kind: EntityType::ObjectInstance,
                assertion_event_id: effects.assertion_event_id,
            },
            ImageEntity {
                intent: source
                    .assertion
                    .place
                    .as_ref()
                    .ok_or(Error::InvalidEnvelope)?,
                id: effects.place_entity_id,
                alias: effects.place_alias_id,
                kind: EntityType::Place,
                assertion_event_id: effects.assertion_event_id,
            },
        ],
        privacy,
        create,
    )
    .await
}

pub(super) async fn retain(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageSource,
    effects: &ImageTeachingResult,
    privacy: &PrivacyScope,
    segment: Uuid,
    new: bool,
) -> Result<(), Error> {
    let selection = source
        .assertion
        .image
        .as_ref()
        .and_then(|i| i.source.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    if new {
        tx.execute("INSERT INTO engram.homewalk_image_teachings (tenant_id,site_id,purpose,purpose_scope,profile_sha256,producer_namespace,
            assertion_event_id,assertion_wire_sha256,source_import_id,source_import_request_sha256,source_event_id,reference_ordinal,evidence_segment_id,
            object_entity_id,place_entity_id,object_alias_id,place_alias_id,claim_id,entity_privacy_scope)
            VALUES ($1,$2,$3,ARRAY[$3::text],$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)",
            &[&context.tenant_id(),&context.site_id(),&context.purpose(),&&context.profile_sha256()[..],&context.producer_namespace(),
                &effects.assertion_event_id,&&source.wire_sha256[..],&effects.source_import_id,&source.assertion.source_import_request_sha256,
                &uuid(&selection.event_id)?,&ordinal(source)?,&segment,&effects.object_entity_id,&effects.place_entity_id,
                &effects.object_alias_id,&effects.place_alias_id,&effects.claim_id,&scope_strings(privacy)]).await.map_err(database)?;
    }
    let row = tx.query_opt("SELECT evidence_segment_id FROM engram.homewalk_image_teachings WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND assertion_event_id=$4",
        &[&context.tenant_id(), &context.site_id(), &context.purpose(), &effects.assertion_event_id]).await.map_err(database)?.ok_or(Error::Conflict)?;
    if row.get::<_, Uuid>(0) != segment
        || existing(tx, context, source, privacy).await?.as_ref() != Some(effects)
    {
        return Err(Error::Conflict);
    }
    Ok(())
}
fn ordinal(source: &ImageSource) -> Result<i32, Error> {
    source
        .assertion
        .image
        .as_ref()
        .and_then(|i| i.source.as_ref())
        .and_then(|s| s.evidence_ref_ordinal)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or(Error::InvalidEnvelope)
}
fn database(error: tokio_postgres::Error) -> Error {
    super::history::database(error)
}
