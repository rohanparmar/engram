//! Canonical Entity and sourced NAME alias writes shared by HUMAN image operations.
use super::{HomewalkAdmissionError as Error, LocalHomewalkContext};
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

pub(super) struct ImageEntity<'a> {
    pub intent: &'a HomewalkImageEntityIntent,
    pub id: Uuid,
    pub alias: Option<Uuid>,
    pub kind: EntityType,
    pub assertion_event_id: Uuid,
}

pub(super) fn allocate(intent: &HomewalkImageEntityIntent) -> Result<(Uuid, Option<Uuid>), Error> {
    match intent.decision.as_ref().ok_or(Error::InvalidEnvelope)? {
        Decision::CreateDistinct(_) => Ok((Uuid::now_v7(), Some(Uuid::now_v7()))),
        Decision::SelectExistingEntityId(id) => Ok((uuid(id)?, None)),
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "canonical typed identities and their sourced aliases share one ordered validation"
)]
pub(super) async fn apply(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    endpoints: &[ImageEntity<'_>],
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
    let mut ids = endpoints.iter().map(|e| e.id).collect::<Vec<_>>();
    ids.sort_unstable();
    tx.query("SELECT entity_id FROM engram.entities WHERE entity_id=ANY($1) ORDER BY entity_id FOR SHARE", &[&ids]).await.map_err(|error| database(&error))?;
    for endpoint in endpoints {
        let ImageEntity {
            intent,
            id,
            alias,
            kind,
            assertion_event_id,
        } = *endpoint;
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
                        EventId::from_bytes(*assertion_event_id.as_bytes())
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
                    &[&context.tenant_id(), &context.site_id(), &alias_id]).await.map_err(|error| database(&error))?.ok_or(Error::Conflict)?;
                if row.get::<_, Uuid>(0) != id
                    || row.get::<_, String>(1) != "NAME"
                    || row.get::<_, String>(2) != named.name
                    || row.get::<_, DateTime<Utc>>(3) != start
                    || row.get::<_, Option<DateTime<Utc>>>(4) != end
                    || row.get::<_, Uuid>(5) != assertion_event_id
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
            &[&context.tenant_id(), &context.site_id(), &id]).await.map_err(|error| database(&error))?.ok_or(Error::AccessDenied)?;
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

pub(super) fn scope_strings(scope: &PrivacyScope) -> Vec<String> {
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
pub(super) fn uuid(bytes: &[u8]) -> Result<Uuid, Error> {
    Uuid::from_slice(bytes).map_err(|_| Error::InvalidEnvelope)
}
fn database(error: &tokio_postgres::Error) -> Error {
    if error.code().is_some_and(|code| code.code() == "P7505") {
        Error::UnsupportedContract
    } else {
        Error::Database
    }
}
