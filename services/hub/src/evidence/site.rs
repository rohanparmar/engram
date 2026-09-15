//! Durable site composition for the MCAP evidence catalog.

use std::path::PathBuf;

use engram_core::proto::{EventEnvelope, EvidenceKind, EvidenceObject, EvidenceReference};
use engram_evidence::ResolvedEvidence;
use engram_mcap_adapter::IndexLimits;
use prost::Message;
use tokio_postgres::{Client, Config, NoTls, Transaction};
use uuid::Uuid;

use crate::events::local_database_config;

use super::postgres::install_context;

use super::{
    CatalogEventReference, CatalogTimeMode, EvidenceAccessContext, EvidenceAccessPolicy,
    EvidenceCatalog, EvidenceCatalogError, EvidenceOperation, IndexMcap, IndexReceipt,
    LocalMcapSource, McapIndexSource, PostgresMcapCatalogStore, ReadCapability,
};

/// Source-independent site composition backed by the durable `PostgreSQL` MCAP catalog.
pub struct SiteMcapCatalog<Source, Policy> {
    database: Config,
    context: EvidenceAccessContext,
    source: Source,
    read_capability: ReadCapability,
    policy: Policy,
    read_only: bool,
}

/// Local-filesystem specialization retained for existing callers.
pub type LocalSiteMcapCatalog<Policy> = SiteMcapCatalog<LocalMcapSource, Policy>;

impl<Source, Policy> SiteMcapCatalog<Source, Policy> {
    pub(crate) fn access_context(&self) -> &EvidenceAccessContext {
        &self.context
    }

    /// Builds a site catalog from one source adapter and private read capability.
    ///
    /// # Errors
    ///
    /// Rejects an invalid or non-local database endpoint.
    pub fn with_source(
        database_url: &str,
        context: EvidenceAccessContext,
        source: Source,
        read_capability: ReadCapability,
        policy: Policy,
    ) -> Result<Self, EvidenceCatalogError> {
        let database = local_database_config(database_url)
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        Ok(Self {
            database,
            context,
            source,
            read_capability,
            policy,
            read_only: false,
        })
    }

    /// Retain existing catalog/reference rows only; never index or bind on read.
    pub(super) fn into_read_only(mut self) -> Self {
        self.read_only = true;
        self
    }
}

impl<Policy> SiteMcapCatalog<LocalMcapSource, Policy>
where
    Policy: EvidenceAccessPolicy + Clone,
{
    /// Builds a local-filesystem catalog over a local-only `PostgreSQL` endpoint.
    ///
    /// # Errors
    ///
    /// Rejects an invalid or non-local database endpoint, an invalid access
    /// context projection, or an invalid local evidence root.
    pub fn new(
        database_url: &str,
        context: EvidenceAccessContext,
        root_id: &str,
        root: impl Into<PathBuf>,
        limits: IndexLimits,
        policy: Policy,
    ) -> Result<Self, EvidenceCatalogError> {
        let source = LocalMcapSource::new(root_id, root, limits)?;
        Self::with_source(
            database_url,
            context,
            source,
            ReadCapability::CatalogLocator,
            policy,
        )
    }
}

impl<Source, Policy> SiteMcapCatalog<Source, Policy>
where
    Source: McapIndexSource + Clone,
    Policy: EvidenceAccessPolicy + Clone,
{
    /// Indexes one existing MCAP object into the durable site catalog.
    ///
    /// # Errors
    ///
    /// Returns a stable catalog, policy, source, or database failure.
    pub async fn index_mcap(
        &self,
        request: &IndexMcap,
    ) -> Result<IndexReceipt, EvidenceCatalogError> {
        if self.read_only {
            return Err(EvidenceCatalogError::PolicyDenied);
        }
        let client = self.connect().await?;
        let store = PostgresMcapCatalogStore::new(client);
        let mut catalog =
            EvidenceCatalog::with_policy_and_store(self.source.clone(), self.policy.clone(), store);
        catalog
            .index_mcap(&self.context, request, &self.read_capability)
            .await
    }

    /// Resolves one stored evidence reference from its exact admitted Event wire.
    ///
    /// # Errors
    ///
    /// Returns a stable catalog, policy, source, or database failure.
    pub async fn open_event_reference(
        &self,
        event_id: Uuid,
        reference_ordinal: usize,
    ) -> Result<ResolvedEvidence, EvidenceCatalogError> {
        self.open_event_reference_with_signed_reference(event_id, reference_ordinal)
            .await
            .map(|(resolved, _)| resolved)
    }

    pub(crate) async fn open_event_reference_with_signed_reference(
        &self,
        event_id: Uuid,
        reference_ordinal: usize,
    ) -> Result<(ResolvedEvidence, EvidenceReference), EvidenceCatalogError> {
        self.open_checked_event_reference(event_id, reference_ordinal, None, false)
            .await
    }

    pub(crate) async fn open_exact_event_reference(
        &self,
        event_id: Uuid,
        reference_ordinal: usize,
        exact_wire: &[u8],
    ) -> Result<ResolvedEvidence, EvidenceCatalogError> {
        self.open_checked_event_reference(event_id, reference_ordinal, Some(exact_wire), false)
            .await
            .map(|(resolved, _)| resolved)
    }

    pub(crate) async fn open_existing_exact_event_reference(
        &self,
        event_id: Uuid,
        reference_ordinal: usize,
        exact_wire: &[u8],
    ) -> Result<ResolvedEvidence, EvidenceCatalogError> {
        self.open_checked_event_reference(event_id, reference_ordinal, Some(exact_wire), true)
            .await
            .map(|(resolved, _)| resolved)
    }

    /// Metadata-only current check in the native caller's READ COMMITTED effects
    /// transaction. No separate snapshot, source read, durable effect or permit.
    /// The caller retains its consent lock and repeats this after receipt writes.
    pub(crate) async fn recheck_native_event_reference(
        &self,
        tx: &Transaction<'_>,
        event_id: Uuid,
        ordinal: usize,
        exact_wire: &[u8],
    ) -> Result<(), EvidenceCatalogError> {
        use EvidenceCatalogError as E;
        let event = EventEnvelope::decode(exact_wire).map_err(|_| E::InvalidReference)?;
        let reference = event
            .evidence_refs
            .get(ordinal)
            .ok_or(E::InvalidReference)?;
        let selected = CatalogEventReference::from_event(&event, ordinal, reference)?;
        if event.event_id != event_id.as_bytes()
            || event.tenant_id != self.context.tenant_id()
            || event.site_id != self.context.site_id()
        {
            return Err(E::ScopeMismatch);
        }
        let payload = event.payload.as_ref().ok_or(E::InvalidReference)?;
        if payload.type_url != engram_core::event::EVIDENCE_OBJECT_TYPE_URL {
            return Err(E::InvalidReference);
        }
        let object =
            EvidenceObject::decode(payload.value.as_slice()).map_err(|_| E::InvalidReference)?;
        if object.kind != EvidenceKind::Mcap as i32 || object.evidence_id != reference.evidence_id {
            return Err(E::InvalidReference);
        }
        let operation = EvidenceOperation::OpenEventReference;
        if !self
            .policy
            .authorize_catalog_lookup(&self.context, operation, selected.evidence_id)
        {
            return Err(E::PolicyDenied);
        }
        let tenant = Uuid::from_bytes(*self.context.tenant_id());
        let site = Uuid::from_bytes(*self.context.site_id());
        let actor = Uuid::from_bytes(*self.context.actor_id());
        let evidence = Uuid::from_bytes(*selected.evidence_id.as_bytes());
        let ordinal = i32::from(selected.reference_ordinal);
        let time_mode = match selected.time_mode {
            CatalogTimeMode::All => "ALL",
            CatalogTimeMode::Point => "POINT",
            CatalogTimeMode::HalfOpen => "HALF_OPEN",
        };
        let time_start = selected.time_start_ns.map(|v| v.to_string());
        let time_end = selected.time_end_exclusive_ns.map(|v| v.to_string());
        let frame_start = selected.frame_start.map(|v| v.to_string());
        let frame_end = selected.frame_end_exclusive.map(|v| v.to_string());
        let row = tx.query_opt(
            "SELECT c.file_bytes::text,c.content_sha256,c.locator_kind,c.local_root_id,c.relative_path,c.endpoint_origin,c.bucket,c.object_key,o.privacy_class::text,a.protobuf
             FROM engram.mcap_catalogs c
             JOIN engram.evidence_objects o USING(tenant_id,site_id,evidence_id)
             JOIN engram.event_mcap_evidence_references r USING(tenant_id,site_id,evidence_id)
             JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id)
             JOIN engram.events e USING(tenant_id,site_id,event_id)
             WHERE c.tenant_id=$1 AND c.site_id=$2 AND r.event_id=$3 AND c.evidence_id=$4 AND r.reference_ordinal=$5
               AND engram.current_tenant_id()=$1 AND engram.current_site_id()=$2 AND engram.current_actor_id()=$6
               AND current_setting('engram.purpose',true)=$7 AND current_setting('transaction_isolation')='read committed'
               AND o.kind='MCAP' AND c.content_sha256=o.sha256 AND c.file_bytes=o.byte_size
               AND r.selector_profile=$8 AND r.channel_or_topic=$9 AND r.time_mode=$10
               AND r.time_start_ns::text IS NOT DISTINCT FROM $11 AND r.time_end_exclusive_ns::text IS NOT DISTINCT FROM $12
               AND r.frame_start::text IS NOT DISTINCT FROM $13 AND r.frame_end_exclusive::text IS NOT DISTINCT FROM $14",
            &[&tenant,&site,&event_id,&evidence,&ordinal,&actor,&self.context.purpose(),&engram_evidence::MCAP_SELECTOR_PROFILE,
              &selected.topic,&time_mode,&time_start,&time_end,&frame_start,&frame_end],
        ).await.map_err(|_| E::StorageUnavailable)?.ok_or(E::NotFound)?;
        if row.get::<_, Vec<u8>>(9) != exact_wire
            || row.get::<_, Vec<u8>>(1) != object.sha256
            || row.get::<_, String>(0).parse::<u64>().ok() != Some(object.byte_size)
        {
            return Err(E::Corrupt);
        }
        let locator = super::postgres::locator_from_row(&row)?;
        let privacy = super::postgres::parse_privacy(&row.get::<_, String>(8))?;
        if !self
            .policy
            .authorize_catalog_lookup(&self.context, operation, selected.evidence_id)
            || !self
                .policy
                .authorize(&self.context, operation, selected.evidence_id, privacy)
            || !self.policy.authorize_source(
                &self.context,
                operation,
                selected.evidence_id,
                &locator,
            )
        {
            return Err(E::PolicyDenied);
        }
        Ok(())
    }

    async fn open_checked_event_reference(
        &self,
        event_id: Uuid,
        reference_ordinal: usize,
        expected_wire: Option<&[u8]>,
        require_existing: bool,
    ) -> Result<(ResolvedEvidence, EvidenceReference), EvidenceCatalogError> {
        let mut client = self.connect().await?;
        let exact_event_wire = self.load_exact_event_wire(&mut client, event_id).await?;
        if expected_wire.is_some_and(|expected| expected != exact_event_wire) {
            return Err(EvidenceCatalogError::Corrupt);
        }
        let event = EventEnvelope::decode(exact_event_wire.as_slice())
            .map_err(|_| EvidenceCatalogError::Corrupt)?;
        if event.event_id.as_slice() != event_id.as_bytes() {
            return Err(EvidenceCatalogError::Corrupt);
        }
        let signed_reference = event
            .evidence_refs
            .get(reference_ordinal)
            .cloned()
            .ok_or(EvidenceCatalogError::InvalidReference)?;

        let store = if self.read_only || require_existing {
            PostgresMcapCatalogStore::new_read_only(client)
        } else {
            PostgresMcapCatalogStore::new(client)
        };
        let mut catalog =
            EvidenceCatalog::with_policy_and_store(self.source.clone(), self.policy.clone(), store);
        let resolved = catalog
            .open_event_reference(
                &self.context,
                &exact_event_wire,
                &event,
                reference_ordinal,
                &self.read_capability,
            )
            .await?;
        Ok((resolved, signed_reference))
    }

    async fn connect(&self) -> Result<Client, EvidenceCatalogError> {
        let (client, connection) = self
            .database
            .connect(NoTls)
            .await
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(client)
    }

    async fn load_exact_event_wire(
        &self,
        client: &mut Client,
        event_id: Uuid,
    ) -> Result<Vec<u8>, EvidenceCatalogError> {
        let transaction = client
            .transaction()
            .await
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        install_context(&transaction, &self.context).await?;
        let row = transaction
            .query_opt(
                "SELECT protobuf
                 FROM engram.event_admission_records
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND event_id = $1",
                &[&event_id],
            )
            .await
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?
            .ok_or(EvidenceCatalogError::NotFound)?;
        let exact_event_wire = row.try_get(0).map_err(|_| EvidenceCatalogError::Corrupt)?;
        transaction
            .commit()
            .await
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        Ok(exact_event_wire)
    }
}
