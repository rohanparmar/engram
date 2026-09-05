//! Durable site composition for the MCAP evidence catalog.

use std::path::PathBuf;

use engram_core::proto::{EventEnvelope, EvidenceReference};
use engram_evidence::ResolvedEvidence;
use engram_mcap_adapter::IndexLimits;
use prost::Message;
use tokio_postgres::{Client, Config, NoTls};
use uuid::Uuid;

use crate::events::local_database_config;

use super::postgres::install_context;

use super::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalog, EvidenceCatalogError, IndexMcap,
    IndexReceipt, LocalMcapSource, McapIndexSource, PostgresMcapCatalogStore, ReadCapability,
};

/// Source-independent site composition backed by the durable `PostgreSQL` MCAP catalog.
pub struct SiteMcapCatalog<Source, Policy> {
    database: Config,
    context: EvidenceAccessContext,
    source: Source,
    read_capability: ReadCapability,
    policy: Policy,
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
        })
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
        self.open_checked_event_reference(event_id, reference_ordinal, None)
            .await
    }

    pub(crate) async fn open_exact_event_reference(
        &self,
        event_id: Uuid,
        reference_ordinal: usize,
        exact_wire: &[u8],
    ) -> Result<ResolvedEvidence, EvidenceCatalogError> {
        self.open_checked_event_reference(event_id, reference_ordinal, Some(exact_wire))
            .await
            .map(|(resolved, _)| resolved)
    }

    async fn open_checked_event_reference(
        &self,
        event_id: Uuid,
        reference_ordinal: usize,
        expected_wire: Option<&[u8]>,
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

        let store = PostgresMcapCatalogStore::new(client);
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
