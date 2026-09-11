//! PostgreSQL-backed MCAP catalog store.

use std::collections::BTreeMap;

use engram_evidence::{
    CatalogedMcap, ChannelId, ContentSha256, EvidenceId, LocalLocator, McapChannel, McapMessage,
    PrivacyClass, S3CompatibleLocator, StableLocator, MCAP_SELECTOR_PROFILE,
};
use engram_mcap_adapter::RawMcapIndex;
use serde_json::Value;
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, Row, Transaction};
use uuid::Uuid;

use super::{
    catalog_fingerprint, CatalogEventReference, CatalogTimeMode, EvidenceAccessContext,
    EvidenceCatalogError, EvidenceObjectAuthority, IndexMcap, McapCatalogStore,
};

/// Durable `PostgreSQL` implementation of the catalog store seam.
pub struct PostgresMcapCatalogStore {
    client: Client,
    read_only: bool,
}

impl PostgresMcapCatalogStore {
    #[must_use]
    pub const fn new(client: Client) -> Self {
        Self {
            client,
            read_only: false,
        }
    }

    pub(super) const fn new_read_only(client: Client) -> Self {
        Self {
            client,
            read_only: true,
        }
    }
}

impl McapCatalogStore for PostgresMcapCatalogStore {
    async fn authority(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<EvidenceObjectAuthority>, EvidenceCatalogError> {
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        install_context(&transaction, context).await?;
        let authority = transaction
            .query_opt(
                "SELECT sha256, byte_size::text, privacy_class::text
                 FROM engram.evidence_objects
                 WHERE tenant_id = $1 AND site_id = $2 AND evidence_id = $3
                   AND kind = 'MCAP'",
                &[
                    &scope_uuid(context.tenant_id()),
                    &scope_uuid(context.site_id()),
                    &evidence_uuid(evidence_id),
                ],
            )
            .await
            .map_err(map_db_error)?
            .ok_or(EvidenceCatalogError::NotFound)
            .and_then(|row| {
                let expected_digest = ContentSha256::try_from_slice(&row.get::<_, Vec<u8>>(0))
                    .map_err(|_| EvidenceCatalogError::Corrupt)?;
                let file_bytes = parse_u64(&row, 1)?;
                let privacy = parse_privacy(&row.get::<_, String>(2))?;
                Ok(EvidenceObjectAuthority::new(
                    expected_digest,
                    file_bytes,
                    privacy,
                ))
            })?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(Some(authority))
    }

    async fn load(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<CatalogedMcap>, EvidenceCatalogError> {
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        install_context(&transaction, context).await?;
        let evidence_uuid = evidence_uuid(evidence_id);
        let header = transaction
            .query_opt(
                "SELECT c.file_bytes::text, c.content_sha256, c.locator_kind,
                        c.local_root_id, c.relative_path, c.endpoint_origin,
                        c.bucket, c.object_key, o.privacy_class::text
                 FROM engram.mcap_catalogs AS c
                 JOIN engram.evidence_objects AS o
                   ON o.tenant_id = c.tenant_id
                  AND o.site_id = c.site_id
                  AND o.evidence_id = c.evidence_id
                 WHERE c.tenant_id = $1 AND c.site_id = $2 AND c.evidence_id = $3",
                &[
                    &scope_uuid(context.tenant_id()),
                    &scope_uuid(context.site_id()),
                    &evidence_uuid,
                ],
            )
            .await
            .map_err(map_db_error)?;
        let Some(header) = header else {
            transaction.commit().await.map_err(map_db_error)?;
            return Ok(None);
        };
        let catalog = load_catalog(&transaction, evidence_id, &header).await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(Some(catalog))
    }

    async fn fingerprint(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<ContentSha256>, EvidenceCatalogError> {
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        install_context(&transaction, context).await?;
        let row = transaction
            .query_opt(
                "SELECT catalog_sha256
                 FROM engram.mcap_catalogs
                 WHERE tenant_id = $1 AND site_id = $2 AND evidence_id = $3",
                &[
                    &scope_uuid(context.tenant_id()),
                    &scope_uuid(context.site_id()),
                    &evidence_uuid(evidence_id),
                ],
            )
            .await
            .map_err(map_db_error)?;
        let fingerprint = row
            .map(|row| {
                ContentSha256::try_from_slice(&row.get::<_, Vec<u8>>(0))
                    .map_err(|_| EvidenceCatalogError::Corrupt)
            })
            .transpose()?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(fingerprint)
    }

    async fn publish(
        &mut self,
        context: &EvidenceAccessContext,
        request: &IndexMcap,
        raw: &RawMcapIndex,
        candidate: &CatalogedMcap,
    ) -> Result<bool, EvidenceCatalogError> {
        if self.read_only {
            return Err(EvidenceCatalogError::PolicyDenied);
        }
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        install_context(&transaction, context).await?;
        let tenant = scope_uuid(context.tenant_id());
        let site = scope_uuid(context.site_id());
        let evidence = evidence_uuid(request.evidence_id);
        let parent = transaction
            .query_opt(
                "SELECT kind::text, byte_size::text, sha256, privacy_class::text,
                        purpose_scope
                 FROM engram.evidence_objects
                 WHERE tenant_id = $1 AND site_id = $2 AND evidence_id = $3",
                &[&tenant, &site, &evidence],
            )
            .await
            .map_err(map_db_error)?
            .ok_or(EvidenceCatalogError::NotFound)?;
        let purpose_scope: Vec<String> = parent.get(4);
        validate_parent(&parent, raw, request.privacy)?;

        let fingerprint = catalog_fingerprint(raw);
        let locator = LocatorColumns::from_stable(&request.locator);
        let file_bytes = raw.file_bytes.to_string();
        let schema_count = raw.schemas.len().to_string();
        let channel_count = raw.channels.len().to_string();
        let message_count = raw.messages.len().to_string();
        let metadata_count = raw.metadata.len().to_string();
        let inserted = transaction
            .query_opt(
                "INSERT INTO engram.mcap_catalogs (
                    tenant_id, site_id, evidence_id, evidence_kind, file_bytes,
                    content_sha256, catalog_sha256, locator_kind, local_root_id,
                    relative_path, endpoint_origin, bucket, object_key,
                    selector_profile, schema_count, channel_count, message_count,
                    metadata_count, purpose_scope
                 ) VALUES (
                    $1, $2, $3, 'MCAP', $4::text::numeric, $5, $6, $7, $8,
                    $9, $10, $11, $12, $13, $14::text::numeric,
                    $15::text::numeric, $16::text::numeric, $17::text::numeric,
                    $18
                 ) ON CONFLICT DO NOTHING
                 RETURNING evidence_id",
                &[
                    &tenant,
                    &site,
                    &evidence,
                    &file_bytes,
                    &raw.byte_integrity_sha256.as_bytes().as_slice(),
                    &fingerprint.as_bytes().as_slice(),
                    &locator.kind,
                    &locator.local_root_id,
                    &locator.relative_path,
                    &locator.endpoint_origin,
                    &locator.bucket,
                    &locator.object_key,
                    &MCAP_SELECTOR_PROFILE,
                    &schema_count,
                    &channel_count,
                    &message_count,
                    &metadata_count,
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?
            .is_some();

        if !inserted {
            let replay = existing_matches(
                &transaction,
                tenant,
                site,
                evidence,
                candidate,
                fingerprint,
                &locator,
            )
            .await?;
            transaction.commit().await.map_err(map_db_error)?;
            return if replay {
                Ok(true)
            } else {
                Err(EvidenceCatalogError::CatalogConflict)
            };
        }

        insert_schemas(&transaction, tenant, site, evidence, &purpose_scope, raw).await?;
        insert_channels(&transaction, tenant, site, evidence, &purpose_scope, raw).await?;
        insert_messages(&transaction, tenant, site, evidence, &purpose_scope, raw).await?;
        insert_metadata(&transaction, tenant, site, evidence, &purpose_scope, raw).await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(false)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keeps exact Event binding verification and optional publication in one transaction"
    )]
    async fn bind_event_reference(
        &mut self,
        context: &EvidenceAccessContext,
        exact_event_wire: &[u8],
        reference: &CatalogEventReference,
    ) -> Result<(), EvidenceCatalogError> {
        let transaction = if self.read_only {
            self.client
                .build_transaction()
                .read_only(true)
                .start()
                .await
        } else {
            self.client.transaction().await
        }
        .map_err(map_db_error)?;
        install_context(&transaction, context).await?;
        let tenant = scope_uuid(context.tenant_id());
        let site = scope_uuid(context.site_id());
        let event = Uuid::from_bytes(reference.event_id);
        let evidence = evidence_uuid(reference.evidence_id);
        let admission = transaction
            .query_opt(
                "SELECT purpose_scope, protobuf
                 FROM engram.event_admission_records
                 WHERE tenant_id = $1 AND site_id = $2 AND event_id = $3",
                &[&tenant, &site, &event],
            )
            .await
            .map_err(map_db_error)?
            .ok_or(EvidenceCatalogError::NotFound)?;
        let purpose_scope: Vec<String> = admission.get(0);
        if admission.get::<_, Vec<u8>>(1) != exact_event_wire {
            return Err(EvidenceCatalogError::InvalidReference);
        }
        let time_start = reference.time_start_ns.map(|value| value.to_string());
        let time_end = reference
            .time_end_exclusive_ns
            .map(|value| value.to_string());
        let frame_start = reference.frame_start.map(|value| value.to_string());
        let frame_end = reference.frame_end_exclusive.map(|value| value.to_string());
        let time_mode = time_mode_name(reference.time_mode);
        let ordinal = i32::from(reference.reference_ordinal);
        // A reader requires the exact pre-existing binding. Even a no-op
        // INSERT would require write authority and could repair a missing row.
        let inserted = if self.read_only {
            false
        } else {
            transaction
                .query_opt(
                    "INSERT INTO engram.event_mcap_evidence_references (
                    tenant_id, site_id, event_id, reference_ordinal, evidence_id,
                    selector_profile, channel_or_topic, time_mode, time_start_ns,
                    time_end_exclusive_ns, frame_start, frame_end_exclusive,
                    purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5, $6, $7, $8,
                    $9::text::numeric, $10::text::numeric, $11::text::numeric,
                    $12::text::numeric, $13
                 ) ON CONFLICT DO NOTHING
                 RETURNING event_id",
                    &[
                        &tenant,
                        &site,
                        &event,
                        &ordinal,
                        &evidence,
                        &MCAP_SELECTOR_PROFILE,
                        &reference.topic,
                        &time_mode,
                        &time_start,
                        &time_end,
                        &frame_start,
                        &frame_end,
                        &purpose_scope,
                    ],
                )
                .await
                .map_err(map_db_error)?
                .is_some()
        };
        if !inserted {
            let row = transaction
                .query_one(
                    "SELECT evidence_id, selector_profile, channel_or_topic,
                            time_mode, time_start_ns::text,
                            time_end_exclusive_ns::text, frame_start::text,
                            frame_end_exclusive::text, purpose_scope
                     FROM engram.event_mcap_evidence_references
                     WHERE tenant_id = $1 AND site_id = $2 AND event_id = $3
                       AND reference_ordinal = $4",
                    &[&tenant, &site, &event, &ordinal],
                )
                .await
                .map_err(map_db_error)?;
            let exact = row.get::<_, Uuid>(0) == evidence
                && row.get::<_, String>(1) == MCAP_SELECTOR_PROFILE
                && row.get::<_, String>(2) == reference.topic
                && row.get::<_, String>(3) == time_mode
                && row.get::<_, Option<String>>(4) == time_start
                && row.get::<_, Option<String>>(5) == time_end
                && row.get::<_, Option<String>>(6) == frame_start
                && row.get::<_, Option<String>>(7) == frame_end
                && row.get::<_, Vec<String>>(8) == purpose_scope;
            if !exact {
                return Err(EvidenceCatalogError::CatalogConflict);
            }
        }
        transaction.commit().await.map_err(map_db_error)?;
        Ok(())
    }
}

const fn time_mode_name(mode: CatalogTimeMode) -> &'static str {
    match mode {
        CatalogTimeMode::All => "ALL",
        CatalogTimeMode::Point => "POINT",
        CatalogTimeMode::HalfOpen => "HALF_OPEN",
    }
}

struct LocatorColumns {
    kind: &'static str,
    local_root_id: Option<String>,
    relative_path: Option<String>,
    endpoint_origin: Option<String>,
    bucket: Option<String>,
    object_key: Option<String>,
}

impl LocatorColumns {
    fn from_stable(locator: &StableLocator) -> Self {
        match locator {
            StableLocator::Local(local) => Self {
                kind: "LOCAL",
                local_root_id: Some(local.root_id().to_owned()),
                relative_path: Some(local.relative_path().to_owned()),
                endpoint_origin: None,
                bucket: None,
                object_key: None,
            },
            StableLocator::S3Compatible(s3) => Self {
                kind: "S3_COMPATIBLE",
                local_root_id: None,
                relative_path: None,
                endpoint_origin: Some(s3.endpoint_origin().to_owned()),
                bucket: Some(s3.bucket().to_owned()),
                object_key: Some(s3.object_key().to_owned()),
            },
        }
    }
}

pub(super) async fn install_context(
    transaction: &Transaction<'_>,
    context: &EvidenceAccessContext,
) -> Result<(), EvidenceCatalogError> {
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .map_err(map_db_error)?;
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[
                &scope_uuid(context.tenant_id()).to_string(),
                &scope_uuid(context.site_id()).to_string(),
                &scope_uuid(context.actor_id()).to_string(),
                &context.purpose(),
            ],
        )
        .await
        .map_err(map_db_error)?;
    Ok(())
}

fn validate_parent(
    row: &Row,
    raw: &RawMcapIndex,
    privacy: PrivacyClass,
) -> Result<(), EvidenceCatalogError> {
    let size = row
        .get::<_, String>(1)
        .parse::<u64>()
        .map_err(|_| EvidenceCatalogError::Corrupt)?;
    let sha256: Vec<u8> = row.get(2);
    if row.get::<_, String>(0) != "MCAP"
        || size != raw.file_bytes
        || sha256.as_slice() != raw.byte_integrity_sha256.as_bytes()
        || parse_privacy(&row.get::<_, String>(3))? != privacy
    {
        return Err(EvidenceCatalogError::CatalogConflict);
    }
    Ok(())
}

async fn existing_matches(
    transaction: &Transaction<'_>,
    tenant: Uuid,
    site: Uuid,
    evidence: Uuid,
    candidate: &CatalogedMcap,
    fingerprint: ContentSha256,
    locator: &LocatorColumns,
) -> Result<bool, EvidenceCatalogError> {
    let row = transaction
        .query_one(
            "SELECT file_bytes::text, content_sha256, catalog_sha256,
                    selector_profile, locator_kind, local_root_id, relative_path,
                    endpoint_origin, bucket, object_key
             FROM engram.mcap_catalogs
             WHERE tenant_id = $1 AND site_id = $2 AND evidence_id = $3",
            &[&tenant, &site, &evidence],
        )
        .await
        .map_err(map_db_error)?;
    let file_bytes = row
        .get::<_, String>(0)
        .parse::<u64>()
        .map_err(|_| EvidenceCatalogError::Corrupt)?;
    let content: Vec<u8> = row.get(1);
    let stored_fingerprint: Vec<u8> = row.get(2);
    Ok(file_bytes == candidate.file_bytes()
        && content.as_slice() == candidate.content().as_bytes()
        && stored_fingerprint.as_slice() == fingerprint.as_bytes()
        && row.get::<_, String>(3) == MCAP_SELECTOR_PROFILE
        && row.get::<_, String>(4) == locator.kind
        && row.get::<_, Option<String>>(5) == locator.local_root_id
        && row.get::<_, Option<String>>(6) == locator.relative_path
        && row.get::<_, Option<String>>(7) == locator.endpoint_origin
        && row.get::<_, Option<String>>(8) == locator.bucket
        && row.get::<_, Option<String>>(9) == locator.object_key)
}

async fn insert_schemas(
    transaction: &Transaction<'_>,
    tenant: Uuid,
    site: Uuid,
    evidence: Uuid,
    purpose_scope: &[String],
    raw: &RawMcapIndex,
) -> Result<(), EvidenceCatalogError> {
    for schema in &raw.schemas {
        transaction
            .execute(
                "INSERT INTO engram.mcap_schemas (
                    tenant_id, site_id, evidence_id, schema_id, record_ordinal,
                    name, encoding, data_bytes, data_byte_sha256, purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5::text::numeric, $6, $7,
                    $8::text::numeric, $9, $10
                 )",
                &[
                    &tenant,
                    &site,
                    &evidence,
                    &i32::from(schema.id),
                    &schema.record_ordinal.to_string(),
                    &schema.name,
                    &schema.encoding,
                    &schema.data_bytes.to_string(),
                    &schema.data_byte_sha256.as_bytes().as_slice(),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    Ok(())
}

async fn insert_channels(
    transaction: &Transaction<'_>,
    tenant: Uuid,
    site: Uuid,
    evidence: Uuid,
    purpose_scope: &[String],
    raw: &RawMcapIndex,
) -> Result<(), EvidenceCatalogError> {
    for channel in &raw.channels {
        let schema_id = (channel.schema_id != 0).then(|| i32::from(channel.schema_id));
        let metadata =
            serde_json::to_value(&channel.metadata).map_err(|_| EvidenceCatalogError::Corrupt)?;
        transaction
            .execute(
                "INSERT INTO engram.mcap_channels (
                    tenant_id, site_id, evidence_id, channel_id, record_ordinal,
                    schema_id, topic, message_encoding, sensor_metadata,
                    purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5::text::numeric, $6, $7, $8, $9, $10
                 )",
                &[
                    &tenant,
                    &site,
                    &evidence,
                    &i32::from(channel.id),
                    &channel.record_ordinal.to_string(),
                    &schema_id,
                    &channel.topic,
                    &channel.message_encoding,
                    &metadata,
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    Ok(())
}

async fn insert_messages(
    transaction: &Transaction<'_>,
    tenant: Uuid,
    site: Uuid,
    evidence: Uuid,
    purpose_scope: &[String],
    raw: &RawMcapIndex,
) -> Result<(), EvidenceCatalogError> {
    for message in &raw.messages {
        transaction
            .execute(
                "INSERT INTO engram.mcap_messages (
                    tenant_id, site_id, evidence_id, message_ordinal,
                    record_ordinal, channel_message_ordinal, channel_id,
                    sequence, log_time_ns, publish_time_ns, data_bytes,
                    data_byte_sha256, purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4::text::numeric, $5::text::numeric,
                    $6::text::numeric, $7, $8, $9::text::numeric,
                    $10::text::numeric, $11::text::numeric, $12, $13
                 )",
                &[
                    &tenant,
                    &site,
                    &evidence,
                    &message.message_ordinal.to_string(),
                    &message.record_ordinal.to_string(),
                    &message.channel_message_ordinal.to_string(),
                    &i32::from(message.channel_id),
                    &i64::from(message.sequence),
                    &message.log_time_ns.to_string(),
                    &message.publish_time_ns.to_string(),
                    &message.data_bytes.to_string(),
                    &message.data_byte_sha256.as_bytes().as_slice(),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    Ok(())
}

async fn insert_metadata(
    transaction: &Transaction<'_>,
    tenant: Uuid,
    site: Uuid,
    evidence: Uuid,
    purpose_scope: &[String],
    raw: &RawMcapIndex,
) -> Result<(), EvidenceCatalogError> {
    for metadata in &raw.metadata {
        let fields =
            serde_json::to_value(&metadata.fields).map_err(|_| EvidenceCatalogError::Corrupt)?;
        transaction
            .execute(
                "INSERT INTO engram.mcap_metadata_records (
                    tenant_id, site_id, evidence_id, record_ordinal, name,
                    fields, purpose_scope
                 ) VALUES ($1, $2, $3, $4::text::numeric, $5, $6, $7)",
                &[
                    &tenant,
                    &site,
                    &evidence,
                    &metadata.record_ordinal.to_string(),
                    &metadata.name,
                    &fields,
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    Ok(())
}

async fn load_catalog(
    transaction: &Transaction<'_>,
    evidence_id: EvidenceId,
    header: &Row,
) -> Result<CatalogedMcap, EvidenceCatalogError> {
    let evidence = evidence_uuid(evidence_id);
    let locator = locator_from_row(header)?;
    let file_bytes = parse_u64(header, 0)?;
    let content = ContentSha256::try_from_slice(&header.get::<_, Vec<u8>>(1))
        .map_err(|_| EvidenceCatalogError::Corrupt)?;
    let privacy = parse_privacy(&header.get::<_, String>(8))?;
    let channels = transaction
        .query(
            "SELECT channel_id, topic, message_encoding, sensor_metadata
             FROM engram.mcap_channels
             WHERE evidence_id = $1
             ORDER BY channel_id",
            &[&evidence],
        )
        .await
        .map_err(map_db_error)?
        .into_iter()
        .map(|row| channel_from_row(&row))
        .collect::<Result<Vec<_>, _>>()?;
    let messages = transaction
        .query(
            "SELECT channel_id, message_ordinal::text,
                    channel_message_ordinal::text, log_time_ns::text,
                    publish_time_ns::text
             FROM engram.mcap_messages
             WHERE evidence_id = $1
             ORDER BY engram.mcap_messages.message_ordinal",
            &[&evidence],
        )
        .await
        .map_err(map_db_error)?
        .into_iter()
        .map(|row| message_from_row(&row))
        .collect::<Result<Vec<_>, _>>()?;
    CatalogedMcap::new(
        evidence_id,
        locator,
        content,
        file_bytes,
        privacy,
        channels,
        messages,
    )
    .map_err(|_| EvidenceCatalogError::Corrupt)
}

pub(super) fn locator_from_row(row: &Row) -> Result<StableLocator, EvidenceCatalogError> {
    match row.get::<_, String>(2).as_str() {
        "LOCAL" => LocalLocator::new(
            &row.get::<_, Option<String>>(3)
                .ok_or(EvidenceCatalogError::Corrupt)?,
            &row.get::<_, Option<String>>(4)
                .ok_or(EvidenceCatalogError::Corrupt)?,
        )
        .map(StableLocator::Local)
        .map_err(|_| EvidenceCatalogError::Corrupt),
        "S3_COMPATIBLE" => S3CompatibleLocator::new(
            &row.get::<_, Option<String>>(5)
                .ok_or(EvidenceCatalogError::Corrupt)?,
            &row.get::<_, Option<String>>(6)
                .ok_or(EvidenceCatalogError::Corrupt)?,
            &row.get::<_, Option<String>>(7)
                .ok_or(EvidenceCatalogError::Corrupt)?,
        )
        .map(StableLocator::S3Compatible)
        .map_err(|_| EvidenceCatalogError::Corrupt),
        _ => Err(EvidenceCatalogError::Corrupt),
    }
}

fn channel_from_row(row: &Row) -> Result<McapChannel, EvidenceCatalogError> {
    let metadata: Value = row.get(3);
    let metadata: BTreeMap<String, String> =
        serde_json::from_value(metadata).map_err(|_| EvidenceCatalogError::Corrupt)?;
    let channel_id =
        u16::try_from(row.get::<_, i32>(0)).map_err(|_| EvidenceCatalogError::Corrupt)?;
    McapChannel::new(
        ChannelId::new(channel_id),
        &row.get::<_, String>(1),
        &row.get::<_, String>(2),
        metadata,
    )
    .map_err(|_| EvidenceCatalogError::Corrupt)
}

fn message_from_row(row: &Row) -> Result<McapMessage, EvidenceCatalogError> {
    let channel_id =
        u16::try_from(row.get::<_, i32>(0)).map_err(|_| EvidenceCatalogError::Corrupt)?;
    Ok(McapMessage::new(
        channel_id,
        parse_u64(row, 1)?,
        parse_u64(row, 2)?,
        parse_u64(row, 3)?,
        parse_u64(row, 4)?,
    ))
}

fn parse_u64(row: &Row, index: usize) -> Result<u64, EvidenceCatalogError> {
    row.get::<_, String>(index)
        .parse()
        .map_err(|_| EvidenceCatalogError::Corrupt)
}

pub(super) fn parse_privacy(value: &str) -> Result<PrivacyClass, EvidenceCatalogError> {
    match value {
        "PUBLIC" => Ok(PrivacyClass::Public),
        "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
        "PERSONAL" => Ok(PrivacyClass::Personal),
        "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
        "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
        "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
        _ => Err(EvidenceCatalogError::Corrupt),
    }
}

fn evidence_uuid(evidence_id: EvidenceId) -> Uuid {
    Uuid::from_bytes(*evidence_id.as_bytes())
}

fn scope_uuid(bytes: &[u8; 16]) -> Uuid {
    Uuid::from_bytes(*bytes)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "matches Result::map_err without repetitive adapter closures"
)]
fn map_db_error(error: tokio_postgres::Error) -> EvidenceCatalogError {
    match error.code() {
        Some(
            &SqlState::CHECK_VIOLATION
            | &SqlState::FOREIGN_KEY_VIOLATION
            | &SqlState::UNIQUE_VIOLATION,
        ) => EvidenceCatalogError::CatalogConflict,
        _ => EvidenceCatalogError::StorageUnavailable,
    }
}
