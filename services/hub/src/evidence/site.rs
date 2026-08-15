//! Durable local-site composition for the MCAP evidence catalog.

use std::path::PathBuf;

use engram_core::proto::EventEnvelope;
use engram_evidence::ResolvedEvidence;
use engram_mcap_adapter::IndexLimits;
use prost::Message;
use tokio_postgres::{Client, Config, NoTls};
use uuid::Uuid;

use crate::events::local_database_config;

use super::postgres::install_context;

use super::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalog, EvidenceCatalogError, IndexMcap,
    IndexReceipt, LocalMcapSource, PostgresMcapCatalogStore, ReadCapability,
};

/// Local-only service composition backed by the durable `PostgreSQL` MCAP catalog.
pub struct LocalSiteMcapCatalog<Policy> {
    database: Config,
    context: EvidenceAccessContext,
    source: LocalMcapSource,
    policy: Policy,
}

impl<Policy> LocalSiteMcapCatalog<Policy>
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
        let database = local_database_config(database_url)
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        let source = LocalMcapSource::new(root_id, root, limits)?;
        Ok(Self {
            database,
            context,
            source,
            policy,
        })
    }

    /// Indexes one existing local MCAP object into the durable site catalog.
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
            .index_mcap(&self.context, request, &ReadCapability::CatalogLocator)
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
        let mut client = self.connect().await?;
        let exact_event_wire = self.load_exact_event_wire(&mut client, event_id).await?;
        let event = EventEnvelope::decode(exact_event_wire.as_slice())
            .map_err(|_| EvidenceCatalogError::Corrupt)?;
        if event.event_id.as_slice() != event_id.as_bytes() {
            return Err(EvidenceCatalogError::Corrupt);
        }

        let store = PostgresMcapCatalogStore::new(client);
        let mut catalog =
            EvidenceCatalog::with_policy_and_store(self.source.clone(), self.policy.clone(), store);
        catalog
            .open_event_reference(
                &self.context,
                &exact_event_wire,
                &event,
                reference_ordinal,
                &ReadCapability::CatalogLocator,
            )
            .await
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
