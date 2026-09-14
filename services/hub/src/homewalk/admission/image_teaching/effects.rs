//! Once-allocated effect correlation; canonical Entity and alias owners do writes.
use super::{Error, ImageSource, ImageTeachingResult, LocalHomewalkContext};
use crate::entities::{
    postgres::{add_alias_in_transaction, create_entity_in_transaction},
    AliasValidity, EntityRegistryContext,
};
use chrono::{DateTime, Utc};
use engram_core::entity::{
    AliasId, AliasKind, Entity, EntityAlias, EntityId, EntityStatus, EntityType, EventId,
    PrivacyScope, ScopeValue, SiteId,
};
use engram_core::proto::{homewalk_image_entity_intent::Decision, HomewalkImageEntityIntent};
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
            match intent
                .and_then(|i| i.decision.as_ref())
                .ok_or(Error::InvalidEnvelope)?
            {
                Decision::CreateDistinct(_) => Ok((Uuid::now_v7(), Some(Uuid::now_v7()))),
                Decision::SelectExistingEntityId(id) => Ok((uuid(id)?, None)),
            }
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

#[allow(
    clippy::too_many_lines,
    reason = "both typed endpoints and their sourced aliases share one ordered canonical validation"
)]
pub(super) async fn endpoints(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    source: &ImageSource,
    effects: &ImageTeachingResult,
    privacy: &PrivacyScope,
    create: bool,
) -> Result<(), Error> {
    let registry = EntityRegistryContext::new(
        context.tenant_id(),
        context.site_id(),
        context.operator_actor_id(),
        context.purpose(),
    )
    .map_err(|_| Error::InvalidConfiguration)?;
    // Lock all preexisting projections in canonical order; no name-based lookup.
    let mut ids = vec![effects.object_entity_id, effects.place_entity_id];
    ids.sort_unstable();
    tx.query("SELECT entity_id FROM engram.entities WHERE entity_id=ANY($1) ORDER BY entity_id FOR SHARE", &[&ids]).await.map_err(database)?;
    for (intent, id, alias, kind) in [
        (
            source.assertion.object.as_ref(),
            effects.object_entity_id,
            effects.object_alias_id,
            EntityType::ObjectInstance,
        ),
        (
            source.assertion.place.as_ref(),
            effects.place_entity_id,
            effects.place_alias_id,
            EntityType::Place,
        ),
    ] {
        let intent = intent.ok_or(Error::InvalidEnvelope)?;
        let entity = Entity::new(
            EntityId::from_bytes(*id.as_bytes()).map_err(|_| Error::InvalidEnvelope)?,
            SiteId::from_bytes(*context.site_id().as_bytes())
                .map_err(|_| Error::InvalidEnvelope)?,
            kind,
            EntityStatus::Active,
            None,
            privacy.clone(),
        )
        .map_err(|_| Error::InvalidEnvelope)?;
        match intent.decision.as_ref().ok_or(Error::InvalidEnvelope)? {
            Decision::CreateDistinct(named) => {
                let alias_id = alias.ok_or(Error::Conflict)?;
                let valid = named
                    .alias_valid_time
                    .as_ref()
                    .ok_or(Error::InvalidEnvelope)?;
                let start = stamp(valid.start.ok_or(Error::InvalidEnvelope)?)?;
                let end = valid.end.map(stamp).transpose()?;
                if create {
                    create_entity_in_transaction(tx, &registry, &entity)
                        .await
                        .map_err(|_| Error::Conflict)?;
                    let scope = PrivacyScope::new(vec![ScopeValue::new(context.purpose())
                        .map_err(|_| Error::InvalidConfiguration)?])
                    .map_err(|_| Error::InvalidConfiguration)?;
                    let alias = EntityAlias::new(
                        AliasId::from_bytes(*alias_id.as_bytes()).map_err(|_| Error::Database)?,
                        entity.site_id(),
                        entity.entity_id(),
                        AliasKind::Name,
                        &named.name,
                        scope,
                        EventId::from_bytes(*effects.assertion_event_id.as_bytes())
                            .map_err(|_| Error::InvalidEnvelope)?,
                        1,
                    )
                    .map_err(|_| Error::InvalidEnvelope)?;
                    add_alias_in_transaction(
                        tx,
                        &registry,
                        &alias,
                        AliasValidity::new(start, end).map_err(|_| Error::InvalidEnvelope)?,
                    )
                    .await
                    .map_err(|_| Error::Conflict)?;
                }
                let row = tx.query_opt("SELECT entity_id,alias_kind,alias_value,lower(valid_time),upper(valid_time),source_event_id,version,purpose_scope FROM engram.entity_aliases WHERE tenant_id=$1 AND site_id=$2 AND alias_id=$3",
                    &[&context.tenant_id(), &context.site_id(), &alias_id]).await.map_err(database)?.ok_or(Error::Conflict)?;
                if row.get::<_, Uuid>(0) != id
                    || row.get::<_, String>(1) != "NAME"
                    || row.get::<_, String>(2) != named.name
                    || row.get::<_, DateTime<Utc>>(3) != start
                    || row.get::<_, Option<DateTime<Utc>>>(4) != end
                    || row.get::<_, Uuid>(5) != effects.assertion_event_id
                    || row.get::<_, i32>(6) != 1
                    || row.get::<_, Vec<String>>(7) != [context.purpose()]
                {
                    return Err(Error::Conflict);
                }
            }
            Decision::SelectExistingEntityId(selected) => {
                if selected != id.as_bytes() || alias.is_some() {
                    return Err(Error::Conflict);
                }
            }
        }
        let row = tx.query_opt("SELECT entity_type,status::text,merge_target_entity_id,privacy_scope,purpose_scope FROM engram.entities WHERE tenant_id=$1 AND site_id=$2 AND entity_id=$3",
            &[&context.tenant_id(), &context.site_id(), &id]).await.map_err(database)?.ok_or(Error::AccessDenied)?;
        if row.get::<_, String>(0) != kind.as_str()
            || row.get::<_, String>(1) != "ACTIVE"
            || row.get::<_, Option<Uuid>>(2).is_some()
            || row.get::<_, Vec<String>>(3) != scope_strings(privacy)
            || row.get::<_, Vec<String>>(4) != [context.purpose()]
        {
            return Err(Error::AccessDenied);
        }
    }
    Ok(())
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
fn scope_strings(scope: &PrivacyScope) -> Vec<String> {
    scope.values().map(|v| v.as_str().to_owned()).collect()
}
fn stamp(value: prost_types::Timestamp) -> Result<DateTime<Utc>, Error> {
    if value.nanos % 1000 != 0 {
        return Err(Error::InvalidEnvelope);
    }
    DateTime::from_timestamp(
        value.seconds,
        u32::try_from(value.nanos).map_err(|_| Error::InvalidEnvelope)?,
    )
    .ok_or(Error::InvalidEnvelope)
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
pub(super) fn uuid(bytes: &[u8]) -> Result<Uuid, Error> {
    Uuid::from_slice(bytes).map_err(|_| Error::InvalidEnvelope)
}
fn database(error: tokio_postgres::Error) -> Error {
    super::history::database(error)
}
