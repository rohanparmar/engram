#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "Internal world-read owner is verified before public transport installation"
    )
)]
mod world;
pub(crate) use world::InstalledWorldReadOwner;
#[path = "inspector/native_evidence.rs"]
mod native_evidence;
#[path = "inspector/native_identity.rs"]
mod native_identity;
#[path = "inspector/native_measurements.rs"]
mod native_measurements;
#[path = "inspector/native_teaching.rs"]
mod native_teaching;
use world::{InspectorWorldRequest, WorldReadFuture};

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::extract::{OriginalUri, Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use base64::Engine as _;
use chrono::{DateTime, SecondsFormat, Utc};
use engram_core::claim::{Claim, ExactTimestamp, ScalarValue, Sha256Digest};
use engram_core::entity::Entity;
use engram_core::proto::{
    CapabilityStatus, EventEnvelope, EvidenceReference, PrivacyClass, RetentionClass,
};
use engram_core::robot_manifest::{CompatibilityKind, ManifestDomain, ValidatedRobotManifest};
use engram_core::signature::INTEGRITY_PROFILE;
use engram_core::source_admission::SOURCE_ADMISSION_PROFILE;
#[cfg(test)]
use engram_core::sync::operation_digest as sync_operation_digest;
use engram_hub::claims::{
    canonical_claim_from_row, canonical_v1_lineage_from_row, CanonicalV1LineageEntry,
    CANONICAL_CLAIM_SELECT_COLUMNS, CANONICAL_V1_LINEAGE_SELECT_COLUMNS,
};
use engram_hub::entities::{list_entities_in_scoped_transaction, EntityRegistryError};
#[cfg(test)]
use engram_hub::events::EventAppendReason;
use engram_hub::robots::{
    list_active_manifests_in_scoped_transaction, list_manifest_history_in_scoped_transaction,
    ActiveRobotManifest, RobotManifestHistory, RobotManifestHistoryVersion, RobotRegistryError,
};
use engram_hub::sync::inspector::{
    list_sync_inspector_snapshots_in_scoped_transaction,
    list_sync_runtime_observation_read_in_scoped_transaction, merge_runtime_observation_read,
    read_sync_event_errors_in_scoped_transaction, RobotSyncSnapshot, SyncArtifactAssertion,
    SyncDegradedObservation, SyncEventErrorDrilldown, SyncHeartbeatObservation,
    SyncInspectorReadError, SyncLifecycleKind, SyncQueueObservation,
    SyncRuntimeObservationSnapshot, SyncTransportProvenance,
};
#[cfg(test)]
use engram_hub::sync::inspector::{
    SyncDegradedReason, SyncDiskObservation, SyncEventErrorStatus, SyncOperationalEnvelope,
};
#[cfg(test)]
use engram_hub::sync::state::BodyKind;
use prost::Message as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_postgres::{IsolationLevel, Row, Transaction};
use uuid::{Uuid, Variant};

use crate::event_evidence::{constant_time_eq, valid_local_capability};
use crate::model_proposals::{
    decode_model_proposal, ModelProposalDecodeError, ModelProposalEnvelope, SourceEvidenceDto,
};
use crate::ownership::{OwnershipStore, OwnershipStoreError};
use crate::EventJson;

pub(crate) const MEMORY_CAPABILITY_HEADER: &str = "x-engram-memory-capability";
const CONTRACT_VERSION: &str = "engram.inspector-lineage/draft-v1";
const ENTITY_INDEX_CONTRACT_VERSION: &str = "engram.inspector-entity-index/draft-v1";
const ROBOT_INDEX_CONTRACT_VERSION: &str = "engram.inspector-robot-index/draft-v1";
const ROBOT_HISTORY_CONTRACT_VERSION: &str = "engram.inspector-robot-manifest-history/draft-v1";
const SYNC_INDEX_V1_CONTRACT_VERSION: &str = "engram.inspector-sync-index/draft-v1";
const SYNC_INDEX_V1_OBSERVATION_PROFILE: &str = "PERSISTED_HUB_FACTS_ONLY";
const SYNC_INDEX_V2_CONTRACT_VERSION: &str = "engram.inspector-sync-index/draft-v2";
const SYNC_INDEX_V2_OBSERVATION_PROFILE: &str = "PERSISTED_HUB_RUNTIME_OBSERVATIONS";
const SYNC_EVENT_ERRORS_CONTRACT_VERSION: &str = "engram.inspector-sync-event-errors/draft-v1";
const SYNC_EVENT_ERROR_RESULT_WINDOW: u64 = 64;
const SYNC_EVENT_ERROR_GROUP_LIMIT: usize = 12;
const EVENT_DETAIL_CONTRACT_VERSION: &str = "engram.inspector-event-detail/draft-v1";
const RERUN_OPEN_CONTRACT_VERSION: &str = "engram.inspector-rerun-open/draft-v1";
const ACCESS_PROFILE: &str = "engram.local-memory-inspector-capability/v1";
const RERUN_ACCESS_PROFILE: &str = "engram.local-evidence-capability/v1";
const RERUN_EVIDENCE_CAPABILITY_HEADER: &str = "x-engram-evidence-capability";
const LOCAL_ADMISSION_SCOPE: &str = "local-development-only";
const MCAP_SELECTOR_PROFILE: &str = "mcap-log-time-channel-order-half-open-v0";
const SCHEMA_ADMISSION_PROFILE_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-admission/draft-m1-001-profile.json"
));
const INTEGRITY_PROFILE_MANIFEST: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-integrity/draft-m1-002-profile.json"
));
const CAPABILITY_HASH_CONTEXT: &str = "engram.local-memory-inspector.read-capability.v1";
const MAX_RAW_QUERY_BYTES: usize = 4_096;
const MAX_CLAIMS: i64 = 256;
const MAX_LINEAGE_EDGES: i64 = 1_024;
const MAX_BELIEF_REVISIONS: i64 = 128;
const MAX_ENTITY_LINKS: i64 = 256;
const MAX_VALIDATOR_RUNS: i64 = 4_096;
const MAX_HISTORY_CLAIM_LINKS: i64 = MAX_BELIEF_REVISIONS * MAX_CLAIMS;
const MAX_HISTORY_EDGE_LINKS: i64 = MAX_BELIEF_REVISIONS * MAX_LINEAGE_EDGES;

type ReadFuture<'a> = Pin<
    Box<dyn Future<Output = Result<Option<InspectorEnvelope>, InspectorReadError>> + Send + 'a>,
>;
type EventReadFuture<'a> = Pin<
    Box<dyn Future<Output = Result<Option<EventDetailEnvelope>, InspectorReadError>> + Send + 'a>,
>;
type EntityListFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Vec<EntityIndexEntry>, InspectorReadError>> + Send + 'a>>;
type RobotListFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Vec<RobotIndexEntry>, InspectorReadError>> + Send + 'a>>;
type RobotHistoryFuture<'a> = Pin<
    Box<dyn Future<Output = Result<Option<RobotManifestHistory>, InspectorReadError>> + Send + 'a>,
>;
type SyncListFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Vec<SyncRobotIndexEntry>, InspectorReadError>> + Send + 'a>>;
type SyncEventErrorsFuture<'a> = Pin<
    Box<
        dyn Future<Output = Result<Option<SyncEventErrorEnvelope>, InspectorReadError>> + Send + 'a,
    >,
>;
pub(crate) type RerunOpenFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(), RerunOpenError>> + Send + 'a>>;
type RerunCapabilityAuthorizer = Arc<dyn Fn(&str) -> bool + Send + Sync>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SyncIndexProjection {
    HubFacts,
    RuntimeObservations,
}

pub(crate) struct RerunOpenRequest {
    pub(crate) exact_event_wire: Arc<[u8]>,
    pub(crate) reference_ordinal: u8,
}

/// Opens only an exact Event and signed Evidence ordinal resolved by the adapter.
///
/// Implementations must authorize the independent raw-Evidence capability in
/// constant time, derive an opaque least-privilege local projection from this
/// coordinate, launch an ephemeral loopback Rerun viewer, and return no locator
/// or capability material.
pub(crate) trait RerunOpener: Send + Sync {
    fn authorize_capability(&self, capability: &str) -> bool;
    fn open(&self, request: RerunOpenRequest) -> RerunOpenFuture<'_>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RerunOpenError {
    Missing,
    Unavailable,
    InvalidStoredState,
    ResourceLimit,
    ContentChanged,
}

pub(crate) trait InspectorData: Send + Sync {
    fn read_native_teaching(
        &self,
        _import: Uuid,
        _assertion: Uuid,
    ) -> world::NativeTeachingReadFuture<'_> {
        Box::pin(async { Err(world::InspectorWorldError::OwnerUnavailable) })
    }
    fn read_native_evidence(
        &self,
        _selection: engram_hub::homewalk::admission::NativeEvidenceSelection,
    ) -> world::NativeEvidenceReadFuture<'_> {
        Box::pin(async { Err(world::InspectorWorldError::OwnerUnavailable) })
    }
    fn read_native_measurements(&self, _import: Uuid) -> world::NativeMeasurementReadFuture<'_> {
        Box::pin(async { Err(world::InspectorWorldError::OwnerUnavailable) })
    }
    fn read_native_identity(&self, _import: Uuid) -> world::NativeIdentityReadFuture<'_> {
        Box::pin(async { Err(world::InspectorWorldError::OwnerUnavailable) })
    }

    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "Public world-read transport installation remains a separate acceptance step"
        )
    )]
    fn read_world(&self, request: InspectorWorldRequest) -> WorldReadFuture<'_>;
    fn read(&self, request: InspectorRequest) -> ReadFuture<'_>;
    fn read_event(&self, event_id: Uuid) -> EventReadFuture<'_>;
    fn list_entities(&self) -> EntityListFuture<'_>;
    fn list_robots(&self) -> RobotListFuture<'_>;
    fn get_robot_manifest_history(&self, robot_id: Uuid) -> RobotHistoryFuture<'_>;
    fn list_sync(&self, projection: SyncIndexProjection) -> SyncListFuture<'_>;
    fn get_sync_event_errors(
        &self,
        robot_id: Uuid,
        robot_boot_id: Uuid,
    ) -> SyncEventErrorsFuture<'_>;
}

#[derive(Clone)]
pub(crate) struct PostgresInspectorData {
    ownership: Arc<OwnershipStore>,
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "World-read installation remains explicit until public transport is connected"
        )
    )]
    world: Option<world::WorldReadInstallation>,
}

impl PostgresInspectorData {
    #[must_use]
    pub(crate) const fn new(ownership: Arc<OwnershipStore>) -> Self {
        Self {
            ownership,
            world: None,
        }
    }

    async fn read_inner(
        &self,
        request: InspectorRequest,
    ) -> Result<Option<InspectorEnvelope>, InspectorReadError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let envelope = read_scoped(&transaction, &request).await?;
        transaction
            .commit()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        Ok(envelope.map(|value| value.for_request(request)))
    }

    async fn read_event_inner(
        &self,
        event_id: Uuid,
    ) -> Result<Option<EventDetailEnvelope>, InspectorReadError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let envelope = read_event_scoped(&transaction, event_id).await?;
        transaction
            .commit()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        Ok(envelope)
    }

    async fn list_entities_inner(&self) -> Result<Vec<EntityIndexEntry>, InspectorReadError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let entities = list_entities_in_scoped_transaction(&transaction)
            .await
            .map_err(map_entity_registry_error)?;
        transaction
            .commit()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        entities.iter().map(entity_index_entry).collect()
    }

    async fn list_robots_inner(&self) -> Result<Vec<RobotIndexEntry>, InspectorReadError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let robots = list_active_manifests_in_scoped_transaction(&transaction)
            .await
            .map_err(map_robot_registry_error)?;
        transaction
            .commit()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        robots.iter().map(robot_index_entry).collect()
    }

    async fn get_robot_manifest_history_inner(
        &self,
        robot_id: Uuid,
    ) -> Result<Option<RobotManifestHistory>, InspectorReadError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let history = list_manifest_history_in_scoped_transaction(&transaction, robot_id)
            .await
            .map_err(map_robot_registry_error)?;
        transaction
            .commit()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        Ok(history)
    }

    async fn list_sync_inner(
        &self,
        projection: SyncIndexProjection,
    ) -> Result<Vec<SyncRobotIndexEntry>, InspectorReadError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let mut robots = list_sync_inspector_snapshots_in_scoped_transaction(&transaction)
            .await
            .map_err(map_sync_index_error)?;
        if projection == SyncIndexProjection::RuntimeObservations {
            let runtime_observation_read =
                list_sync_runtime_observation_read_in_scoped_transaction(&transaction)
                    .await
                    .map_err(map_sync_index_error)?;
            merge_runtime_observation_read(&mut robots, runtime_observation_read)
                .map_err(map_sync_index_error)?;
        }
        transaction
            .commit()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        robots.iter().map(sync_index_entry).collect()
    }

    async fn get_sync_event_errors_inner(
        &self,
        robot_id: Uuid,
        robot_boot_id: Uuid,
    ) -> Result<Option<SyncEventErrorEnvelope>, InspectorReadError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let drilldown =
            read_sync_event_errors_in_scoped_transaction(&transaction, robot_id, robot_boot_id)
                .await
                .map_err(map_sync_event_errors_error)?;
        transaction
            .commit()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        drilldown
            .map(|value| sync_event_errors_envelope(&value))
            .transpose()
    }
}

impl InspectorData for PostgresInspectorData {
    fn read_native_evidence(
        &self,
        selection: engram_hub::homewalk::admission::NativeEvidenceSelection,
    ) -> world::NativeEvidenceReadFuture<'_> {
        Box::pin(self.read_native_evidence_inner(selection))
    }
    fn read_native_measurements(&self, import: Uuid) -> world::NativeMeasurementReadFuture<'_> {
        Box::pin(self.read_native_measurements_inner(import))
    }
    fn read_native_identity(&self, import: Uuid) -> world::NativeIdentityReadFuture<'_> {
        Box::pin(self.read_native_identity_inner(import))
    }
    fn read_native_teaching(
        &self,
        import: Uuid,
        assertion: Uuid,
    ) -> world::NativeTeachingReadFuture<'_> {
        Box::pin(self.read_native_teaching_inner(import, assertion))
    }

    fn read_world(&self, request: InspectorWorldRequest) -> WorldReadFuture<'_> {
        Box::pin(self.read_world_inner(request))
    }
    fn read(&self, request: InspectorRequest) -> ReadFuture<'_> {
        Box::pin(async move { self.read_inner(request).await })
    }

    fn read_event(&self, event_id: Uuid) -> EventReadFuture<'_> {
        Box::pin(async move { self.read_event_inner(event_id).await })
    }

    fn list_entities(&self) -> EntityListFuture<'_> {
        Box::pin(async move { self.list_entities_inner().await })
    }

    fn list_robots(&self) -> RobotListFuture<'_> {
        Box::pin(async move { self.list_robots_inner().await })
    }

    fn get_robot_manifest_history(&self, robot_id: Uuid) -> RobotHistoryFuture<'_> {
        Box::pin(async move { self.get_robot_manifest_history_inner(robot_id).await })
    }

    fn list_sync(&self, projection: SyncIndexProjection) -> SyncListFuture<'_> {
        Box::pin(async move { self.list_sync_inner(projection).await })
    }

    fn get_sync_event_errors(
        &self,
        robot_id: Uuid,
        robot_boot_id: Uuid,
    ) -> SyncEventErrorsFuture<'_> {
        Box::pin(async move {
            self.get_sync_event_errors_inner(robot_id, robot_boot_id)
                .await
        })
    }
}

#[derive(Clone)]
pub(crate) struct InspectorHttpState {
    data: Option<Arc<dyn InspectorData>>,
    capability_hash: Option<[u8; 32]>,
    native_evidence_hash: Option<[u8; 32]>,
    rerun_opener: Option<Arc<dyn RerunOpener>>,
    rerun_authorizer: Option<RerunCapabilityAuthorizer>,
}

impl InspectorHttpState {
    pub(crate) fn disabled() -> Self {
        Self {
            data: None,
            capability_hash: None,
            native_evidence_hash: None,
            rerun_opener: None,
            rerun_authorizer: None,
        }
    }

    pub(crate) fn enabled(
        capability: &str,
        data: Arc<dyn InspectorData>,
    ) -> Result<Self, &'static str> {
        if !valid_local_capability(capability) {
            return Err("memory Inspector capability must be 32 to 256 printable ASCII bytes");
        }
        Ok(Self {
            data: Some(data),
            capability_hash: Some(blake3::derive_key(
                CAPABILITY_HASH_CONTEXT,
                capability.as_bytes(),
            )),
            native_evidence_hash: None,
            rerun_opener: None,
            rerun_authorizer: None,
        })
    }

    pub(crate) fn with_native_evidence_capability(
        mut self,
        capability: &str,
    ) -> Result<Self, &'static str> {
        if !valid_local_capability(capability) {
            return Err("native evidence capability must be 32 to 256 printable ASCII bytes");
        }
        self.native_evidence_hash = Some(blake3::derive_key(
            native_evidence::HASH_CONTEXT,
            capability.as_bytes(),
        ));
        Ok(self)
    }

    #[must_use]
    pub(crate) fn with_rerun_opener(mut self, opener: Arc<dyn RerunOpener>) -> Self {
        self.rerun_opener = Some(opener);
        self
    }

    #[must_use]
    pub(crate) fn with_rerun_authorizer(mut self, authorizer: RerunCapabilityAuthorizer) -> Self {
        self.rerun_authorizer = Some(authorizer);
        self
    }

    #[must_use]
    pub(crate) const fn is_enabled(&self) -> bool {
        self.data.is_some() && self.capability_hash.is_some()
    }

    fn authorize(&self, capability: &str) -> bool {
        valid_local_capability(capability)
            && self.capability_hash.is_some_and(|expected| {
                constant_time_eq(
                    &blake3::derive_key(CAPABILITY_HASH_CONTEXT, capability.as_bytes()),
                    &expected,
                )
            })
    }
}

pub(crate) fn router(state: InspectorHttpState) -> Router {
    Router::new()
        .route(
            "/v1/homewalk/imports/{id}/human-teachings/{assertion_event_id}",
            get(native_teaching::get),
        )
        .route(
            "/v1/homewalk/imports/{id}/evidence/{event_id}/{reference_ordinal}",
            get(native_evidence::get),
        )
        .route(
            "/v1/homewalk/imports/{id}/measurements",
            get(native_measurements::get),
        )
        .route(
            "/v1/homewalk/imports/{id}/identity",
            get(native_identity::get),
        )
        .route("/v1/sync", get(list_sync_v1))
        .route("/v2/sync", get(list_sync_v2))
        .route(
            "/v1/sync/{robot_id}/boots/{robot_boot_id}/event-errors",
            get(get_sync_event_errors),
        )
        .route("/v1/robots", get(list_robots))
        .route(
            "/v1/robots/{robot_id}/manifest-history",
            get(get_robot_manifest_history),
        )
        .route("/v1/entities", get(list_entities))
        .route("/v1/entities/{id}", get(get_entity))
        .route("/v1/claims/{id}", get(get_claim))
        .route("/v1/beliefs/{id}", get(get_belief))
        .route("/v1/model-proposals/{event_id}", get(get_model_proposal))
        .route("/v1/events/{event_id}", get(get_event))
        .with_state(state)
}

async fn list_sync_v1(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    request: axum::extract::Request,
) -> Result<Json<SyncIndexEnvelope>, InspectorHttpError> {
    let entries = load_sync_entries(
        &state,
        &headers,
        &uri,
        request,
        SyncIndexProjection::HubFacts,
    )
    .await?;
    Ok(Json(SyncIndexEnvelope {
        contract_version: SYNC_INDEX_V1_CONTRACT_VERSION,
        authority_evaluated: false,
        access_profile: ACCESS_PROFILE,
        observation_profile: SYNC_INDEX_V1_OBSERVATION_PROFILE,
        receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
        connectivity_status_available: false,
        edge_runtime_status_available: false,
        controls_available: false,
        robots: entries.iter().map(sync_index_v1_entry).collect(),
    }))
}

async fn list_sync_v2(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    request: axum::extract::Request,
) -> Result<Json<SyncIndexV2Envelope>, InspectorHttpError> {
    let robots = load_sync_entries(
        &state,
        &headers,
        &uri,
        request,
        SyncIndexProjection::RuntimeObservations,
    )
    .await?;
    Ok(Json(SyncIndexV2Envelope {
        contract_version: SYNC_INDEX_V2_CONTRACT_VERSION,
        authority_evaluated: false,
        access_profile: ACCESS_PROFILE,
        observation_profile: SYNC_INDEX_V2_OBSERVATION_PROFILE,
        receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
        connectivity_status_available: true,
        edge_runtime_status_available: true,
        controls_available: false,
        robots,
    }))
}

async fn load_sync_entries(
    state: &InspectorHttpState,
    headers: &HeaderMap,
    uri: &Uri,
    request: axum::extract::Request,
    projection: SyncIndexProjection,
) -> Result<Vec<SyncRobotIndexEntry>, InspectorHttpError> {
    let capability = one_capability(headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    if !to_bytes(request.into_body(), 1)
        .await
        .map_err(|_| InspectorHttpError::invalid())?
        .is_empty()
    {
        return Err(InspectorHttpError::invalid());
    }
    if uri.query().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    let data = state
        .data
        .as_ref()
        .ok_or_else(InspectorHttpError::not_configured)?;
    data.list_sync(projection)
        .await
        .map_err(InspectorHttpError::from_read)
}

async fn get_sync_event_errors(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    request: axum::extract::Request,
) -> Result<Json<SyncEventErrorEnvelope>, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    if uri.query().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    let (robot_id, robot_boot_id) = parse_sync_event_errors_path(uri.path())?;
    if !to_bytes(request.into_body(), 1)
        .await
        .map_err(|_| InspectorHttpError::invalid())?
        .is_empty()
    {
        return Err(InspectorHttpError::invalid());
    }
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    data.get_sync_event_errors(robot_id, robot_boot_id)
        .await
        .map_err(InspectorHttpError::from_read)?
        .map(Json)
        .ok_or_else(InspectorHttpError::not_found)
}

async fn list_robots(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<RobotIndexEnvelope>, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    if uri.query().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    let robots = data
        .list_robots()
        .await
        .map_err(InspectorHttpError::from_read)?;
    Ok(Json(RobotIndexEnvelope {
        contract_version: ROBOT_INDEX_CONTRACT_VERSION,
        authority_evaluated: false,
        runtime_capability_evaluated: false,
        connectivity_status_available: false,
        access_profile: ACCESS_PROFILE,
        declaration_profile: "RETAINED_MANIFEST_DECLARATIONS",
        projection_profile: "BOUNDED_SAFE_MANIFEST_PROJECTION",
        projection_omissions: manifest_projection_omissions(),
        integrity_profile: "UNVERIFIED_DRAFT",
        robots,
    }))
}

async fn get_robot_manifest_history(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<RobotManifestHistoryEnvelope>, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    if uri.query().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    let robot_id = parse_robot_manifest_history_path(uri.path())?;
    let history = data
        .get_robot_manifest_history(robot_id)
        .await
        .map_err(InspectorHttpError::from_read)?
        .ok_or_else(InspectorHttpError::not_found)?;
    Ok(Json(
        robot_manifest_history_envelope(&history).map_err(InspectorHttpError::from_read)?,
    ))
}

pub(crate) async fn open_event_in_rerun_response(
    state: InspectorHttpState,
    headers: HeaderMap,
    uri: axum::http::Uri,
    body: Body,
) -> Response {
    match open_event_in_rerun_inner(state, headers, uri, body).await {
        Ok(receipt) => receipt.into_response(),
        Err(error) => error.into_response(),
    }
}

async fn list_entities(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<EntityIndexEnvelope>, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    if uri.query().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    let entities = data
        .list_entities()
        .await
        .map_err(InspectorHttpError::from_read)?;
    Ok(Json(EntityIndexEnvelope {
        contract_version: ENTITY_INDEX_CONTRACT_VERSION,
        authority_evaluated: false,
        access_profile: ACCESS_PROFILE,
        entities,
    }))
}

async fn get_event(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<EventDetailEnvelope>, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    let rerun_available = state.rerun_opener.is_some();
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    if uri.query().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    let event_id = parse_exact_uuid_path(uri.path(), "/v1/events/")?;
    let mut event = data
        .read_event(event_id)
        .await
        .map_err(InspectorHttpError::from_read)?
        .ok_or_else(InspectorHttpError::not_found)?;
    event.rerun_available = rerun_available;
    Ok(Json(event))
}

async fn get_model_proposal(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<ModelProposalEnvelope>, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    let rerun_available = state.rerun_opener.is_some();
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    if uri.query().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    let event_id = parse_exact_uuid_path(uri.path(), "/v1/model-proposals/")?;
    let model_event = data
        .read_event(event_id)
        .await
        .map_err(InspectorHttpError::from_read)?
        .ok_or_else(InspectorHttpError::not_found)?;
    let decoded = match decode_model_proposal(model_event.exact_event_wire.as_ref()) {
        Ok(decoded) => decoded,
        Err(ModelProposalDecodeError::NotModelProposal) => {
            return Err(InspectorHttpError::not_found());
        }
        Err(ModelProposalDecodeError::InvalidStoredState) => {
            return Err(InspectorHttpError::from_read(
                InspectorReadError::InvalidStoredState,
            ));
        }
    };
    let source_event_id = decoded.source_event_id();
    let reference_ordinal = decoded.evidence_reference_ordinal();
    let source_event = data
        .read_event(source_event_id)
        .await
        .map_err(InspectorHttpError::from_read)?
        .ok_or_else(|| InspectorHttpError::from_read(InspectorReadError::InvalidStoredState))?;
    let reference = source_event
        .event
        .evidence_refs
        .get(usize::from(reference_ordinal))
        .filter(|reference| reference.reference_ordinal == reference_ordinal)
        .ok_or_else(|| InspectorHttpError::from_read(InspectorReadError::InvalidStoredState))?;
    let evidence = SourceEvidenceDto::from_stored(
        source_event_id,
        reference_ordinal,
        reference.evidence_id.clone(),
        reference.start_time_ns.clone(),
        reference.end_time_ns.clone(),
        reference.frame_start.clone(),
        reference.frame_end.clone(),
        reference.coordinate_frame.clone(),
        reference.channel_or_topic.clone(),
        reference.transcript_span.clone(),
        reference.exact_mcap_available,
        rerun_available,
    )
    .map_err(|_| InspectorHttpError::from_read(InspectorReadError::InvalidStoredState))?;
    Ok(Json(decoded.into_envelope(ACCESS_PROFILE, evidence)))
}

#[cfg(test)]
async fn open_event_in_rerun(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    request: axum::extract::Request,
) -> Result<Json<RerunOpenReceipt>, InspectorHttpError> {
    open_event_in_rerun_inner(state, headers, uri, request.into_body()).await
}

async fn open_event_in_rerun_inner(
    state: InspectorHttpState,
    headers: HeaderMap,
    uri: axum::http::Uri,
    body: Body,
) -> Result<Json<RerunOpenReceipt>, InspectorHttpError> {
    let capability = one_header_capability(&headers, RERUN_EVIDENCE_CAPABILITY_HEADER)
        .map_err(|_| InspectorHttpError::evidence_access_denied())?;
    let authorized = state
        .rerun_opener
        .as_ref()
        .is_some_and(|opener| opener.authorize_capability(capability))
        || state
            .rerun_authorizer
            .as_ref()
            .is_some_and(|authorizer| authorizer(capability));
    if !authorized {
        return Err(InspectorHttpError::evidence_access_denied());
    }
    let opener = state
        .rerun_opener
        .ok_or_else(InspectorHttpError::rerun_not_configured)?;
    if !to_bytes(body, 1)
        .await
        .map_err(|_| InspectorHttpError::invalid())?
        .is_empty()
    {
        return Err(InspectorHttpError::invalid());
    }
    if uri.query().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    let (event_id, reference_ordinal) = parse_rerun_open_path(uri.path())?;
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    let event = data
        .read_event(event_id)
        .await
        .map_err(InspectorHttpError::from_read)?
        .ok_or_else(InspectorHttpError::not_found)?;
    if !event
        .event
        .evidence_refs
        .get(usize::from(reference_ordinal))
        .is_some_and(|reference| {
            reference.reference_ordinal == reference_ordinal && reference.exact_mcap_available
        })
    {
        return Err(InspectorHttpError::not_found());
    }
    opener
        .open(RerunOpenRequest {
            exact_event_wire: Arc::clone(&event.exact_event_wire),
            reference_ordinal,
        })
        .await
        .map_err(InspectorHttpError::from_rerun)?;
    Ok(Json(RerunOpenReceipt {
        contract_version: RERUN_OPEN_CONTRACT_VERSION,
        authority_evaluated: false,
        access_profile: RERUN_ACCESS_PROFILE,
        status: "LAUNCHED",
        viewer_profile: "engram.rerun-native-loopback-ephemeral/v1",
        evidence_profile: "EXACT_SIGNED_MCAP_RAW_ONLY",
        semantic_media_decoded: false,
    }))
}

async fn get_entity(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<InspectorEnvelope>, InspectorHttpError> {
    get_resource(state, headers, uri, FocusKind::Entity).await
}

async fn get_claim(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<InspectorEnvelope>, InspectorHttpError> {
    get_resource(state, headers, uri, FocusKind::Claim).await
}

async fn get_belief(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<InspectorEnvelope>, InspectorHttpError> {
    get_resource(state, headers, uri, FocusKind::Belief).await
}

async fn get_resource(
    state: InspectorHttpState,
    headers: HeaderMap,
    uri: axum::http::Uri,
    kind: FocusKind,
) -> Result<Json<InspectorEnvelope>, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    if uri
        .query()
        .is_some_and(|query| query.len() > MAX_RAW_QUERY_BYTES)
    {
        return Err(InspectorHttpError::invalid());
    }
    let id = parse_path_id(uri.path(), kind)?;
    let Query(query) = Query::<InspectorQueryInput>::try_from_uri(&uri)
        .map_err(|_| InspectorHttpError::invalid())?;
    let request = InspectorRequest {
        focus: Focus { kind, id },
        query: InspectorQuery {
            world_at: query
                .world_at
                .as_deref()
                .map(parse_exact_time)
                .transpose()?,
            recorded_as_of: query
                .recorded_as_of
                .as_deref()
                .map(parse_exact_time)
                .transpose()?,
        },
    };
    data.read(request)
        .await
        .map_err(InspectorHttpError::from_read)?
        .map(Json)
        .ok_or_else(InspectorHttpError::not_found)
}

fn one_capability(headers: &HeaderMap) -> Result<&str, InspectorHttpError> {
    one_header_capability(headers, MEMORY_CAPABILITY_HEADER)
}

fn one_header_capability<'a>(
    headers: &'a HeaderMap,
    name: &str,
) -> Result<&'a str, InspectorHttpError> {
    let mut values = headers.get_all(name).iter();
    let capability = values
        .next()
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty() && !value.contains('\0'))
        .ok_or_else(InspectorHttpError::access_denied)?;
    if values.next().is_some() {
        return Err(InspectorHttpError::access_denied());
    }
    Ok(capability)
}

fn parse_path_id(path: &str, kind: FocusKind) -> Result<Uuid, InspectorHttpError> {
    let prefix = match kind {
        FocusKind::Entity => "/v1/entities/",
        FocusKind::Claim => "/v1/claims/",
        FocusKind::Belief => "/v1/beliefs/",
    };
    parse_exact_uuid_path(path, prefix)
}

fn parse_exact_uuid_path(path: &str, prefix: &str) -> Result<Uuid, InspectorHttpError> {
    let value = path
        .strip_prefix(prefix)
        .filter(|value| !value.is_empty() && !value.contains('/'))
        .ok_or_else(InspectorHttpError::invalid)?;
    parse_exact_uuid_value(value)
}

fn parse_exact_uuid_value(value: &str) -> Result<Uuid, InspectorHttpError> {
    let id = Uuid::parse_str(value).map_err(|_| InspectorHttpError::invalid())?;
    if id.get_version_num() != 7
        || id.get_variant() != Variant::RFC4122
        || id.hyphenated().to_string() != value
    {
        return Err(InspectorHttpError::invalid());
    }
    Ok(id)
}

fn parse_robot_manifest_history_path(path: &str) -> Result<Uuid, InspectorHttpError> {
    let robot_id = path
        .strip_prefix("/v1/robots/")
        .and_then(|value| value.strip_suffix("/manifest-history"))
        .filter(|value| !value.is_empty() && !value.contains('/'))
        .ok_or_else(InspectorHttpError::invalid)?;
    parse_exact_uuid_path(format!("/v1/robots/{robot_id}").as_str(), "/v1/robots/")
}

fn parse_sync_event_errors_path(path: &str) -> Result<(Uuid, Uuid), InspectorHttpError> {
    let remainder = path
        .strip_prefix("/v1/sync/")
        .and_then(|value| value.strip_suffix("/event-errors"))
        .filter(|value| !value.is_empty() && !value.contains("//"))
        .ok_or_else(InspectorHttpError::invalid)?;
    let (robot_id, boot) = remainder
        .split_once("/boots/")
        .filter(|(robot, boot)| !robot.is_empty() && !boot.is_empty() && !boot.contains('/'))
        .ok_or_else(InspectorHttpError::invalid)?;
    let robot_id = parse_exact_uuid_path(format!("/v1/sync/{robot_id}").as_str(), "/v1/sync/")?;
    let robot_boot_id = parse_exact_uuid_value(boot)?;
    Ok((robot_id, robot_boot_id))
}

fn parse_rerun_open_path(path: &str) -> Result<(Uuid, u8), InspectorHttpError> {
    let target = path
        .strip_prefix("/v1/events/")
        .and_then(|value| value.split_once("/evidence/"))
        .ok_or_else(InspectorHttpError::invalid)?;
    let event_id =
        parse_exact_uuid_path(format!("/v1/events/{}", target.0).as_str(), "/v1/events/")?;
    let ordinal = target
        .1
        .strip_suffix(":open-rerun")
        .filter(|value| {
            !value.is_empty()
                && !value.contains('/')
                && (value.len() == 1 || !value.starts_with('0'))
        })
        .ok_or_else(InspectorHttpError::invalid)?
        .parse::<u8>()
        .map_err(|_| InspectorHttpError::invalid())?;
    Ok((event_id, ordinal))
}

fn parse_exact_time(value: &str) -> Result<ExactTime, InspectorHttpError> {
    let parsed = DateTime::parse_from_rfc3339(value)
        .map_err(|_| InspectorHttpError::invalid())?
        .with_timezone(&Utc);
    engram_core::claim::ExactTimestamp::new(parsed.timestamp(), parsed.timestamp_subsec_nanos())
        .map_err(|_| InspectorHttpError::invalid())?;
    Ok(ExactTime {
        seconds: parsed.timestamp().to_string(),
        nanos: parsed.timestamp_subsec_nanos(),
        rfc3339: parsed.to_rfc3339_opts(SecondsFormat::Nanos, true),
    })
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum FocusKind {
    Entity,
    Claim,
    Belief,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Focus {
    kind: FocusKind,
    id: Uuid,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExactTime {
    seconds: String,
    nanos: u32,
    rfc3339: String,
}

impl ExactTime {
    fn parts(&self) -> Result<(i64, i32), InspectorReadError> {
        let seconds = self
            .seconds
            .parse()
            .map_err(|_| InspectorReadError::InvalidStoredState)?;
        let nanos =
            i32::try_from(self.nanos).map_err(|_| InspectorReadError::InvalidStoredState)?;
        Ok((seconds, nanos))
    }

    fn from_parts(seconds: i64, nanos: i32) -> Result<Self, InspectorReadError> {
        let nanos = u32::try_from(nanos).map_err(|_| InspectorReadError::InvalidStoredState)?;
        ExactTimestamp::new(seconds, nanos).map_err(|_| InspectorReadError::InvalidStoredState)?;
        let time = DateTime::<Utc>::from_timestamp(seconds, nanos)
            .ok_or(InspectorReadError::InvalidStoredState)?;
        Ok(Self {
            seconds: seconds.to_string(),
            nanos,
            rfc3339: time.to_rfc3339_opts(SecondsFormat::Nanos, true),
        })
    }

    fn from_database(value: DateTime<Utc>) -> Result<Self, InspectorReadError> {
        Self::from_parts(
            value.timestamp(),
            i32::try_from(value.timestamp_subsec_nanos())
                .map_err(|_| InspectorReadError::InvalidStoredState)?,
        )
    }

    fn database_projection(&self) -> Result<DateTime<Utc>, InspectorReadError> {
        let (seconds, nanos) = self.parts()?;
        let time = DateTime::<Utc>::from_timestamp(
            seconds,
            u32::try_from(nanos).map_err(|_| InspectorReadError::InvalidStoredState)?,
        )
        .ok_or(InspectorReadError::InvalidStoredState)?;
        if self.rfc3339 != time.to_rfc3339_opts(SecondsFormat::Nanos, true) {
            return Err(InspectorReadError::InvalidStoredState);
        }
        Ok(time)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InspectorQuery {
    world_at: Option<ExactTime>,
    recorded_as_of: Option<ExactTime>,
}

#[derive(Clone, Debug)]
pub(crate) struct InspectorRequest {
    focus: Focus,
    query: InspectorQuery,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectorQueryInput {
    world_at: Option<String>,
    recorded_as_of: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InspectorEnvelope {
    contract_version: String,
    authority_evaluated: bool,
    access_profile: String,
    record_time_basis: String,
    focus: Focus,
    query: InspectorQuery,
    entity: EntityDto,
    claims: Vec<ClaimDto>,
    belief: Option<BeliefDto>,
    belief_history: Vec<BeliefHistoryDto>,
    conflicts: Vec<ConflictDto>,
    corrections: Vec<CorrectionDto>,
}

#[derive(Clone, Serialize)]
pub(crate) struct EventDetailEnvelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    rerun_available: bool,
    event: EventJson,
    #[serde(skip)]
    exact_event_wire: Arc<[u8]>,
}

#[derive(Serialize)]
pub(crate) struct RerunOpenReceipt {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    status: &'static str,
    viewer_profile: &'static str,
    evidence_profile: &'static str,
    semantic_media_decoded: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EntityIndexEnvelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    entities: Vec<EntityIndexEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EntityIndexEntry {
    entity_id: Uuid,
    entity_type: String,
    status: String,
    merge_target_entity_id: Option<Uuid>,
    privacy_scope: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RobotIndexEnvelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    runtime_capability_evaluated: bool,
    connectivity_status_available: bool,
    access_profile: &'static str,
    declaration_profile: &'static str,
    projection_profile: &'static str,
    projection_omissions: Vec<&'static str>,
    integrity_profile: &'static str,
    robots: Vec<RobotIndexEntry>,
}

#[derive(Clone, Debug, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the response makes each unavailable authority and evidence source explicit"
)]
pub(crate) struct RobotManifestHistoryEnvelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    activation_approval_evaluated: bool,
    runtime_capability_evaluated: bool,
    connectivity_status_available: bool,
    access_profile: &'static str,
    declaration_profile: &'static str,
    projection_profile: &'static str,
    projection_omissions: Vec<&'static str>,
    integrity_profile: &'static str,
    scope_interpretation: &'static str,
    diff_basis: &'static str,
    diff_recorded_at_activation: bool,
    robot_id: Uuid,
    active_manifest_version_at_read: String,
    active_activation_generation_at_read: String,
    versions: Vec<RobotManifestHistoryDto>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RobotManifestHistoryDto {
    manifest_version: String,
    activation_generation: Option<String>,
    active_at_read: bool,
    registered_at: ExactTime,
    activated_at: Option<ExactTime>,
    change_from_previous_activation: Option<RobotCompatibilityDiffDto>,
    #[serde(flatten)]
    manifest: RobotManifestProjectionDto,
}

#[derive(Clone, Debug, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the Core compatibility contract exposes independent handling signals"
)]
struct RobotCompatibilityDiffDto {
    previous_manifest_version: String,
    compatibility_kind: &'static str,
    changed_domains: Vec<&'static str>,
    invalidates_bindings: bool,
    invalidates_compiled_memory: bool,
    requires_immediate_activation: bool,
    may_require_operator_approval: bool,
    classification_only: bool,
}

#[derive(Clone, Debug, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the wire contract makes each unavailable authority/source explicit"
)]
pub(crate) struct SyncIndexEnvelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    observation_profile: &'static str,
    receipt_authority: &'static str,
    connectivity_status_available: bool,
    edge_runtime_status_available: bool,
    controls_available: bool,
    robots: Vec<SyncIndexV1Robot>,
}

#[derive(Clone, Debug, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the wire compatibility contract exposes independent handling signals"
)]
pub(crate) struct SyncIndexV2Envelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    observation_profile: &'static str,
    receipt_authority: &'static str,
    connectivity_status_available: bool,
    edge_runtime_status_available: bool,
    controls_available: bool,
    robots: Vec<SyncRobotIndexEntry>,
}

#[derive(Clone, Debug, Serialize)]
struct SyncIndexV1Robot {
    robot_id: Uuid,
    connectivity_status: &'static str,
    edge_event_backlog_status: &'static str,
    edge_evidence_backlog_status: &'static str,
    edge_disk_status: &'static str,
    degraded_mode_status: &'static str,
    policy_version_status: &'static str,
    model_version_status: &'static str,
    artifact_update_hint_status: &'static str,
    controls_available: bool,
    active_manifest: Option<SyncManifestDto>,
    boots: Vec<SyncBootDto>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SyncEventErrorEnvelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    receipt_authority: &'static str,
    observation_profile: &'static str,
    window_profile: &'static str,
    scope_interpretation: &'static str,
    newest_first: bool,
    robot_id: Uuid,
    robot_boot_id: Uuid,
    diagnosis: &'static str,
    included_error_count: String,
    more_errors_available: bool,
    causes: Vec<SyncEventErrorCauseDto>,
}

#[derive(Clone, Debug, Serialize)]
struct SyncEventErrorCauseDto {
    result_status: &'static str,
    reason_code: &'static str,
    recent_occurrence_count: String,
    latest_result_persisted_at: ExactTime,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SyncRobotIndexEntry {
    robot_id: Uuid,
    connectivity_status: String,
    edge_event_backlog_status: String,
    edge_evidence_backlog_status: String,
    edge_disk_status: String,
    degraded_mode_status: String,
    policy_version_status: String,
    model_version_status: String,
    artifact_update_hint_status: String,
    controls_available: bool,
    runtime_observation: Option<SyncRuntimeObservationDto>,
    active_manifest: Option<SyncManifestDto>,
    boots: Vec<SyncBootDto>,
}

#[derive(Clone, Debug, Serialize)]
struct SyncRuntimeObservationDto {
    lifecycle: SyncLifecycleObservationDto,
    heartbeat: Option<SyncHeartbeatObservationDto>,
}

#[derive(Clone, Debug, Serialize)]
struct SyncLifecycleObservationDto {
    observation_id: Uuid,
    producer_revision: String,
    kind: &'static str,
    observed_at: ExactTime,
    recorded_at: ExactTime,
    robot_boot_id: Uuid,
    session_id: Uuid,
    session_epoch: String,
    transport: SyncTransportProvenanceDto,
    provenance: String,
}

#[derive(Clone, Debug, Serialize)]
struct SyncHeartbeatObservationDto {
    observation_id: Uuid,
    producer_revision: String,
    observed_at: ExactTime,
    recorded_at: ExactTime,
    robot_boot_id: Uuid,
    session_id: Uuid,
    session_epoch: String,
    transport: SyncTransportProvenanceDto,
    provenance: String,
    event_queue: SyncQueueObservationDto,
    evidence_queue: SyncQueueObservationDto,
    disk: SyncDiskObservationDto,
    degraded: SyncDegradedObservationDto,
    artifacts: Vec<SyncArtifactAssertionDto>,
}

#[derive(Clone, Debug, Serialize)]
struct SyncTransportProvenanceDto {
    profile: String,
    authentication: String,
}

#[derive(Clone, Debug, Serialize)]
struct SyncQueueObservationDto {
    item_count: Option<String>,
    byte_count: Option<String>,
    status: String,
}

#[derive(Clone, Debug, Serialize)]
struct SyncDiskObservationDto {
    free_bytes: Option<String>,
    status: String,
}

#[derive(Clone, Debug, Serialize)]
struct SyncDegradedObservationDto {
    mode: String,
    generation: String,
    reasons: Vec<SyncDegradedReasonDto>,
    envelope: SyncOperationalEnvelopeDto,
}

#[derive(Clone, Debug, Serialize)]
struct SyncDegradedReasonDto {
    code: String,
    minimum_mode: String,
    guidance: String,
    recovery_condition: String,
}

#[derive(Clone, Debug, Serialize)]
struct SyncOperationalEnvelopeDto {
    durable_capture: String,
    memory_reads: String,
    verification: String,
    protected_actions: String,
}

#[derive(Clone, Debug, Serialize)]
struct SyncArtifactAssertionDto {
    artifact_name: String,
    version: String,
    content_hash: String,
    status: String,
    source: String,
}

#[derive(Clone, Debug, Serialize)]
struct SyncManifestDto {
    active_manifest_version: String,
    activation_generation: String,
    registered_at: ExactTime,
    integrity_verified: bool,
}

#[derive(Clone, Debug, Serialize)]
struct SyncBootDto {
    robot_boot_id: Uuid,
    active_session_id: Uuid,
    active_session_epoch: String,
    session_count: String,
    selected_protocol_version: String,
    active_session_opened_at: ExactTime,
    head_updated_at: ExactTime,
    cursor_receipt_id: Uuid,
    resolved_through_source_sequence: Option<String>,
    durable_watermark: Option<String>,
    durable_beyond_contiguous_prefix: bool,
    event_batch_operation_count: String,
    event_results: SyncEventResultCountsDto,
    event_result_reason_detail_status: &'static str,
    latest_result_persisted_at: Option<ExactTime>,
    evidence: SyncEvidenceLifecycleDto,
}

#[derive(Clone, Debug, Serialize)]
struct SyncEventResultCountsDto {
    accepted: String,
    duplicate: String,
    rejected: String,
    quarantined: String,
}

#[derive(Clone, Debug, Serialize)]
struct SyncEvidenceLifecycleDto {
    ticket_count: String,
    upload_observation_count: String,
    durability_receipt_count: String,
    tickets_without_upload_observation_count: String,
    uploads_without_durability_receipt_count: String,
    latest_ticket_issued_at: Option<ExactTime>,
    latest_upload_verified_at: Option<ExactTime>,
    latest_durability_persisted_at: Option<ExactTime>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RobotIndexEntry {
    robot_id: Uuid,
    active_manifest_version: String,
    activation_generation: String,
    registered_at: ExactTime,
    #[serde(flatten)]
    manifest: RobotManifestProjectionDto,
}

#[derive(Clone, Debug, Serialize)]
struct RobotManifestProjectionDto {
    manifest_storage_sha256: String,
    declared_content_hash: String,
    integrity_verified: bool,
    signature_present: bool,
    embodiment_family: String,
    issued_at: ExactTime,
    sensors: Vec<RobotSensorDto>,
    effectors: Vec<RobotEffectorDto>,
    skills: Vec<RobotSkillDto>,
    frames: Vec<RobotFrameDto>,
    privacy_classes: Vec<String>,
    local_model_capabilities: Vec<String>,
    network: RobotNetworkDto,
    offline_capabilities_defined: bool,
    safety_profile: RobotSafetyProfileDto,
}

#[derive(Clone, Debug, Serialize)]
struct RobotSensorDto {
    capability_id: String,
    modality: String,
    coordinate_frames: Vec<String>,
    status: &'static str,
    maximum_privacy_class: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct RobotEffectorDto {
    capability_id: String,
    effector_type: String,
    coordinate_frames: Vec<String>,
    protected_effect_classes: Vec<String>,
    status: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct RobotSkillDto {
    skill_name: String,
    versions: Vec<String>,
    adapter_id: Option<String>,
    certificate_present: bool,
    status: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct RobotFrameDto {
    frame_id: String,
    parent_frame_id: Option<String>,
    transform_present: bool,
    transform_evidence_present: bool,
}

#[derive(Clone, Debug, Serialize)]
struct RobotNetworkDto {
    public_cloud_available: bool,
    site_network_available: bool,
    estimated_upstream_bytes_per_second: String,
    estimated_downstream_bytes_per_second: String,
    supported_transports: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
struct RobotSafetyProfileDto {
    profile_id: String,
    version: String,
    protected_effect_classes: Vec<String>,
    hard_stop_conditions: Vec<String>,
    declared_content_hash: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntityDto {
    entity_id: Uuid,
    projection_record_time_evaluated: bool,
    entity_type: Option<String>,
    status: Option<String>,
    canonical_name: Option<String>,
    display_name: Option<String>,
    created_at: ExactTime,
    retired_at: Option<ExactTime>,
    privacy_scope: Vec<String>,
    purpose_scope: Vec<String>,
    privacy_class: Option<String>,
    aliases: Vec<EntityAliasDto>,
    identity_hypotheses: Vec<IdentityHypothesisDto>,
    merge_split_lineage: Vec<EntityLineageDto>,
}

impl EntityDto {
    fn apply_record_time_cut(&mut self, has_record_cut: bool) {
        self.projection_record_time_evaluated = !has_record_cut;
        if has_record_cut {
            self.entity_type = None;
            self.status = None;
            self.canonical_name = None;
            self.display_name = None;
            self.retired_at = None;
            self.privacy_class = None;
            self.privacy_scope.clear();
            self.purpose_scope.clear();
            self.aliases.clear();
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntityAliasDto {
    alias_id: Uuid,
    kind: String,
    value: String,
    valid_from: ExactTime,
    valid_until: Option<ExactTime>,
    source_event_id: Uuid,
    version: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IdentityHypothesisDto {
    hypothesis_id: Uuid,
    status: String,
    recorded_at: ExactTime,
    candidates: Vec<IdentityCandidateDto>,
    evidence_refs: Vec<EvidenceRefDto>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IdentityCandidateDto {
    kind: String,
    entity_id: Option<Uuid>,
    probability: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntityLineageDto {
    kind: String,
    operation_id: Uuid,
    event_id: Uuid,
    recorded_at: ExactTime,
    related_entity_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TimeIntervalDto {
    start: ExactTime,
    end: Option<ExactTime>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScopeDto {
    tenant_id: Uuid,
    site_id: Uuid,
    organization_scope_id: Option<Uuid>,
    household_scope_id: Option<Uuid>,
    user_scope_id: Option<Uuid>,
    robot_scope_id: Option<Uuid>,
    task_scope_id: Option<Uuid>,
    purpose: String,
    visibility_groups: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DisplayValueDto {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    display: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    probability: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VersionsDto {
    contract: String,
    proposer: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClaimEdgeDto {
    edge_id: Uuid,
    edge_type: String,
    direction: String,
    related_claim_id: Option<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EvidenceRefDto {
    event_id: Uuid,
    reference_ordinal: u32,
    evidence_id: Uuid,
    label: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClaimDto {
    claim_id: Uuid,
    subject_entity_id: Uuid,
    predicate: String,
    object: DisplayValueDto,
    valid_time: TimeIntervalDto,
    recorded_at: ExactTime,
    source_event_id: Uuid,
    proposed_by_actor_id: Uuid,
    initial_confidence: f64,
    status: String,
    relationship_to_belief: String,
    scope: ScopeDto,
    privacy_class: String,
    versions: VersionsDto,
    edges: Vec<ClaimEdgeDto>,
    evidence_refs: Vec<EvidenceRefDto>,
    validator_runs: Vec<ClaimValidatorRunDto>,
    affected_belief_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClaimValidatorRunDto {
    validator_kind: String,
    validation_target_kind: String,
    contract_version: u16,
    validator_version: String,
    verdict: String,
    reason_codes: Vec<String>,
    evaluated_at: ExactTime,
    other_target_claim_id: Option<Uuid>,
    relation_edge_id: Option<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BeliefVersionsDto {
    projection: String,
    adjudicator: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BeliefDto {
    belief_id: Uuid,
    projection_revision: String,
    subject_entity_id: Uuid,
    predicate: String,
    selected_value: Option<DisplayValueDto>,
    alternative_values: Vec<DisplayValueDto>,
    probability: f64,
    status: String,
    valid_time: TimeIntervalDto,
    evaluated_at: ExactTime,
    computed_at: ExactTime,
    versions: BeliefVersionsDto,
    scope: ScopeDto,
    privacy_class: String,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    unresolved_claim_ids: Vec<Uuid>,
    claim_edge_ids: Vec<Uuid>,
    independent_evidence_count: u32,
    dominant_evidence_roots: Vec<Uuid>,
    evidence_refs: Vec<EvidenceRefDto>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BeliefHistoryDto {
    belief_history_id: Uuid,
    projection_revision: String,
    selected_value: Option<DisplayValueDto>,
    alternative_values: Vec<DisplayValueDto>,
    probability: f64,
    status: String,
    valid_time: TimeIntervalDto,
    evaluated_at: ExactTime,
    computed_at: ExactTime,
    recorded_at: ExactTime,
    versions: BeliefVersionsDto,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    unresolved_claim_ids: Vec<Uuid>,
    validator_runs: Vec<ValidatorRunDto>,
    change_reason_codes: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ValidatorRunDto {
    validator_kind: String,
    contract_version: u16,
    validator_version: String,
    verdict: String,
    reason_codes: Vec<String>,
    validation_target_sha256: String,
    canonical_result_sha256: String,
    validator_input_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConflictDto {
    belief_id: Uuid,
    status: String,
    summary: String,
    alternative_values: Vec<DisplayValueDto>,
    contradicting_claim_ids: Vec<Uuid>,
    unresolved_claim_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CorrectionDto {
    correction_event_id: Uuid,
    target_claim_id: Uuid,
    new_claim_id: Uuid,
    corrects_edge_id: Uuid,
    evidence_edge_id: Option<Uuid>,
    actor_id: Uuid,
    accepted_at: ExactTime,
    propagation_state: String,
}

impl InspectorEnvelope {
    fn for_request(mut self, request: InspectorRequest) -> Self {
        CONTRACT_VERSION.clone_into(&mut self.contract_version);
        self.authority_evaluated = false;
        ACCESS_PROFILE.clone_into(&mut self.access_profile);
        "DATABASE_PRE_COMMIT_RECORDER_STAMP".clone_into(&mut self.record_time_basis);
        self.entity
            .apply_record_time_cut(request.query.recorded_as_of.is_some());
        self.focus = request.focus;
        self.query = request.query;
        self
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one exact row/sidecar projection is checked against one immutable admitted wire"
)]
async fn read_event_scoped(
    transaction: &Transaction<'_>,
    event_id: Uuid,
) -> Result<Option<EventDetailEnvelope>, InspectorReadError> {
    let row = transaction
        .query_opt(
            "SELECT event.event_id AS row_event_id,
                    event.tenant_id AS row_tenant_id,
                    event.site_id AS row_site_id,
                    event.source_actor_id, event.robot_id, event.robot_boot_id,
                    event.source_sequence::text AS source_sequence,
                    event.observed_at, event.recorded_at,
                    event.clock_uncertainty_ms, event.hlc_physical_ms,
                    event.hlc_logical, event.hlc_node_id,
                    event.hlc_source_clock_uncertainty_ms,
                    event.event_type, event.schema_version, event.payload,
                    event.trace_id, event.content_hash, event.signature,
                    event.privacy_class::text AS privacy_class,
                    event.retention_class::text AS retention_class,
                    event.purpose_scope AS event_purpose_scope,
                    admission.event_id AS admission_event_id,
                    admission.tenant_id AS admission_tenant_id,
                    admission.site_id AS admission_site_id,
                    admission.observed_at_seconds,
                    admission.observed_at_nanos,
                    admission.recorded_at_seconds,
                    admission.recorded_at_nanos,
                    admission.payload_type_url, admission.protobuf,
                    admission.schema_receipt, admission.integrity_profile,
                    admission.integrity_receipt,
                    admission.source_policy_profile,
                    admission.source_policy_receipt,
                    admission.admission_scope,
                    admission.policy_snapshot_sha256,
                    admission.policy_epoch::text AS policy_epoch,
                    admission.purpose_scope AS admission_purpose_scope
             FROM engram.events AS event
             JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = event.tenant_id
              AND admission.site_id = event.site_id
              AND admission.event_id = event.event_id
             WHERE event.tenant_id = engram.current_tenant_id()
               AND event.site_id = engram.current_site_id()
               AND event.event_id = $1",
            &[&event_id],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    let Some(row) = row else { return Ok(None) };
    let exact_wire: Vec<u8> = row.get("protobuf");
    let event = EventEnvelope::decode(exact_wire.as_slice())
        .map_err(|_| InspectorReadError::InvalidStoredState)?;
    validate_event_projection(&row, event_id, &exact_wire, &event)?;
    let available_ordinals =
        load_exact_mcap_projection(transaction, event_id, &event, &row).await?;
    let mut event_json = EventJson::from_envelope(LOCAL_ADMISSION_SCOPE, event)
        .map_err(|_| InspectorReadError::InvalidStoredState)?;
    for ordinal in available_ordinals {
        event_json
            .mark_exact_mcap_available(ordinal)
            .map_err(|_| InspectorReadError::InvalidStoredState)?;
    }
    Ok(Some(EventDetailEnvelope {
        contract_version: EVENT_DETAIL_CONTRACT_VERSION,
        authority_evaluated: false,
        access_profile: ACCESS_PROFILE,
        rerun_available: false,
        event: event_json,
        exact_event_wire: exact_wire.into(),
    }))
}

fn validate_event_projection(
    row: &Row,
    requested_event_id: Uuid,
    exact_wire: &[u8],
    event: &EventEnvelope,
) -> Result<(), InspectorReadError> {
    validate_signed_event_shape(event)?;
    let event_id = event_uuid(&event.event_id)?;
    let tenant_id = event_uuid(&event.tenant_id)?;
    let site_id = event_uuid(&event.site_id)?;
    let source_actor_id = event_uuid(&event.source_actor_id)?;
    let robot_id = optional_event_uuid(&event.robot_id)?;
    let robot_boot_id = optional_event_uuid(&event.robot_boot_id)?;
    let row_event_id = checked_uuid(row.get("row_event_id"))?;
    let row_tenant_id = checked_uuid(row.get("row_tenant_id"))?;
    let row_site_id = checked_uuid(row.get("row_site_id"))?;
    let source_sequence = row
        .get::<_, Option<String>>("source_sequence")
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|_| InspectorReadError::InvalidStoredState)
        })
        .transpose()?;
    if event_id != requested_event_id
        || event_id != row_event_id
        || tenant_id != row_tenant_id
        || site_id != row_site_id
        || source_actor_id != checked_uuid(row.get("source_actor_id"))?
        || robot_id != row.get::<_, Option<Uuid>>("robot_id")
        || robot_boot_id != row.get::<_, Option<Uuid>>("robot_boot_id")
        || event.source_sequence != source_sequence
        || checked_uuid(row.get("admission_event_id"))? != event_id
        || checked_uuid(row.get("admission_tenant_id"))? != tenant_id
        || checked_uuid(row.get("admission_site_id"))? != site_id
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    if (
        robot_id.is_some(),
        robot_boot_id.is_some(),
        source_sequence.is_some(),
    ) != (
        event.robot_id.len() == 16,
        event.robot_boot_id.len() == 16,
        event.source_sequence.is_some(),
    ) {
        return Err(InspectorReadError::InvalidStoredState);
    }

    let observed = event
        .observed_at
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let recorded = event
        .recorded_at
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    validate_timestamp(observed)?;
    validate_timestamp(recorded)?;
    if row.get::<_, i64>("observed_at_seconds") != observed.seconds
        || row.get::<_, i32>("observed_at_nanos") != observed.nanos
        || row.get::<_, i64>("recorded_at_seconds") != recorded.seconds
        || row.get::<_, i32>("recorded_at_nanos") != recorded.nanos
        || !database_timestamp_matches(row.get("observed_at"), observed)
        || !database_timestamp_matches(row.get("recorded_at"), recorded)
    {
        return Err(InspectorReadError::InvalidStoredState);
    }

    let hlc = event
        .hlc
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let payload = event
        .payload
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let encoded_signature = event.signature.as_ref().map(prost::Message::encode_to_vec);
    let stored_trace_id = row.get::<_, Option<Vec<u8>>>("trace_id");
    if row.get::<_, i64>("clock_uncertainty_ms") != i64::from(event.clock_uncertainty_ms)
        || row.get::<_, i64>("hlc_physical_ms") != hlc.physical_time_ms
        || row.get::<_, i64>("hlc_logical") != i64::from(hlc.logical_counter)
        || row.get::<_, Vec<u8>>("hlc_node_id") != hlc.node_id
        || row.get::<_, i64>("hlc_source_clock_uncertainty_ms")
            != i64::from(hlc.source_clock_uncertainty_ms)
        || row.get::<_, String>("event_type") != event.event_type
        || row.get::<_, String>("schema_version") != event.schema_version
        || row.get::<_, Vec<u8>>("payload") != payload.encode_to_vec()
        || row.get::<_, String>("payload_type_url") != payload.type_url
        || stored_trace_id.as_deref()
            != (!event.trace_id.is_empty()).then_some(event.trace_id.as_slice())
        || row.get::<_, Vec<u8>>("content_hash") != event.content_hash
        || row.get::<_, Option<Vec<u8>>>("signature") != encoded_signature
        || row.get::<_, String>("privacy_class") != privacy_class_name(event.privacy_class)?
        || row.get::<_, String>("retention_class") != retention_class_name(event.retention_class)?
    {
        return Err(InspectorReadError::InvalidStoredState);
    }

    let event_purpose_scope: Vec<String> = row.get("event_purpose_scope");
    let admission_purpose_scope: Vec<String> = row.get("admission_purpose_scope");
    if event_purpose_scope.is_empty()
        || event_purpose_scope != admission_purpose_scope
        || row.get::<_, String>("admission_scope") != LOCAL_ADMISSION_SCOPE
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    validate_admission_receipts(row, exact_wire, event)
}

fn validate_signed_event_shape(event: &EventEnvelope) -> Result<(), InspectorReadError> {
    let event_id = event_uuid(&event.event_id)?;
    if event.causal_parent_ids.len() > 256
        || event.evidence_refs.len() > 256
        || event
            .causal_parent_ids
            .windows(2)
            .any(|pair| pair[0] >= pair[1])
        || event.trace_id.len() != 16
        || event.trace_id.iter().all(|byte| *byte == 0)
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    for parent_id in &event.causal_parent_ids {
        if event_uuid(parent_id)? == event_id {
            return Err(InspectorReadError::InvalidStoredState);
        }
    }
    for reference in &event.evidence_refs {
        event_uuid(&reference.evidence_id)?;
        match (&reference.start_time, &reference.end_time) {
            (None, None) => {}
            (Some(start), None) => validate_timestamp(start)?,
            (Some(start), Some(end)) => {
                validate_timestamp(start)?;
                validate_timestamp(end)?;
                if (end.seconds, end.nanos) < (start.seconds, start.nanos) {
                    return Err(InspectorReadError::InvalidStoredState);
                }
            }
            (None, Some(_)) => return Err(InspectorReadError::InvalidStoredState),
        }
        match (reference.frame_start, reference.frame_end) {
            (None | Some(_), None) => {}
            (Some(start), Some(end)) if start <= end => {}
            _ => return Err(InspectorReadError::InvalidStoredState),
        }
        if has_surrounding_ascii_whitespace(&reference.coordinate_frame)
            || reference.region_2d.is_some() && reference.region_3d.is_some()
        {
            return Err(InspectorReadError::InvalidStoredState);
        }
        if let Some(region) = reference.region_2d.as_ref() {
            let values = [region.x, region.y, region.width, region.height];
            if values.iter().any(|value| !value.is_finite())
                || region.width < 0.0
                || region.height < 0.0
            {
                return Err(InspectorReadError::InvalidStoredState);
            }
        }
        if let Some(region) = reference.region_3d.as_ref() {
            let values = [
                region.min_x_m,
                region.min_y_m,
                region.min_z_m,
                region.max_x_m,
                region.max_y_m,
                region.max_z_m,
            ];
            if values.iter().any(|value| !value.is_finite())
                || region.min_x_m > region.max_x_m
                || region.min_y_m > region.max_y_m
                || region.min_z_m > region.max_z_m
                || region.coordinate_frame.is_empty()
                || has_surrounding_ascii_whitespace(&region.coordinate_frame)
                || !reference.coordinate_frame.is_empty()
                    && reference.coordinate_frame != region.coordinate_frame
            {
                return Err(InspectorReadError::InvalidStoredState);
            }
        }
    }
    Ok(())
}

fn has_surrounding_ascii_whitespace(value: &str) -> bool {
    value.trim_matches(|character: char| character.is_ascii_whitespace()) != value
}

fn validate_admission_receipts(
    row: &Row,
    exact_wire: &[u8],
    event: &EventEnvelope,
) -> Result<(), InspectorReadError> {
    let schema_receipt: Vec<u8> = row.get("schema_receipt");
    let integrity_receipt: Vec<u8> = row.get("integrity_receipt");
    let source_receipt: Vec<u8> = row.get("source_policy_receipt");
    let policy_snapshot: Vec<u8> = row.get("policy_snapshot_sha256");
    let policy_epoch = row
        .get::<_, String>("policy_epoch")
        .parse::<u64>()
        .map_err(|_| InspectorReadError::InvalidStoredState)?;
    if schema_receipt.len() != 161
        || schema_receipt[0] != 1
        || schema_receipt[1..33]
            != *Sha256Digest::digest(SCHEMA_ADMISSION_PROFILE_MANIFEST).as_bytes()
        || schema_receipt[33..]
            .chunks_exact(32)
            .any(|digest| digest.iter().all(|byte| *byte == 0))
        || row.get::<_, String>("integrity_profile") != INTEGRITY_PROFILE
        || integrity_receipt.len() != 125
        || integrity_receipt[0] != 1
        || integrity_receipt[1..33] != *Sha256Digest::digest(INTEGRITY_PROFILE_MANIFEST).as_bytes()
        || integrity_receipt[33..65] != *Sha256Digest::digest(exact_wire).as_bytes()
        || event.content_hash.as_slice() != &integrity_receipt[65..97]
        || row.get::<_, String>("source_policy_profile") != SOURCE_ADMISSION_PROFILE
        || policy_snapshot.len() != 32
        || source_receipt.len() != 42
        || source_receipt[0] != 1
        || source_receipt[1..33] != policy_snapshot
        || source_receipt[33..41] != policy_epoch.to_be_bytes()
        || !matches!(source_receipt[41], 1 | 2)
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let signature = event
        .signature
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let signed_at = signature
        .signed_at
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    validate_timestamp(signed_at)?;
    let recorded_at = event
        .recorded_at
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    if signature.algorithm != "Ed25519"
        || signature.key_id.len() != 16
        || signature.value.len() != 64
        || event.content_hash.len() != 32
        || signed_at != recorded_at
        || signature.key_id.as_slice() != &integrity_receipt[97..113]
        || integrity_receipt[113..121] != signed_at.seconds.to_be_bytes()
        || integrity_receipt[121..125]
            != u32::try_from(signed_at.nanos)
                .map_err(|_| InspectorReadError::InvalidStoredState)?
                .to_be_bytes()
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(())
}

async fn load_exact_mcap_projection(
    transaction: &Transaction<'_>,
    event_id: Uuid,
    event: &EventEnvelope,
    event_row: &Row,
) -> Result<Vec<usize>, InspectorReadError> {
    let rows = transaction
        .query(
            "SELECT tenant_id, site_id, event_id, reference_ordinal,
                    evidence_id, selector_profile, channel_or_topic, time_mode,
                    time_start_ns::text, time_end_exclusive_ns::text,
                    frame_start::text, frame_end_exclusive::text, purpose_scope
             FROM engram.event_mcap_evidence_references
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND event_id = $1
             ORDER BY reference_ordinal",
            &[&event_id],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    let tenant_id = event_uuid(&event.tenant_id)?;
    let site_id = event_uuid(&event.site_id)?;
    let purpose_scope: Vec<String> = event_row.get("admission_purpose_scope");
    let mut ordinals = Vec::with_capacity(rows.len());
    for row in rows {
        let ordinal = usize::try_from(row.get::<_, i32>("reference_ordinal"))
            .map_err(|_| InspectorReadError::InvalidStoredState)?;
        let reference = event
            .evidence_refs
            .get(ordinal)
            .ok_or(InspectorReadError::InvalidStoredState)?;
        let selection = signed_mcap_selection(reference)?;
        if ordinals.last().is_some_and(|previous| *previous >= ordinal)
            || checked_uuid(row.get("tenant_id"))? != tenant_id
            || checked_uuid(row.get("site_id"))? != site_id
            || checked_uuid(row.get("event_id"))? != event_id
            || checked_uuid(row.get("evidence_id"))? != event_uuid(&reference.evidence_id)?
            || row.get::<_, String>("selector_profile") != MCAP_SELECTOR_PROFILE
            || row.get::<_, String>("channel_or_topic") != reference.channel_or_topic
            || row.get::<_, String>("time_mode") != selection.time_mode
            || row.get::<_, Option<String>>("time_start_ns") != selection.time_start_ns
            || row.get::<_, Option<String>>("time_end_exclusive_ns")
                != selection.time_end_exclusive_ns
            || row.get::<_, Option<String>>("frame_start") != selection.frame_start
            || row.get::<_, Option<String>>("frame_end_exclusive") != selection.frame_end_exclusive
            || row.get::<_, Vec<String>>("purpose_scope") != purpose_scope
        {
            return Err(InspectorReadError::InvalidStoredState);
        }
        ordinals.push(ordinal);
    }
    Ok(ordinals)
}

struct SignedMcapSelection {
    time_mode: &'static str,
    time_start_ns: Option<String>,
    time_end_exclusive_ns: Option<String>,
    frame_start: Option<String>,
    frame_end_exclusive: Option<String>,
}

fn signed_mcap_selection(
    reference: &EvidenceReference,
) -> Result<SignedMcapSelection, InspectorReadError> {
    if reference.channel_or_topic.is_empty()
        || reference.region_2d.is_some()
        || reference.region_3d.is_some()
        || !reference.coordinate_frame.is_empty()
        || !reference.transcript_span.is_empty()
        || reference.metadata.is_some()
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let (time_mode, time_start_ns, time_end_exclusive_ns) =
        match (&reference.start_time, &reference.end_time) {
            (None, None) => ("ALL", None, None),
            (Some(start), None) => ("POINT", Some(timestamp_ns_u64(start)?.to_string()), None),
            (Some(start), Some(end)) => (
                "HALF_OPEN",
                Some(timestamp_ns_u64(start)?.to_string()),
                Some(timestamp_ns_u64(end)?.to_string()),
            ),
            (None, Some(_)) => return Err(InspectorReadError::InvalidStoredState),
        };
    let (frame_start, frame_end_exclusive) = match (reference.frame_start, reference.frame_end) {
        (None, None) => (None, None),
        (Some(start), None) => (
            Some(start.to_string()),
            Some(
                start
                    .checked_add(1)
                    .ok_or(InspectorReadError::InvalidStoredState)?
                    .to_string(),
            ),
        ),
        (Some(start), Some(end)) => (Some(start.to_string()), Some(end.to_string())),
        (None, Some(_)) => return Err(InspectorReadError::InvalidStoredState),
    };
    Ok(SignedMcapSelection {
        time_mode,
        time_start_ns,
        time_end_exclusive_ns,
        frame_start,
        frame_end_exclusive,
    })
}

fn event_uuid(bytes: &[u8]) -> Result<Uuid, InspectorReadError> {
    let uuid = Uuid::from_slice(bytes).map_err(|_| InspectorReadError::InvalidStoredState)?;
    checked_uuid(uuid)
}

fn optional_event_uuid(bytes: &[u8]) -> Result<Option<Uuid>, InspectorReadError> {
    if bytes.is_empty() {
        Ok(None)
    } else {
        event_uuid(bytes).map(Some)
    }
}

fn validate_timestamp(timestamp: &prost_types::Timestamp) -> Result<(), InspectorReadError> {
    let nanos =
        u32::try_from(timestamp.nanos).map_err(|_| InspectorReadError::InvalidStoredState)?;
    ExactTimestamp::new(timestamp.seconds, nanos)
        .map(|_| ())
        .map_err(|_| InspectorReadError::InvalidStoredState)
}

fn database_timestamp_matches(stored: DateTime<Utc>, exact: &prost_types::Timestamp) -> bool {
    stored.timestamp() == exact.seconds
        && stored.timestamp_subsec_micros()
            == u32::try_from(exact.nanos).unwrap_or(u32::MAX) / 1_000
}

fn timestamp_ns_u64(timestamp: &prost_types::Timestamp) -> Result<u64, InspectorReadError> {
    if timestamp.seconds < 0 || !(0..1_000_000_000).contains(&timestamp.nanos) {
        return Err(InspectorReadError::InvalidStoredState);
    }
    u64::try_from(timestamp.seconds)
        .ok()
        .and_then(|seconds| seconds.checked_mul(1_000_000_000))
        .and_then(|whole| {
            u64::try_from(timestamp.nanos)
                .ok()
                .and_then(|nanos| whole.checked_add(nanos))
        })
        .ok_or(InspectorReadError::InvalidStoredState)
}

fn privacy_class_name(value: i32) -> Result<&'static str, InspectorReadError> {
    match PrivacyClass::try_from(value).map_err(|_| InspectorReadError::InvalidStoredState)? {
        PrivacyClass::Public => Ok("PUBLIC"),
        PrivacyClass::SiteInternal => Ok("SITE_INTERNAL"),
        PrivacyClass::Personal => Ok("PERSONAL"),
        PrivacyClass::SensitivePersonal => Ok("SENSITIVE_PERSONAL"),
        PrivacyClass::RestrictedOperational => Ok("RESTRICTED_OPERATIONAL"),
        PrivacyClass::SafetyCritical => Ok("SAFETY_CRITICAL"),
        PrivacyClass::Unspecified => Err(InspectorReadError::InvalidStoredState),
    }
}

fn retention_class_name(value: i32) -> Result<&'static str, InspectorReadError> {
    match RetentionClass::try_from(value).map_err(|_| InspectorReadError::InvalidStoredState)? {
        RetentionClass::EphemeralRing => Ok("EPHEMERAL_RING"),
        RetentionClass::TaskWindow => Ok("TASK_WINDOW"),
        RetentionClass::Incident => Ok("INCIDENT"),
        RetentionClass::TrainingOptIn => Ok("TRAINING_OPT_IN"),
        RetentionClass::AuditRequired => Ok("AUDIT_REQUIRED"),
        RetentionClass::LegalHold => Ok("LEGAL_HOLD"),
        RetentionClass::DeleteOnCompletion => Ok("DELETE_ON_COMPLETION"),
        RetentionClass::Unspecified => Err(InspectorReadError::InvalidStoredState),
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one transaction assembles one complete Inspector envelope"
)]
async fn read_scoped(
    transaction: &Transaction<'_>,
    request: &InspectorRequest,
) -> Result<Option<InspectorEnvelope>, InspectorReadError> {
    let mut focal_claim = None;
    let mut belief_rows = Vec::new();
    let entity_id = match request.focus.kind {
        FocusKind::Entity => request.focus.id,
        FocusKind::Claim => {
            let focal_query = InspectorQuery {
                world_at: None,
                recorded_as_of: request.query.recorded_as_of.clone(),
            };
            let claims = load_claims_by_ids(transaction, &[request.focus.id], &focal_query).await?;
            let Some(claim) = claims.into_iter().next() else {
                return Ok(None);
            };
            let subject = uuid_from_bytes(claim.proposition().subject().into_bytes());
            focal_claim = Some(claim);
            subject
        }
        FocusKind::Belief => {
            belief_rows = load_belief_rows(
                transaction,
                BeliefLookup::Belief(request.focus.id),
                &request.query,
            )
            .await?;
            let Some(latest) = belief_rows.last() else {
                return Ok(None);
            };
            latest.subject_entity_id
        }
    };
    let Some(entity) = load_entity(transaction, entity_id, &request.query).await? else {
        return Ok(None);
    };

    if belief_rows.is_empty() {
        belief_rows = load_belief_rows(
            transaction,
            match focal_claim.as_ref() {
                Some(claim) => BeliefLookup::Claim(uuid_from_bytes(claim.claim_id().into_bytes())),
                None => BeliefLookup::Entity(entity_id),
            },
            &request.query,
        )
        .await?;
    }
    require_unambiguous_belief(&belief_rows)?;
    let selected_belief = belief_rows.last();
    let belief_links_by_history = load_belief_links_for_rows(transaction, &belief_rows).await?;
    let belief_links = selected_belief
        .map(|row| {
            belief_links_by_history
                .get(&row.belief_history_id)
                .cloned()
                .ok_or(InspectorReadError::InvalidStoredState)
        })
        .transpose()?
        .unwrap_or_default();

    let mut claim_ids = BTreeSet::new();
    if let Some(claim) = focal_claim.as_ref() {
        claim_ids.insert(uuid_from_bytes(claim.claim_id().into_bytes()));
    }
    claim_ids.extend(belief_links.replay_claim_ids.iter().copied());
    let claim_query = claim_query_for_focus(request.focus.kind, &request.query);
    let mut claims = if request.focus.kind == FocusKind::Entity {
        load_claims_for_subject(transaction, entity_id, &request.query).await?
    } else if claim_ids.is_empty() {
        Vec::new()
    } else {
        load_claims_by_ids(
            transaction,
            &claim_ids.iter().copied().collect::<Vec<_>>(),
            &claim_query,
        )
        .await?
    };

    let mut lineage = load_lineage(transaction, &claims, &request.query).await?;
    if request.focus.kind == FocusKind::Claim {
        for entry in &lineage {
            if let CanonicalV1LineageEntry::Claim(relation) = entry {
                claim_ids.insert(uuid_from_bytes(relation.source_claim_id().into_bytes()));
                claim_ids.insert(uuid_from_bytes(relation.target_claim_id().into_bytes()));
            }
        }
        claims = load_claims_by_ids(
            transaction,
            &claim_ids.iter().copied().collect::<Vec<_>>(),
            &claim_query,
        )
        .await?;
        lineage = load_lineage(transaction, &claims, &request.query).await?;
    }

    let event_refs = load_event_references(transaction, &claims, &lineage).await?;
    let validator_runs = match selected_belief {
        Some(row) => load_claim_validator_runs(transaction, row, &claims).await?,
        None => BTreeMap::new(),
    };
    let belief_ids_by_claim = load_affected_beliefs(transaction, &claims, &request.query).await?;
    let selected_belief_id = selected_belief.map(|row| row.belief_id);
    let claim_dtos = claims
        .iter()
        .map(|claim| {
            claim_dto(
                claim,
                &lineage,
                &event_refs,
                selected_belief_id,
                &belief_links,
                &validator_runs,
                &belief_ids_by_claim,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;

    let (belief, belief_history, conflicts) = match selected_belief {
        Some(row) => belief_dtos(
            row,
            &belief_rows,
            &belief_links_by_history,
            &event_refs,
            &request.query,
        )?,
        None => (None, Vec::new(), Vec::new()),
    };
    if !focus_has_resource(request.focus.kind, belief.is_some()) {
        return Ok(None);
    }
    let claim_id_values = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.claim_id().into_bytes()))
        .collect::<Vec<_>>();
    let corrections =
        load_corrections(transaction, &claim_id_values, &request.query, &belief_links).await?;
    Ok(Some(InspectorEnvelope {
        contract_version: CONTRACT_VERSION.to_owned(),
        authority_evaluated: false,
        access_profile: ACCESS_PROFILE.to_owned(),
        record_time_basis: "DATABASE_PRE_COMMIT_RECORDER_STAMP".to_owned(),
        focus: request.focus.clone(),
        query: request.query.clone(),
        entity,
        claims: claim_dtos,
        belief,
        belief_history,
        conflicts,
        corrections,
    }))
}

fn claim_query_for_focus(kind: FocusKind, query: &InspectorQuery) -> InspectorQuery {
    if kind == FocusKind::Claim {
        InspectorQuery {
            world_at: None,
            recorded_as_of: query.recorded_as_of.clone(),
        }
    } else {
        query.clone()
    }
}

async fn load_entity(
    transaction: &Transaction<'_>,
    entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Option<EntityDto>, InspectorReadError> {
    let recorded_as_of = query
        .recorded_as_of
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let row = transaction
        .query_opt(
            "SELECT entity_id, entity_type, status::text AS status,
                    canonical_name, display_name, created_at, retired_at,
                    privacy_scope, purpose_scope
             FROM engram.entities
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND entity_id = $1
               AND ($2::timestamptz IS NULL OR created_at <= $2)",
            &[&entity_id, &recorded_as_of],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    let Some(row) = row else { return Ok(None) };
    let stored_id: Uuid = row.get("entity_id");
    let privacy_scope: Vec<String> = row.get("privacy_scope");
    let purpose_scope: Vec<String> = row.get("purpose_scope");
    if stored_id.get_version_num() != 7 || privacy_scope.is_empty() || purpose_scope.is_empty() {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let entity_type = nonempty(row.get("entity_type"))?;
    let status = nonempty(row.get("status"))?;
    let mut entity = EntityDto {
        entity_id: stored_id,
        projection_record_time_evaluated: true,
        entity_type: Some(entity_type),
        status: Some(status),
        canonical_name: row.get("canonical_name"),
        display_name: row.get("display_name"),
        created_at: ExactTime::from_database(row.get("created_at"))?,
        retired_at: row
            .get::<_, Option<DateTime<Utc>>>("retired_at")
            .map(ExactTime::from_database)
            .transpose()?,
        privacy_class: None,
        privacy_scope,
        purpose_scope,
        aliases: if query.recorded_as_of.is_none() {
            load_aliases(transaction, stored_id, query).await?
        } else {
            Vec::new()
        },
        identity_hypotheses: load_identity_hypotheses(transaction, stored_id, query).await?,
        merge_split_lineage: load_entity_lineage(transaction, stored_id, query).await?,
    };
    entity.apply_record_time_cut(query.recorded_as_of.is_some());
    Ok(Some(entity))
}

fn map_ownership_error(error: OwnershipStoreError) -> InspectorReadError {
    match error {
        OwnershipStoreError::Database => InspectorReadError::Database,
        OwnershipStoreError::InvalidStoredState | OwnershipStoreError::Projection => {
            InspectorReadError::InvalidStoredState
        }
    }
}

fn entity_index_entry(entity: &Entity) -> Result<EntityIndexEntry, InspectorReadError> {
    let entity_id = Uuid::from_bytes(entity.entity_id().into_bytes());
    let merge_target_entity_id = entity
        .merge_target()
        .map(|id| Uuid::from_bytes(id.into_bytes()));
    if merge_target_entity_id == Some(entity_id) {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(EntityIndexEntry {
        entity_id,
        entity_type: entity.entity_type().as_str().to_owned(),
        status: entity.status().as_str().to_owned(),
        merge_target_entity_id,
        privacy_scope: entity
            .privacy_scope()
            .values()
            .map(|value| value.as_str().to_owned())
            .collect(),
    })
}

fn robot_index_entry(robot: &ActiveRobotManifest) -> Result<RobotIndexEntry, InspectorReadError> {
    Ok(RobotIndexEntry {
        robot_id: robot.token.robot_id,
        active_manifest_version: robot.token.manifest_version.clone(),
        activation_generation: robot.token.activation_generation.to_string(),
        registered_at: ExactTime::from_database(robot.registered_at)?,
        manifest: robot_manifest_projection(&robot.manifest, robot.integrity_verified)?,
    })
}

fn robot_manifest_projection(
    validated: &ValidatedRobotManifest,
    integrity_verified: bool,
) -> Result<RobotManifestProjectionDto, InspectorReadError> {
    let manifest = validated.as_proto();
    let issued_at = manifest
        .issued_at
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let network = manifest
        .network_capabilities
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let safety = manifest
        .safety_profile
        .as_ref()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    Ok(RobotManifestProjectionDto {
        manifest_storage_sha256: lower_hex(validated.identity().storage_digest()),
        declared_content_hash: lower_hex(validated.identity().declared_content_hash()),
        integrity_verified,
        signature_present: manifest.signature.is_some(),
        embodiment_family: manifest.embodiment_family.clone(),
        issued_at: ExactTime::from_parts(issued_at.seconds, issued_at.nanos)?,
        sensors: manifest
            .sensor_capabilities
            .iter()
            .map(|sensor| {
                Ok(RobotSensorDto {
                    capability_id: sensor.capability_id.clone(),
                    modality: sensor.modality.clone(),
                    coordinate_frames: sensor.coordinate_frames.clone(),
                    status: capability_status_name(sensor.status)?,
                    maximum_privacy_class: privacy_class_name(sensor.maximum_privacy_class)?,
                })
            })
            .collect::<Result<_, InspectorReadError>>()?,
        effectors: manifest
            .effector_capabilities
            .iter()
            .map(|effector| {
                Ok(RobotEffectorDto {
                    capability_id: effector.capability_id.clone(),
                    effector_type: effector.effector_type.clone(),
                    coordinate_frames: effector.coordinate_frames.clone(),
                    protected_effect_classes: effector.protected_effect_classes.clone(),
                    status: capability_status_name(effector.status)?,
                })
            })
            .collect::<Result<_, InspectorReadError>>()?,
        skills: manifest
            .skills
            .iter()
            .map(|skill| {
                Ok(RobotSkillDto {
                    skill_name: skill.skill_name.clone(),
                    versions: skill.versions.clone(),
                    adapter_id: (!skill.adapter_id.is_empty()).then(|| skill.adapter_id.clone()),
                    certificate_present: !skill.certificate_id.is_empty(),
                    status: capability_status_name(skill.status)?,
                })
            })
            .collect::<Result<_, InspectorReadError>>()?,
        frames: manifest
            .coordinate_frames
            .iter()
            .map(|frame| RobotFrameDto {
                frame_id: frame.frame_id.clone(),
                parent_frame_id: (!frame.parent_frame_id.is_empty())
                    .then(|| frame.parent_frame_id.clone()),
                transform_present: frame.transform_from_parent.is_some(),
                transform_evidence_present: !frame.transform_evidence_id.is_empty(),
            })
            .collect(),
        privacy_classes: manifest
            .supported_privacy_classes
            .iter()
            .map(|value| privacy_class_name(*value).map(str::to_owned))
            .collect::<Result<_, _>>()?,
        local_model_capabilities: manifest.local_model_capabilities.clone(),
        network: RobotNetworkDto {
            public_cloud_available: network.public_cloud_available,
            site_network_available: network.site_network_available,
            estimated_upstream_bytes_per_second: network
                .estimated_upstream_bytes_per_second
                .to_string(),
            estimated_downstream_bytes_per_second: network
                .estimated_downstream_bytes_per_second
                .to_string(),
            supported_transports: network.supported_transports.clone(),
        },
        offline_capabilities_defined: false,
        safety_profile: RobotSafetyProfileDto {
            profile_id: safety.profile_id.clone(),
            version: safety.version.clone(),
            protected_effect_classes: safety.protected_effect_classes.clone(),
            hard_stop_conditions: safety.hard_stop_conditions.clone(),
            declared_content_hash: lower_hex(&safety.content_hash),
        },
    })
}

fn robot_manifest_history_envelope(
    history: &RobotManifestHistory,
) -> Result<RobotManifestHistoryEnvelope, InspectorReadError> {
    let versions = history
        .versions
        .iter()
        .map(|version| robot_manifest_history_entry(history, version))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RobotManifestHistoryEnvelope {
        contract_version: ROBOT_HISTORY_CONTRACT_VERSION,
        authority_evaluated: false,
        activation_approval_evaluated: false,
        runtime_capability_evaluated: false,
        connectivity_status_available: false,
        access_profile: ACCESS_PROFILE,
        declaration_profile: "RETAINED_MANIFEST_DECLARATIONS",
        projection_profile: "BOUNDED_SAFE_MANIFEST_PROJECTION",
        projection_omissions: manifest_projection_omissions(),
        integrity_profile: "UNVERIFIED_DRAFT",
        scope_interpretation: "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE",
        diff_basis: "RECOMPUTED_WITH_CURRENT_DRAFT_CLASSIFIER",
        diff_recorded_at_activation: false,
        robot_id: history.robot_id,
        active_manifest_version_at_read: history.active_manifest_version.clone(),
        active_activation_generation_at_read: history.active_activation_generation.to_string(),
        versions,
    })
}

fn manifest_projection_omissions() -> Vec<&'static str> {
    vec![
        "SOFTWARE_VERSIONS",
        "SENSOR_LIMITS",
        "EFFECTOR_LIMITS",
        "PAYLOAD_AND_REACH_LIMITS",
        "SKILL_PROCEDURE_IDS",
        "FRAME_TRANSFORM_VALUES",
        "SIGNATURE_CERTIFICATE_AND_EVIDENCE_BYTES",
    ]
}

fn robot_manifest_history_entry(
    history: &RobotManifestHistory,
    version: &RobotManifestHistoryVersion,
) -> Result<RobotManifestHistoryDto, InspectorReadError> {
    let activation_generation = version
        .activation
        .as_ref()
        .map(|activation| activation.generation.to_string());
    let active_at_read = version.activation.as_ref().is_some_and(|activation| {
        activation.generation == history.active_activation_generation
            && version.manifest.identity().manifest_version() == history.active_manifest_version
    });
    let activated_at = version
        .activation
        .as_ref()
        .map(|activation| ExactTime::from_database(activation.activated_at))
        .transpose()?;
    let change_from_previous_activation = version
        .compatibility_from_previous
        .as_ref()
        .map(|diff| {
            let generation = version
                .activation
                .as_ref()
                .ok_or(InspectorReadError::InvalidStoredState)?
                .generation;
            let previous_generation = generation
                .checked_sub(1)
                .ok_or(InspectorReadError::InvalidStoredState)?;
            let previous_manifest_version = history
                .versions
                .iter()
                .find(|candidate| {
                    candidate
                        .activation
                        .as_ref()
                        .is_some_and(|activation| activation.generation == previous_generation)
                })
                .ok_or(InspectorReadError::InvalidStoredState)?
                .manifest
                .identity()
                .manifest_version()
                .to_owned();
            Ok(RobotCompatibilityDiffDto {
                previous_manifest_version,
                compatibility_kind: compatibility_kind_name(diff.kind()),
                changed_domains: diff
                    .changed_domains()
                    .iter()
                    .copied()
                    .map(manifest_domain_name)
                    .collect(),
                invalidates_bindings: diff.invalidates_bindings(),
                invalidates_compiled_memory: diff.invalidates_compiled_memory(),
                requires_immediate_activation: diff.requires_immediate_activation(),
                may_require_operator_approval: diff.may_require_operator_approval(),
                classification_only: true,
            })
        })
        .transpose()?;
    Ok(RobotManifestHistoryDto {
        manifest_version: version.manifest.identity().manifest_version().to_owned(),
        activation_generation,
        active_at_read,
        registered_at: ExactTime::from_database(version.registered_at)?,
        activated_at,
        change_from_previous_activation,
        manifest: robot_manifest_projection(&version.manifest, version.integrity_verified)?,
    })
}

const fn compatibility_kind_name(kind: CompatibilityKind) -> &'static str {
    match kind {
        CompatibilityKind::Compatible => "COMPATIBLE",
        CompatibilityKind::Additive => "ADDITIVE",
        CompatibilityKind::Restrictive => "RESTRICTIVE",
        CompatibilityKind::Mixed => "MIXED",
        CompatibilityKind::Indeterminate => "INDETERMINATE",
    }
}

const fn manifest_domain_name(domain: ManifestDomain) -> &'static str {
    match domain {
        ManifestDomain::Embodiment => "EMBODIMENT",
        ManifestDomain::Software => "SOFTWARE",
        ManifestDomain::Sensors => "SENSORS",
        ManifestDomain::Effectors => "EFFECTORS",
        ManifestDomain::Skills => "SKILLS",
        ManifestDomain::Frames => "FRAMES",
        ManifestDomain::PayloadAndReach => "PAYLOAD_AND_REACH",
        ManifestDomain::Privacy => "PRIVACY",
        ManifestDomain::LocalModels => "LOCAL_MODELS",
        ManifestDomain::Network => "NETWORK",
        ManifestDomain::Safety => "SAFETY",
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one fleet entry projects one complete bounded robot and boot runtime view"
)]
fn sync_index_entry(robot: &RobotSyncSnapshot) -> Result<SyncRobotIndexEntry, InspectorReadError> {
    let active_manifest = robot
        .active_manifest
        .as_ref()
        .map(|manifest| {
            Ok(SyncManifestDto {
                active_manifest_version: manifest.manifest_version.clone(),
                activation_generation: manifest.activation_generation.to_string(),
                registered_at: ExactTime::from_database(manifest.registered_at)?,
                integrity_verified: manifest.integrity_verified,
            })
        })
        .transpose()?;
    let boots = robot
        .boots
        .iter()
        .map(|boot| {
            Ok(SyncBootDto {
                robot_boot_id: boot.robot_boot_id,
                active_session_id: boot.active_session_id,
                active_session_epoch: boot.active_session_epoch.to_string(),
                session_count: boot.session_count.to_string(),
                selected_protocol_version: boot.selected_protocol_version.clone(),
                active_session_opened_at: ExactTime::from_database(boot.active_session_opened_at)?,
                head_updated_at: ExactTime::from_database(boot.head_updated_at)?,
                cursor_receipt_id: boot.cursor_receipt_id,
                resolved_through_source_sequence: boot
                    .resolved_through_source_sequence
                    .map(|value| value.to_string()),
                durable_watermark: boot.durable_watermark.map(|value| value.to_string()),
                durable_beyond_contiguous_prefix: boot.durable_beyond_contiguous_prefix(),
                event_batch_operation_count: boot.event_batch_operation_count.to_string(),
                event_results: SyncEventResultCountsDto {
                    accepted: boot.event_results.accepted.to_string(),
                    duplicate: boot.event_results.duplicate.to_string(),
                    rejected: boot.event_results.rejected.to_string(),
                    quarantined: boot.event_results.quarantined.to_string(),
                },
                event_result_reason_detail_status: "NOT_INCLUDED",
                latest_result_persisted_at: boot
                    .latest_result_persisted_at
                    .map(ExactTime::from_database)
                    .transpose()?,
                evidence: SyncEvidenceLifecycleDto {
                    ticket_count: boot.evidence.tickets.to_string(),
                    upload_observation_count: boot.evidence.upload_observations.to_string(),
                    durability_receipt_count: boot.evidence.durability_receipts.to_string(),
                    tickets_without_upload_observation_count: boot
                        .evidence
                        .tickets_without_upload_observation
                        .to_string(),
                    uploads_without_durability_receipt_count: boot
                        .evidence
                        .uploads_without_durability_receipt
                        .to_string(),
                    latest_ticket_issued_at: boot
                        .latest_ticket_issued_at
                        .map(ExactTime::from_database)
                        .transpose()?,
                    latest_upload_verified_at: boot
                        .latest_upload_verified_at
                        .map(ExactTime::from_database)
                        .transpose()?,
                    latest_durability_persisted_at: boot
                        .latest_durability_persisted_at
                        .map(ExactTime::from_database)
                        .transpose()?,
                },
            })
        })
        .collect::<Result<_, InspectorReadError>>()?;
    let runtime_observation = robot
        .sole_runtime_observation()
        .map(sync_runtime_observation)
        .transpose()?;
    let heartbeat = robot
        .sole_runtime_observation()
        .and_then(|observation| observation.heartbeat.as_ref());
    let connectivity_status = robot.sole_runtime_observation().map_or_else(
        || "UNKNOWN".to_owned(),
        |observation| match observation.lifecycle_kind {
            SyncLifecycleKind::Heartbeat => "ONLINE".to_owned(),
            SyncLifecycleKind::Goodbye => "OFFLINE".to_owned(),
        },
    );
    let status_or_not_reported = |value: Option<&SyncQueueObservation>| {
        value.map_or_else(|| "NOT_REPORTED".to_owned(), |value| value.status.clone())
    };
    let event_status = heartbeat.map(|value| &value.event_queue);
    let evidence_status = heartbeat.map(|value| &value.evidence_queue);
    let disk_status = heartbeat.map(|value| &value.disk.status);
    let degraded_status = heartbeat.map(|value| &value.degraded.mode);
    Ok(SyncRobotIndexEntry {
        robot_id: robot.robot_id,
        connectivity_status,
        edge_event_backlog_status: status_or_not_reported(event_status),
        edge_evidence_backlog_status: status_or_not_reported(evidence_status),
        edge_disk_status: disk_status
            .cloned()
            .unwrap_or_else(|| "NOT_REPORTED".to_owned()),
        degraded_mode_status: degraded_status
            .cloned()
            .unwrap_or_else(|| "NOT_REPORTED".to_owned()),
        policy_version_status: "NOT_REPORTED".to_owned(),
        model_version_status: "NOT_REPORTED".to_owned(),
        artifact_update_hint_status: "NOT_REPORTED".to_owned(),
        controls_available: false,
        runtime_observation,
        active_manifest,
        boots,
    })
}

fn sync_index_v1_entry(robot: &SyncRobotIndexEntry) -> SyncIndexV1Robot {
    SyncIndexV1Robot {
        robot_id: robot.robot_id,
        connectivity_status: "UNKNOWN",
        edge_event_backlog_status: "NOT_REPORTED",
        edge_evidence_backlog_status: "NOT_REPORTED",
        edge_disk_status: "NOT_REPORTED",
        degraded_mode_status: "NOT_REPORTED",
        policy_version_status: "NOT_REPORTED",
        model_version_status: "NOT_REPORTED",
        artifact_update_hint_status: "NOT_REPORTED",
        controls_available: false,
        active_manifest: robot.active_manifest.clone(),
        boots: robot.boots.clone(),
    }
}

fn sync_runtime_observation(
    observation: &SyncRuntimeObservationSnapshot,
) -> Result<SyncRuntimeObservationDto, InspectorReadError> {
    let lifecycle = SyncLifecycleObservationDto {
        observation_id: observation.lifecycle_observation_id,
        producer_revision: observation.lifecycle_producer_revision.to_string(),
        kind: observation.lifecycle_kind.code(),
        observed_at: ExactTime::from_database(observation.lifecycle_observed_at)?,
        recorded_at: ExactTime::from_database(observation.lifecycle_recorded_at)?,
        robot_boot_id: observation.robot_boot_id,
        session_id: observation.session_id,
        session_epoch: observation.session_epoch.to_string(),
        transport: sync_transport(&observation.lifecycle_transport),
        provenance: observation.lifecycle_provenance.clone(),
    };
    let heartbeat = observation
        .heartbeat
        .as_ref()
        .map(sync_heartbeat_observation)
        .transpose()?;
    Ok(SyncRuntimeObservationDto {
        lifecycle,
        heartbeat,
    })
}

fn sync_transport(transport: &SyncTransportProvenance) -> SyncTransportProvenanceDto {
    SyncTransportProvenanceDto {
        profile: transport.profile.clone(),
        authentication: transport.authentication.clone(),
    }
}

fn sync_heartbeat_observation(
    observation: &SyncHeartbeatObservation,
) -> Result<SyncHeartbeatObservationDto, InspectorReadError> {
    Ok(SyncHeartbeatObservationDto {
        observation_id: observation.observation_id,
        producer_revision: observation.producer_revision.to_string(),
        observed_at: ExactTime::from_database(observation.observed_at)?,
        recorded_at: ExactTime::from_database(observation.recorded_at)?,
        robot_boot_id: observation.robot_boot_id,
        session_id: observation.session_id,
        session_epoch: observation.session_epoch.to_string(),
        transport: sync_transport(&observation.transport),
        provenance: observation.observation_provenance.clone(),
        event_queue: sync_queue(&observation.event_queue),
        evidence_queue: sync_queue(&observation.evidence_queue),
        disk: SyncDiskObservationDto {
            free_bytes: observation.disk.free_bytes.map(|value| value.to_string()),
            status: observation.disk.status.clone(),
        },
        degraded: sync_degraded(&observation.degraded),
        artifacts: observation.artifacts.iter().map(sync_artifact).collect(),
    })
}

fn sync_queue(observation: &SyncQueueObservation) -> SyncQueueObservationDto {
    SyncQueueObservationDto {
        item_count: observation.item_count.map(|value| value.to_string()),
        byte_count: observation.byte_count.map(|value| value.to_string()),
        status: observation.status.clone(),
    }
}

fn sync_degraded(observation: &SyncDegradedObservation) -> SyncDegradedObservationDto {
    SyncDegradedObservationDto {
        mode: observation.mode.clone(),
        generation: observation.generation.to_string(),
        reasons: observation
            .reasons
            .iter()
            .map(|reason| SyncDegradedReasonDto {
                code: reason.code.clone(),
                minimum_mode: reason.minimum_mode.clone(),
                guidance: reason.guidance.clone(),
                recovery_condition: reason.recovery_condition.clone(),
            })
            .collect(),
        envelope: SyncOperationalEnvelopeDto {
            durable_capture: observation.envelope.durable_capture.clone(),
            memory_reads: observation.envelope.memory_reads.clone(),
            verification: observation.envelope.verification.clone(),
            protected_actions: observation.envelope.protected_actions.clone(),
        },
    }
}

fn sync_artifact(artifact: &SyncArtifactAssertion) -> SyncArtifactAssertionDto {
    SyncArtifactAssertionDto {
        artifact_name: artifact.artifact_name.clone(),
        version: artifact.version.clone(),
        content_hash: lower_hex(&artifact.content_hash),
        status: artifact.status.clone(),
        source: artifact.source.clone(),
    }
}

fn validate_sync_event_error_drilldown(
    drilldown: &SyncEventErrorDrilldown,
) -> Result<(), InspectorReadError> {
    if drilldown.included_error_count > SYNC_EVENT_ERROR_RESULT_WINDOW
        || (drilldown.more_errors_available
            && drilldown.included_error_count != SYNC_EVENT_ERROR_RESULT_WINDOW)
        || drilldown.groups.len() > SYNC_EVENT_ERROR_GROUP_LIMIT
    {
        return Err(InspectorReadError::InvalidStoredState);
    }

    let mut seen_groups = BTreeSet::new();
    let mut grouped_count = 0_u64;
    for group in &drilldown.groups {
        if group.recent_occurrence_count == 0
            || group.recent_occurrence_count > SYNC_EVENT_ERROR_RESULT_WINDOW
            || !seen_groups.insert((group.status.rank(), group.reason_code.rank()))
        {
            return Err(InspectorReadError::InvalidStoredState);
        }
        grouped_count = grouped_count
            .checked_add(group.recent_occurrence_count)
            .ok_or(InspectorReadError::InvalidStoredState)?;
        ExactTime::from_database(group.latest_result_persisted_at)?;
    }
    if grouped_count != drilldown.included_error_count {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(())
}

fn sync_event_errors_envelope(
    drilldown: &SyncEventErrorDrilldown,
) -> Result<SyncEventErrorEnvelope, InspectorReadError> {
    validate_sync_event_error_drilldown(drilldown)?;
    let robot_id = checked_uuid(drilldown.robot_id)?;
    let robot_boot_id = checked_uuid(drilldown.robot_boot_id)?;
    let mut groups = drilldown.groups.clone();
    groups.sort_by(|left, right| {
        right
            .latest_result_persisted_at
            .cmp(&left.latest_result_persisted_at)
            .then_with(|| left.status.rank().cmp(&right.status.rank()))
            .then_with(|| left.reason_code.rank().cmp(&right.reason_code.rank()))
    });
    let causes = groups
        .iter()
        .map(|group| {
            Ok(SyncEventErrorCauseDto {
                result_status: group.status.code(),
                reason_code: group.reason_code.code(),
                recent_occurrence_count: group.recent_occurrence_count.to_string(),
                latest_result_persisted_at: ExactTime::from_database(
                    group.latest_result_persisted_at,
                )?,
            })
        })
        .collect::<Result<Vec<_>, InspectorReadError>>()?;
    Ok(SyncEventErrorEnvelope {
        contract_version: SYNC_EVENT_ERRORS_CONTRACT_VERSION,
        authority_evaluated: false,
        access_profile: ACCESS_PROFILE,
        receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
        observation_profile: "PERSISTED_HUB_EVENT_RESULT_REASONS_ONLY",
        window_profile: "LATEST_64_PERSISTED_ERROR_RESULTS",
        scope_interpretation: "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE",
        newest_first: true,
        robot_id,
        robot_boot_id,
        diagnosis: if causes.is_empty() {
            "NO_REJECTED_OR_QUARANTINED_RESULTS"
        } else {
            "CAUSES_FOUND"
        },
        included_error_count: drilldown.included_error_count.to_string(),
        more_errors_available: drilldown.more_errors_available,
        causes,
    })
}

fn capability_status_name(value: i32) -> Result<&'static str, InspectorReadError> {
    match CapabilityStatus::try_from(value).map_err(|_| InspectorReadError::InvalidStoredState)? {
        CapabilityStatus::Available => Ok("AVAILABLE"),
        CapabilityStatus::Degraded => Ok("DEGRADED"),
        CapabilityStatus::Unavailable => Ok("UNAVAILABLE"),
        CapabilityStatus::Revoked => Ok("REVOKED"),
        CapabilityStatus::Unspecified => Err(InspectorReadError::InvalidStoredState),
    }
}

fn lower_hex(value: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(value.len() * 2);
    for byte in value {
        encoded.push(char::from(DIGITS[usize::from(byte >> 4)]));
        encoded.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    encoded
}

const fn map_robot_registry_error(error: RobotRegistryError) -> InspectorReadError {
    match error {
        RobotRegistryError::ResourceLimit => InspectorReadError::ResourceLimit,
        RobotRegistryError::Database | RobotRegistryError::LocalDatabaseRequired => {
            InspectorReadError::Database
        }
        RobotRegistryError::RobotMismatch
        | RobotRegistryError::RobotActorRequired
        | RobotRegistryError::VersionConflict
        | RobotRegistryError::HistoricalVersion
        | RobotRegistryError::InvalidStoredState => InspectorReadError::InvalidStoredState,
    }
}

const fn map_sync_index_error(error: SyncInspectorReadError) -> InspectorReadError {
    match error {
        SyncInspectorReadError::Database => InspectorReadError::Database,
        SyncInspectorReadError::InvalidStoredState => InspectorReadError::InvalidStoredState,
        SyncInspectorReadError::ResourceLimit => InspectorReadError::SyncResourceLimit,
    }
}

const fn map_sync_event_errors_error(error: SyncInspectorReadError) -> InspectorReadError {
    match error {
        SyncInspectorReadError::Database => InspectorReadError::Database,
        SyncInspectorReadError::InvalidStoredState => InspectorReadError::InvalidStoredState,
        SyncInspectorReadError::ResourceLimit => InspectorReadError::ResourceLimit,
    }
}

const fn map_entity_registry_error(error: EntityRegistryError) -> InspectorReadError {
    match error {
        EntityRegistryError::InvalidRequest => InspectorReadError::ResourceLimit,
        EntityRegistryError::Database
        | EntityRegistryError::InvalidContext
        | EntityRegistryError::LocalDatabaseRequired => InspectorReadError::Database,
        EntityRegistryError::InvalidStoredState
        | EntityRegistryError::NotFound
        | EntityRegistryError::Conflict
        | EntityRegistryError::AlreadyCompensated => InspectorReadError::InvalidStoredState,
    }
}

fn nonempty(value: String) -> Result<String, InspectorReadError> {
    if value.trim().is_empty() || value.contains('\0') {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(value)
    }
}

const fn uuid_from_bytes(bytes: [u8; 16]) -> Uuid {
    Uuid::from_bytes(bytes)
}

async fn load_aliases(
    transaction: &Transaction<'_>,
    entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Vec<EntityAliasDto>, InspectorReadError> {
    let world_at = query
        .world_at
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let rows = transaction
        .query(
            "SELECT alias_id, alias_kind, alias_value, lower(valid_time) AS valid_from,
                    upper(valid_time) AS valid_until, source_event_id, version
             FROM engram.entity_aliases AS alias
             JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = alias.tenant_id
              AND admission.site_id = alias.site_id
              AND admission.event_id = alias.source_event_id
             WHERE alias.tenant_id = engram.current_tenant_id()
               AND alias.site_id = engram.current_site_id()
               AND alias.entity_id = $1
               AND ($2::timestamptz IS NULL OR alias.valid_time @> $2::timestamptz)
               AND ($3::bigint IS NULL OR
                    (admission.recorded_at_seconds, admission.recorded_at_nanos) <= ($3, $4))
             ORDER BY alias.alias_id
             LIMIT $5",
            &[
                &entity_id,
                &world_at,
                &recorded_seconds,
                &recorded_nanos,
                &(MAX_ENTITY_LINKS + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_ENTITY_LINKS)?;
    rows.iter()
        .map(|row| {
            let alias_id: Uuid = row.get("alias_id");
            let source_event_id: Uuid = row.get("source_event_id");
            let version: i32 = row.get("version");
            if alias_id.get_version_num() != 7 || source_event_id.get_version_num() != 7 {
                return Err(InspectorReadError::InvalidStoredState);
            }
            Ok(EntityAliasDto {
                alias_id,
                kind: nonempty(row.get("alias_kind"))?,
                value: nonempty(row.get("alias_value"))?,
                valid_from: ExactTime::from_database(row.get("valid_from"))?,
                valid_until: row
                    .get::<_, Option<DateTime<Utc>>>("valid_until")
                    .map(ExactTime::from_database)
                    .transpose()?,
                source_event_id,
                version: u32::try_from(version)
                    .map_err(|_| InspectorReadError::InvalidStoredState)?,
            })
        })
        .collect()
}

#[allow(
    clippy::too_many_lines,
    reason = "header, candidates, and evidence are one bounded identity read"
)]
async fn load_identity_hypotheses(
    transaction: &Transaction<'_>,
    entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Vec<IdentityHypothesisDto>, InspectorReadError> {
    let recorded_as_of = query
        .recorded_as_of
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let rows = transaction
        .query(
            "SELECT hypothesis.hypothesis_id, hypothesis.status,
                    hypothesis.recorded_at, candidate.candidate_entity_id,
                    candidate.new_entity, candidate.probability
             FROM engram.identity_hypotheses AS hypothesis
             JOIN engram.identity_hypothesis_candidates AS candidate
               ON candidate.tenant_id = hypothesis.tenant_id
              AND candidate.site_id = hypothesis.site_id
              AND candidate.hypothesis_id = hypothesis.hypothesis_id
             WHERE hypothesis.tenant_id = engram.current_tenant_id()
               AND hypothesis.site_id = engram.current_site_id()
               AND hypothesis.observed_entity_id = $1
               AND ($2::timestamptz IS NULL OR hypothesis.recorded_at <= $2)
             ORDER BY hypothesis.hypothesis_id, candidate.candidate_id
             LIMIT $3",
            &[&entity_id, &recorded_as_of, &(MAX_ENTITY_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_ENTITY_LINKS)?;
    let mut grouped = BTreeMap::<Uuid, IdentityHypothesisDto>::new();
    for row in rows {
        let hypothesis_id: Uuid = row.get("hypothesis_id");
        let candidate_entity_id: Option<Uuid> = row.get("candidate_entity_id");
        let new_entity: bool = row.get("new_entity");
        if hypothesis_id.get_version_num() != 7
            || candidate_entity_id.is_some_and(|id| id.get_version_num() != 7)
            || candidate_entity_id.is_some() == new_entity
        {
            return Err(InspectorReadError::InvalidStoredState);
        }
        let probability: f64 = row.get("probability");
        if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
            return Err(InspectorReadError::InvalidStoredState);
        }
        let recorded_at = ExactTime::from_database(row.get("recorded_at"))?;
        let entry = grouped
            .entry(hypothesis_id)
            .or_insert_with(|| IdentityHypothesisDto {
                hypothesis_id,
                status: row.get("status"),
                recorded_at,
                candidates: Vec::new(),
                evidence_refs: Vec::new(),
            });
        entry.candidates.push(IdentityCandidateDto {
            kind: if new_entity { "NEW_ENTITY" } else { "ENTITY" }.to_owned(),
            entity_id: candidate_entity_id,
            probability,
        });
    }
    let hypothesis_ids = grouped.keys().copied().collect::<Vec<_>>();
    if !hypothesis_ids.is_empty() {
        let refs = transaction
            .query(
                "SELECT hypothesis.hypothesis_id, reference.event_id,
                        reference.reference_ordinal, reference.evidence_id,
                        catalog.evidence_kind::text AS label
                 FROM engram.identity_hypotheses AS hypothesis
                 JOIN engram.identity_hypothesis_evidence_segments AS link
                   ON link.tenant_id = hypothesis.tenant_id
                  AND link.site_id = hypothesis.site_id
                  AND link.hypothesis_id = hypothesis.hypothesis_id
                 JOIN engram.evidence_segments AS segment
                   ON segment.tenant_id = link.tenant_id
                  AND segment.site_id = link.site_id
                  AND segment.evidence_segment_id = link.evidence_segment_id
                 JOIN engram.event_mcap_evidence_references AS reference
                   ON reference.tenant_id = hypothesis.tenant_id
                  AND reference.site_id = hypothesis.site_id
                  AND reference.event_id = hypothesis.observation_event_id
                  AND reference.evidence_id = segment.evidence_id
                 JOIN engram.mcap_catalogs AS catalog
                   ON catalog.tenant_id = reference.tenant_id
                  AND catalog.site_id = reference.site_id
                  AND catalog.evidence_id = reference.evidence_id
                 WHERE hypothesis.hypothesis_id = ANY($1)
                 ORDER BY hypothesis.hypothesis_id, reference.reference_ordinal
                 LIMIT $2",
                &[&hypothesis_ids, &(MAX_ENTITY_LINKS + 1)],
            )
            .await
            .map_err(|_| InspectorReadError::Database)?;
        require_bound(&refs, MAX_ENTITY_LINKS)?;
        for row in refs {
            let hypothesis_id: Uuid = row.get("hypothesis_id");
            let Some(hypothesis) = grouped.get_mut(&hypothesis_id) else {
                return Err(InspectorReadError::InvalidStoredState);
            };
            hypothesis.evidence_refs.push(evidence_ref_from_row(&row)?);
        }
    }
    grouped
        .into_values()
        .map(|mut hypothesis| {
            hypothesis.status = nonempty(hypothesis.status)?;
            if hypothesis.candidates.is_empty() {
                return Err(InspectorReadError::InvalidStoredState);
            }
            Ok(hypothesis)
        })
        .collect()
}

async fn load_entity_lineage(
    transaction: &Transaction<'_>,
    entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Vec<EntityLineageDto>, InspectorReadError> {
    let recorded_as_of = query
        .recorded_as_of
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let rows = transaction
        .query(
            "SELECT 'MERGE'::text AS kind, merge.merge_id AS operation_id,
                    merge.source_event_id AS event_id, merge.recorded_at,
                    merge.target_entity_id AS primary_entity_id,
                    source.source_entity_id AS related_entity_id
             FROM engram.entity_merges AS merge
             JOIN engram.entity_merge_sources AS source
               ON source.tenant_id = merge.tenant_id
              AND source.site_id = merge.site_id
              AND source.merge_id = merge.merge_id
             WHERE (merge.target_entity_id = $1 OR source.source_entity_id = $1)
               AND ($2::timestamptz IS NULL OR merge.recorded_at <= $2)
             UNION ALL
             SELECT 'SPLIT'::text, split.split_id, split.source_event_id,
                    split.recorded_at, split.source_entity_id,
                    target.target_entity_id
             FROM engram.entity_splits AS split
             JOIN engram.entity_split_targets AS target
               ON target.tenant_id = split.tenant_id
              AND target.site_id = split.site_id
              AND target.split_id = split.split_id
             WHERE (split.source_entity_id = $1 OR target.target_entity_id = $1)
               AND ($2::timestamptz IS NULL OR split.recorded_at <= $2)
             ORDER BY recorded_at, operation_id, related_entity_id
             LIMIT $3",
            &[&entity_id, &recorded_as_of, &(MAX_ENTITY_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_ENTITY_LINKS)?;
    let mut grouped = BTreeMap::<Uuid, EntityLineageDto>::new();
    for row in rows {
        let operation_id: Uuid = row.get("operation_id");
        let event_id: Uuid = row.get("event_id");
        let primary: Uuid = row.get("primary_entity_id");
        let related: Uuid = row.get("related_entity_id");
        if [operation_id, event_id, primary, related]
            .iter()
            .any(|id| id.get_version_num() != 7)
        {
            return Err(InspectorReadError::InvalidStoredState);
        }
        let entry = grouped.entry(operation_id).or_insert(EntityLineageDto {
            kind: nonempty(row.get("kind"))?,
            operation_id,
            event_id,
            recorded_at: ExactTime::from_database(row.get("recorded_at"))?,
            related_entity_ids: Vec::new(),
        });
        for id in [primary, related] {
            if id != entity_id && !entry.related_entity_ids.contains(&id) {
                entry.related_entity_ids.push(id);
            }
        }
    }
    Ok(grouped.into_values().collect())
}

fn require_bound(rows: &[Row], maximum: i64) -> Result<(), InspectorReadError> {
    if i64::try_from(rows.len())
        .ok()
        .is_some_and(|length| length <= maximum)
    {
        Ok(())
    } else {
        Err(InspectorReadError::ResourceLimit)
    }
}

async fn load_claims_for_subject(
    transaction: &Transaction<'_>,
    subject_entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Vec<Claim>, InspectorReadError> {
    load_claims(transaction, ClaimLookup::Subject(subject_entity_id), query).await
}

async fn load_claims_by_ids(
    transaction: &Transaction<'_>,
    claim_ids: &[Uuid],
    query: &InspectorQuery,
) -> Result<Vec<Claim>, InspectorReadError> {
    if claim_ids.is_empty() {
        return Ok(Vec::new());
    }
    load_claims(transaction, ClaimLookup::Ids(claim_ids), query).await
}

enum ClaimLookup<'a> {
    Subject(Uuid),
    Ids(&'a [Uuid]),
}

#[allow(
    clippy::too_many_lines,
    reason = "one canonical decoder query supports the two bounded lookup keys"
)]
async fn load_claims(
    transaction: &Transaction<'_>,
    lookup: ClaimLookup<'_>,
    query: &InspectorQuery,
) -> Result<Vec<Claim>, InspectorReadError> {
    let (world_seconds, world_nanos) = query_parts(query.world_at.as_ref())?;
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let parent_visibility = "EXISTS (
            SELECT 1 FROM engram.entities AS subject
            WHERE subject.tenant_id = claims.tenant_id
              AND subject.site_id = claims.site_id
              AND subject.entity_id = claims.subject_entity_id
        ) AND EXISTS (
            SELECT 1 FROM engram.events AS event
            JOIN engram.event_admission_records AS admission
              ON admission.tenant_id = event.tenant_id
             AND admission.site_id = event.site_id
             AND admission.event_id = event.event_id
            WHERE event.tenant_id = claims.tenant_id
              AND event.site_id = claims.site_id
              AND event.event_id = claims.source_event_id
        ) AND EXISTS (
            SELECT 1 FROM engram.actors AS actor
            WHERE actor.tenant_id = claims.tenant_id
              AND actor.site_id = claims.site_id
              AND actor.actor_id = claims.proposed_by_actor_id
        ) AND (
            claims.object_entity_id IS NULL OR EXISTS (
                SELECT 1 FROM engram.entities AS object
                WHERE object.tenant_id = claims.tenant_id
                  AND object.site_id = claims.site_id
                  AND object.entity_id = claims.object_entity_id
            )
        ) AS parents_visible";
    let temporal = "AND ($2::bigint IS NULL OR (
                (claims.valid_from_seconds, claims.valid_from_nanos) <= ($2, $3)
                AND (claims.valid_until_seconds IS NULL OR
                    (claims.valid_until_seconds, claims.valid_until_nanos) > ($2, $3))
            ))
            AND ($4::bigint IS NULL OR
                (claims.recorded_at_seconds, claims.recorded_at_nanos) <= ($4, $5))";
    let (sql, rows) = match lookup {
        ClaimLookup::Subject(subject) => {
            let sql = format!(
                "SELECT {CANONICAL_CLAIM_SELECT_COLUMNS}, {parent_visibility}
                 FROM engram.claims AS claims
                 WHERE claims.tenant_id = engram.current_tenant_id()
                   AND claims.site_id = engram.current_site_id()
                   AND claims.subject_entity_id = $1
                   {temporal}
                 ORDER BY claims.claim_id
                 LIMIT $6"
            );
            let rows = transaction
                .query(
                    &sql,
                    &[
                        &subject,
                        &world_seconds,
                        &world_nanos,
                        &recorded_seconds,
                        &recorded_nanos,
                        &(MAX_CLAIMS + 1),
                    ],
                )
                .await
                .map_err(|_| InspectorReadError::Database)?;
            (sql, rows)
        }
        ClaimLookup::Ids(ids) => {
            let sql = format!(
                "SELECT {CANONICAL_CLAIM_SELECT_COLUMNS}, {parent_visibility}
                 FROM engram.claims AS claims
                 WHERE claims.tenant_id = engram.current_tenant_id()
                   AND claims.site_id = engram.current_site_id()
                   AND claims.claim_id = ANY($1)
                   {temporal}
                 ORDER BY claims.claim_id
                 LIMIT $6"
            );
            let rows = transaction
                .query(
                    &sql,
                    &[
                        &ids,
                        &world_seconds,
                        &world_nanos,
                        &recorded_seconds,
                        &recorded_nanos,
                        &(MAX_CLAIMS + 1),
                    ],
                )
                .await
                .map_err(|_| InspectorReadError::Database)?;
            (sql, rows)
        }
    };
    drop(sql);
    require_bound(&rows, MAX_CLAIMS)?;
    rows.iter()
        .map(|row| {
            if !row.get::<_, bool>("parents_visible") {
                return Err(InspectorReadError::InvalidStoredState);
            }
            canonical_claim_from_row(row).map_err(|_| InspectorReadError::InvalidStoredState)
        })
        .collect()
}

async fn load_lineage(
    transaction: &Transaction<'_>,
    claims: &[Claim],
    query: &InspectorQuery,
) -> Result<Vec<CanonicalV1LineageEntry>, InspectorReadError> {
    if claims.is_empty() {
        return Ok(Vec::new());
    }
    let claim_ids = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.claim_id().into_bytes()))
        .collect::<Vec<_>>();
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let sql = format!(
        "SELECT {CANONICAL_V1_LINEAGE_SELECT_COLUMNS},
                EXISTS (
                    SELECT 1 FROM engram.claims AS source
                    WHERE source.tenant_id = edge.tenant_id
                      AND source.site_id = edge.site_id
                      AND source.claim_id = edge.from_claim_id
                      AND source.claim_contract_version = 1
                )
                AND EXISTS (
                    SELECT 1 FROM engram.events AS source_event
                    JOIN engram.event_admission_records AS source_admission
                      ON source_admission.tenant_id = source_event.tenant_id
                     AND source_admission.site_id = source_event.site_id
                     AND source_admission.event_id = source_event.event_id
                    WHERE source_event.tenant_id = edge.tenant_id
                      AND source_event.site_id = edge.site_id
                      AND source_event.event_id = edge.source_event_id
                )
                AND EXISTS (
                    SELECT 1 FROM engram.actors AS proposer
                    WHERE proposer.tenant_id = edge.tenant_id
                      AND proposer.site_id = edge.site_id
                      AND proposer.actor_id = edge.proposed_by_actor_id
                )
                AND (
                    (edge.to_claim_id IS NOT NULL AND EXISTS (
                        SELECT 1 FROM engram.claims AS target
                        WHERE target.tenant_id = edge.tenant_id
                          AND target.site_id = edge.site_id
                          AND target.claim_id = edge.to_claim_id
                          AND target.claim_contract_version = 1
                    )) OR
                    (edge.target_event_id IS NOT NULL AND EXISTS (
                        SELECT 1 FROM engram.event_mcap_evidence_references AS reference
                        WHERE reference.tenant_id = edge.tenant_id
                          AND reference.site_id = edge.site_id
                          AND reference.event_id = edge.target_event_id
                          AND reference.reference_ordinal = edge.target_evidence_reference_ordinal
                    ))
                ) AS parents_visible
         FROM engram.claim_edges AS edge
         WHERE edge.tenant_id = engram.current_tenant_id()
           AND edge.site_id = engram.current_site_id()
           AND (edge.from_claim_id = ANY($1) OR edge.to_claim_id = ANY($1))
           AND ($2::bigint IS NULL OR
                (edge.recorded_at_seconds, edge.recorded_at_nanos) <= ($2, $3))
         ORDER BY edge.edge_id
         LIMIT $4"
    );
    let rows = transaction
        .query(
            &sql,
            &[
                &claim_ids,
                &recorded_seconds,
                &recorded_nanos,
                &(MAX_LINEAGE_EDGES + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_LINEAGE_EDGES)?;
    rows.iter()
        .map(|row| {
            if !row.get::<_, bool>("parents_visible") {
                return Err(InspectorReadError::InvalidStoredState);
            }
            canonical_v1_lineage_from_row(row).map_err(|_| InspectorReadError::InvalidStoredState)
        })
        .collect()
}

fn query_parts(
    value: Option<&ExactTime>,
) -> Result<(Option<i64>, Option<i32>), InspectorReadError> {
    match value {
        Some(value) => {
            let (seconds, nanos) = value.parts()?;
            Ok((Some(seconds), Some(nanos)))
        }
        None => Ok((None, None)),
    }
}

type EventReferenceMap = BTreeMap<(Uuid, u32), EvidenceRefDto>;

async fn load_event_references(
    transaction: &Transaction<'_>,
    claims: &[Claim],
    lineage: &[CanonicalV1LineageEntry],
) -> Result<EventReferenceMap, InspectorReadError> {
    let mut event_ids = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.provenance().source_event_id().into_bytes()))
        .collect::<BTreeSet<_>>();
    for entry in lineage {
        if let CanonicalV1LineageEntry::Evidence(edge) = entry {
            event_ids.insert(uuid_from_bytes(
                edge.evidence_reference().event_id().into_bytes(),
            ));
        }
    }
    if event_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let event_ids = event_ids.into_iter().collect::<Vec<_>>();
    let rows = transaction
        .query(
            "SELECT reference.event_id, reference.reference_ordinal,
                    reference.evidence_id, catalog.evidence_kind::text AS label
             FROM engram.event_mcap_evidence_references AS reference
             JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = reference.tenant_id
              AND admission.site_id = reference.site_id
              AND admission.event_id = reference.event_id
             JOIN engram.mcap_catalogs AS catalog
               ON catalog.tenant_id = reference.tenant_id
              AND catalog.site_id = reference.site_id
              AND catalog.evidence_id = reference.evidence_id
             WHERE reference.event_id = ANY($1)
             ORDER BY reference.event_id, reference.reference_ordinal
             LIMIT $2",
            &[&event_ids, &(MAX_LINEAGE_EDGES + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_LINEAGE_EDGES)?;
    rows.iter()
        .map(|row| {
            let reference = evidence_ref_from_row(row)?;
            Ok(((reference.event_id, reference.reference_ordinal), reference))
        })
        .collect()
}

fn evidence_ref_from_row(row: &Row) -> Result<EvidenceRefDto, InspectorReadError> {
    let event_id: Uuid = row.get("event_id");
    let evidence_id: Uuid = row.get("evidence_id");
    let ordinal: i32 = row.get("reference_ordinal");
    if event_id.get_version_num() != 7 || evidence_id.get_version_num() != 7 {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(EvidenceRefDto {
        event_id,
        reference_ordinal: u32::try_from(ordinal)
            .map_err(|_| InspectorReadError::InvalidStoredState)?,
        evidence_id,
        label: row.try_get::<_, String>("label").ok(),
    })
}

async fn load_affected_beliefs(
    transaction: &Transaction<'_>,
    claims: &[Claim],
    query: &InspectorQuery,
) -> Result<BTreeMap<Uuid, Vec<Uuid>>, InspectorReadError> {
    let claim_ids = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.claim_id().into_bytes()))
        .collect::<Vec<_>>();
    if claim_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let rows = transaction
        .query(
            "SELECT DISTINCT affected.claim_id, affected.belief_id
             FROM (
                SELECT link.claim_id, link.belief_id, link.belief_history_id
                FROM engram.belief_history_claims AS link
                WHERE link.claim_id = ANY($1) AND link.belief_contract_version = 1
                UNION
                SELECT link.claim_id, link.belief_id, link.belief_history_id
                FROM engram.belief_history_unresolved_claims AS link
                WHERE link.claim_id = ANY($1) AND link.belief_contract_version = 1
             ) AS affected
             JOIN engram.belief_history AS history
               ON history.belief_history_id = affected.belief_history_id
              AND history.belief_id = affected.belief_id
              AND history.belief_contract_version = 1
             WHERE ($2::bigint IS NULL OR
                    (history.recorded_at_seconds, history.recorded_at_nanos) <= ($2, $3))
             ORDER BY affected.claim_id, affected.belief_id
             LIMIT $4",
            &[
                &claim_ids,
                &recorded_seconds,
                &recorded_nanos,
                &(MAX_LINEAGE_EDGES + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_LINEAGE_EDGES)?;
    let mut beliefs = BTreeMap::<Uuid, Vec<Uuid>>::new();
    for row in rows {
        let claim_id: Uuid = row.get("claim_id");
        let belief_id: Uuid = row.get("belief_id");
        if claim_id.get_version_num() != 7 || belief_id.get_version_num() != 7 {
            return Err(InspectorReadError::InvalidStoredState);
        }
        beliefs.entry(claim_id).or_default().push(belief_id);
    }
    Ok(beliefs)
}

async fn load_claim_validator_runs(
    transaction: &Transaction<'_>,
    belief: &BeliefRow,
    claims: &[Claim],
) -> Result<BTreeMap<Uuid, Vec<ClaimValidatorRunDto>>, InspectorReadError> {
    let claim_ids = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.claim_id().into_bytes()))
        .collect::<Vec<_>>();
    if claim_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let rows = transaction
        .query(
            "SELECT target_claim_id, second_target_claim_id, relation_edge_id,
                    validator_kind, validation_target_kind,
                    validator_contract_version, validator_version, verdict,
                    reason_codes, evaluated_at_seconds, evaluated_at_nanos
             FROM engram.belief_history_replay_validators
             WHERE belief_history_id = $1
               AND belief_id = $2
               AND belief_contract_version = 1
               AND (target_claim_id = ANY($3) OR second_target_claim_id = ANY($3))
             ORDER BY target_claim_id, second_target_claim_id NULLS FIRST,
                      validator_kind, validation_target_sha256,
                      evaluated_at_seconds, evaluated_at_nanos
             LIMIT $4",
            &[
                &belief.belief_history_id,
                &belief.belief_id,
                &claim_ids,
                &(MAX_VALIDATOR_RUNS + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_VALIDATOR_RUNS)?;
    let mut output = BTreeMap::<Uuid, Vec<ClaimValidatorRunDto>>::new();
    for row in rows {
        let target_claim_id = checked_uuid(row.get("target_claim_id"))?;
        let second_target_claim_id = row
            .get::<_, Option<Uuid>>("second_target_claim_id")
            .map(checked_uuid)
            .transpose()?;
        let relation_edge_id = row
            .get::<_, Option<Uuid>>("relation_edge_id")
            .map(checked_uuid)
            .transpose()?;
        let contract_version: i16 = row.get("validator_contract_version");
        let run = ClaimValidatorRunDto {
            validator_kind: nonempty(row.get("validator_kind"))?,
            validation_target_kind: nonempty(row.get("validation_target_kind"))?,
            contract_version: u16::try_from(contract_version)
                .map_err(|_| InspectorReadError::InvalidStoredState)?,
            validator_version: nonempty(row.get("validator_version"))?,
            verdict: nonempty(row.get("verdict"))?,
            reason_codes: row.get("reason_codes"),
            evaluated_at: exact_from_columns(&row, "evaluated_at_seconds", "evaluated_at_nanos")?,
            other_target_claim_id: None,
            relation_edge_id,
        };
        output
            .entry(target_claim_id)
            .or_default()
            .push(validator_run_for_focal_claim(
                &run,
                target_claim_id,
                second_target_claim_id,
                target_claim_id,
            )?);
        if let Some(second) = second_target_claim_id {
            output
                .entry(second)
                .or_default()
                .push(validator_run_for_focal_claim(
                    &run,
                    target_claim_id,
                    second_target_claim_id,
                    second,
                )?);
        }
    }
    Ok(output)
}

fn validator_run_for_focal_claim(
    run: &ClaimValidatorRunDto,
    target_claim_id: Uuid,
    second_target_claim_id: Option<Uuid>,
    focal_claim_id: Uuid,
) -> Result<ClaimValidatorRunDto, InspectorReadError> {
    let other_target_claim_id = match second_target_claim_id {
        None if focal_claim_id == target_claim_id => None,
        Some(second) if second != target_claim_id && focal_claim_id == target_claim_id => {
            Some(second)
        }
        Some(second) if second != target_claim_id && focal_claim_id == second => {
            Some(target_claim_id)
        }
        _ => return Err(InspectorReadError::InvalidStoredState),
    };
    let mut focal = run.clone();
    focal.other_target_claim_id = other_target_claim_id;
    Ok(focal)
}

#[allow(
    clippy::too_many_lines,
    reason = "the typed Claim DTO retains all canonical lineage fields"
)]
fn claim_dto(
    claim: &Claim,
    lineage: &[CanonicalV1LineageEntry],
    event_refs: &EventReferenceMap,
    selected_belief_id: Option<Uuid>,
    belief_links: &BeliefLinks,
    validator_runs: &BTreeMap<Uuid, Vec<ClaimValidatorRunDto>>,
    belief_ids_by_claim: &BTreeMap<Uuid, Vec<Uuid>>,
) -> Result<ClaimDto, InspectorReadError> {
    let claim_id = uuid_from_bytes(claim.claim_id().into_bytes());
    let proposition = claim.proposition();
    let provenance = claim.provenance();
    let scope = claim.scope();
    let source_event_id = uuid_from_bytes(provenance.source_event_id().into_bytes());
    let mut edges = Vec::new();
    let mut evidence_refs = Vec::<EvidenceRefDto>::new();
    for entry in lineage {
        match entry {
            CanonicalV1LineageEntry::Claim(edge)
                if edge.source_claim_id().as_bytes() == claim.claim_id().as_bytes()
                    || edge.target_claim_id().as_bytes() == claim.claim_id().as_bytes() =>
            {
                let outgoing = edge.source_claim_id().as_bytes() == claim.claim_id().as_bytes();
                let related = if outgoing {
                    edge.target_claim_id()
                } else {
                    edge.source_claim_id()
                };
                edges.push(ClaimEdgeDto {
                    edge_id: uuid_from_bytes(edge.edge_id().into_bytes()),
                    edge_type: edge.kind().as_str().to_owned(),
                    direction: if outgoing { "OUTGOING" } else { "INCOMING" }.to_owned(),
                    related_claim_id: Some(uuid_from_bytes(related.into_bytes())),
                });
            }
            CanonicalV1LineageEntry::Evidence(edge)
                if edge.claim_id().as_bytes() == claim.claim_id().as_bytes() =>
            {
                let reference = edge.evidence_reference();
                let key = (
                    uuid_from_bytes(reference.event_id().into_bytes()),
                    reference.reference_ordinal(),
                );
                let exact = event_refs
                    .get(&key)
                    .ok_or(InspectorReadError::InvalidStoredState)?;
                if !evidence_refs.iter().any(|value| {
                    value.event_id == exact.event_id
                        && value.reference_ordinal == exact.reference_ordinal
                }) {
                    evidence_refs.push(exact.clone());
                }
            }
            _ => {}
        }
    }
    let relationship_to_belief = if belief_links.supporting_claim_ids.contains(&claim_id) {
        "SUPPORTS"
    } else if belief_links.contradicting_claim_ids.contains(&claim_id) {
        "CONTRADICTS"
    } else if belief_links.unresolved_claim_ids.contains(&claim_id) {
        "UNRESOLVED"
    } else {
        "NOT_IN_SELECTED_BELIEF"
    };
    let dimensions = scope.dimensions();
    Ok(ClaimDto {
        claim_id,
        subject_entity_id: uuid_from_bytes(proposition.subject().into_bytes()),
        predicate: proposition.predicate().as_str().to_owned(),
        object: display_value(proposition.value(), None)?,
        valid_time: interval_dto(claim.valid_time())?,
        recorded_at: exact_timestamp_dto(claim.recorded_at().timestamp())?,
        source_event_id,
        proposed_by_actor_id: uuid_from_bytes(provenance.proposed_by_actor_id().into_bytes()),
        initial_confidence: claim.initial_confidence().get(),
        status: claim.status().as_str().to_owned(),
        relationship_to_belief: relationship_to_belief.to_owned(),
        scope: ScopeDto {
            tenant_id: uuid_from_bytes(scope.tenant_id().into_bytes()),
            site_id: uuid_from_bytes(scope.site_id().into_bytes()),
            organization_scope_id: dimensions
                .organization_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            household_scope_id: dimensions
                .household_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            user_scope_id: dimensions
                .user_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            robot_scope_id: dimensions
                .robot_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            task_scope_id: dimensions
                .task_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            purpose: scope.purpose().as_str().to_owned(),
            visibility_groups: scope
                .visibility_groups()
                .map(|value| value.as_str().to_owned())
                .collect(),
        },
        privacy_class: scope.privacy().as_str().to_owned(),
        versions: VersionsDto {
            contract: "1".to_owned(),
            proposer: format!(
                "{}/{}",
                provenance
                    .proposer()
                    .proposer_type()
                    .as_str()
                    .to_ascii_lowercase(),
                provenance.proposer().version().as_str()
            ),
        },
        edges,
        evidence_refs,
        validator_runs: validator_runs.get(&claim_id).cloned().unwrap_or_default(),
        affected_belief_ids: belief_ids_by_claim
            .get(&claim_id)
            .cloned()
            .or_else(|| selected_belief_id.map(|id| vec![id]))
            .unwrap_or_default(),
    })
}

fn interval_dto(
    value: engram_core::claim::WorldValidInterval,
) -> Result<TimeIntervalDto, InspectorReadError> {
    Ok(TimeIntervalDto {
        start: exact_timestamp_dto(value.start())?,
        end: value.end().map(exact_timestamp_dto).transpose()?,
    })
}

fn exact_timestamp_dto(value: ExactTimestamp) -> Result<ExactTime, InspectorReadError> {
    ExactTime::from_parts(
        value.seconds(),
        i32::try_from(value.nanos()).map_err(|_| InspectorReadError::InvalidStoredState)?,
    )
}

fn display_value(
    value: &ScalarValue,
    probability: Option<f64>,
) -> Result<DisplayValueDto, InspectorReadError> {
    let (kind, entity_id, display_value) = match value {
        ScalarValue::Entity(id) => ("ENTITY", Some(uuid_from_bytes(id.into_bytes())), None),
        ScalarValue::String(value) => ("STRING", None, Some(json!(value.as_str()))),
        ScalarValue::Integer(value) => ("INTEGER", None, Some(json!(value.to_string()))),
        ScalarValue::Float(value) => ("FLOAT", None, Some(json!(value.get()))),
        ScalarValue::Boolean(value) => ("BOOLEAN", None, Some(json!(value))),
        ScalarValue::Timestamp(value) => (
            "TIMESTAMP",
            None,
            Some(
                serde_json::to_value(exact_timestamp_dto(*value)?)
                    .map_err(|_| InspectorReadError::InvalidStoredState)?,
            ),
        ),
        ScalarValue::Duration(value) => (
            "DURATION",
            None,
            Some(json!({"seconds": value.seconds().to_string(), "nanos": value.nanos()})),
        ),
        ScalarValue::Json(value) => ("JSON", None, Some(protobuf_struct_json(value.as_struct())?)),
        ScalarValue::Bytes(value) => (
            "BYTES",
            None,
            Some(json!(
                base64::engine::general_purpose::STANDARD.encode(value.as_slice())
            )),
        ),
        ScalarValue::SpatialPose(_) => (
            "SPATIAL_POSE",
            None,
            Some(json!(
                base64::engine::general_purpose::STANDARD.encode(value.draft_protobuf_bytes())
            )),
        ),
        ScalarValue::Geometry(_) => (
            "GEOMETRY",
            None,
            Some(json!(
                base64::engine::general_purpose::STANDARD.encode(value.draft_protobuf_bytes())
            )),
        ),
    };
    Ok(DisplayValueDto {
        kind: kind.to_owned(),
        entity_id,
        display: None,
        value: display_value,
        probability,
    })
}

fn protobuf_struct_json(value: &prost_types::Struct) -> Result<Value, InspectorReadError> {
    let fields = value
        .fields
        .iter()
        .map(|(key, value)| Ok((key.clone(), protobuf_value_json(value)?)))
        .collect::<Result<serde_json::Map<_, _>, InspectorReadError>>()?;
    Ok(Value::Object(fields))
}

fn protobuf_value_json(value: &prost_types::Value) -> Result<Value, InspectorReadError> {
    use prost_types::value::Kind;
    match value.kind.as_ref() {
        Some(Kind::NullValue(0)) => Ok(Value::Null),
        Some(Kind::NumberValue(value)) if value.is_finite() => Ok(json!(value)),
        Some(Kind::StringValue(value)) => Ok(json!(value)),
        Some(Kind::BoolValue(value)) => Ok(json!(value)),
        Some(Kind::StructValue(value)) => protobuf_struct_json(value),
        Some(Kind::ListValue(value)) => value
            .values
            .iter()
            .map(protobuf_value_json)
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        _ => Err(InspectorReadError::InvalidStoredState),
    }
}

enum BeliefLookup {
    Entity(Uuid),
    Claim(Uuid),
    Belief(Uuid),
}

struct BeliefRow {
    belief_history_id: Uuid,
    belief_id: Uuid,
    subject_entity_id: Uuid,
    predicate: String,
    selected_value: Option<Value>,
    alternative_values: Vec<Value>,
    probability: f64,
    status: String,
    projection_version: String,
    adjudicator_version: String,
    projection_revision: i64,
    valid_time: TimeIntervalDto,
    evaluated_at: ExactTime,
    computed_at: ExactTime,
    recorded_at: ExactTime,
    scope: ScopeDto,
    privacy_class: String,
    independent_evidence_count: u32,
    validator_reason_codes: Vec<String>,
    validator_runs: Vec<ValidatorRunDto>,
    snapshot: Value,
}

fn require_unambiguous_belief(rows: &[BeliefRow]) -> Result<(), InspectorReadError> {
    require_unambiguous_ids(rows.iter().map(|row| row.belief_id))
}

fn require_unambiguous_ids(ids: impl IntoIterator<Item = Uuid>) -> Result<(), InspectorReadError> {
    let belief_ids = ids.into_iter().collect::<BTreeSet<_>>();
    if belief_ids.len() <= 1 {
        Ok(())
    } else {
        Err(InspectorReadError::Ambiguous)
    }
}

const fn focus_has_resource(kind: FocusKind, belief_present: bool) -> bool {
    !matches!(kind, FocusKind::Belief) || belief_present
}

#[allow(
    clippy::too_many_lines,
    reason = "one exact v1 projection supports three bounded focus keys"
)]
async fn load_belief_rows(
    transaction: &Transaction<'_>,
    lookup: BeliefLookup,
    query: &InspectorQuery,
) -> Result<Vec<BeliefRow>, InspectorReadError> {
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let columns = "history.belief_history_id, history.belief_id,
            history.tenant_id, history.site_id,
            history.belief_contract_version, history.subject_entity_id,
            history.predicate, history.selected_value, history.alternative_values,
            history.probability, history.status::text AS status,
            history.projection_version, history.adjudicator_version,
            history.projection_revision, history.valid_from_seconds,
            history.valid_from_nanos, history.valid_until_seconds,
            history.valid_until_nanos, history.evaluated_at_seconds,
            history.evaluated_at_nanos, history.computed_at_seconds,
            history.computed_at_nanos, history.recorded_at_seconds,
            history.recorded_at_nanos, history.organization_scope_id,
            history.household_scope_id, history.user_scope_id,
            history.robot_scope_id, history.task_scope_id,
            history.purpose_scope, history.visibility_groups,
            history.privacy_class::text AS privacy_class,
            history.projection_profile, history.independent_evidence_count,
            ARRAY(
                SELECT DISTINCT reason
                FROM engram.belief_history_validator_snapshots AS validator,
                     unnest(validator.reason_codes) AS reason
                WHERE validator.belief_history_id = history.belief_history_id
                  AND validator.belief_contract_version = 1
                ORDER BY reason
            ) AS validator_reason_codes,
            COALESCE((
                SELECT jsonb_agg(jsonb_build_object(
                    'validator_kind', validator.validator_kind,
                    'contract_version', validator.validator_contract_version,
                    'validator_version', validator.validator_version,
                    'verdict', validator.verdict,
                    'reason_codes', validator.reason_codes,
                    'validation_target_sha256', encode(validator.validation_target_sha256, 'hex'),
                    'canonical_result_sha256', encode(validator.canonical_result_sha256, 'hex'),
                    'validator_input_sha256', encode(validator.validator_input_sha256, 'hex')
                ) ORDER BY validator.validator_kind, validator.validation_target_sha256)
                FROM engram.belief_history_validator_snapshots AS validator
                WHERE validator.belief_history_id = history.belief_history_id
                  AND validator.belief_contract_version = 1
            ), '[]'::jsonb) AS validator_runs,
            history.expected_validator_snapshot_count,
            history.snapshot,
            history.canonical_v1_sha256 = public.digest(history.canonical_v1_bytes, 'sha256')
                AS canonical_valid,
            history.projection_output_sha256 = history.canonical_v1_sha256
                AS projection_output_valid,
            history.stable_belief_key_sha256 = public.digest(
                history.stable_belief_key_bytes, 'sha256'
            ) AS stable_key_valid";
    let temporal = "AND ($2::bigint IS NULL OR
            (history.recorded_at_seconds, history.recorded_at_nanos) <= ($2, $3))";
    let (sql, parameter) = match lookup {
        BeliefLookup::Entity(id) => (
            format!(
                "SELECT {columns}
                 FROM engram.belief_history AS history
                 WHERE history.tenant_id = engram.current_tenant_id()
                   AND history.site_id = engram.current_site_id()
                   AND history.subject_entity_id = $1
                   AND history.predicate = 'owned_by'
                   AND history.projection_profile = 'OWNED_BY_V1'
                   {temporal}
                 ORDER BY history.recorded_at_seconds, history.recorded_at_nanos,
                          history.belief_id, history.projection_revision
                 LIMIT $4"
            ),
            id,
        ),
        BeliefLookup::Belief(id) => (
            format!(
                "SELECT {columns}
                 FROM engram.belief_history AS history
                 WHERE history.tenant_id = engram.current_tenant_id()
                   AND history.site_id = engram.current_site_id()
                   AND history.belief_id = $1
                   AND history.predicate = 'owned_by'
                   AND history.projection_profile = 'OWNED_BY_V1'
                   {temporal}
                 ORDER BY history.recorded_at_seconds, history.recorded_at_nanos,
                          history.projection_revision
                 LIMIT $4"
            ),
            id,
        ),
        BeliefLookup::Claim(id) => (
            format!(
                "SELECT {columns}
                 FROM engram.belief_history AS history
                 WHERE history.tenant_id = engram.current_tenant_id()
                   AND history.site_id = engram.current_site_id()
                   AND EXISTS (
                        SELECT 1
                        FROM engram.belief_history_replay_claims AS replay
                        WHERE replay.tenant_id = history.tenant_id
                          AND replay.site_id = history.site_id
                          AND replay.belief_history_id = history.belief_history_id
                          AND replay.claim_id = $1
                          AND replay.belief_contract_version = 1
                          AND replay.claim_contract_version = 1
                   )
                   AND history.predicate = 'owned_by'
                   AND history.projection_profile = 'OWNED_BY_V1'
                   {temporal}
                 ORDER BY history.recorded_at_seconds, history.recorded_at_nanos,
                          history.belief_id, history.projection_revision
                 LIMIT $4"
            ),
            id,
        ),
    };
    let rows = transaction
        .query(
            &sql,
            &[
                &parameter,
                &recorded_seconds,
                &recorded_nanos,
                &(MAX_BELIEF_REVISIONS + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_BELIEF_REVISIONS)?;
    rows.iter().map(belief_row).collect()
}

fn belief_row(row: &Row) -> Result<BeliefRow, InspectorReadError> {
    let belief_history_id: Uuid = row.get("belief_history_id");
    let belief_id: Uuid = row.get("belief_id");
    let contract: i16 = row.get("belief_contract_version");
    if contract != 1 || belief_history_id.get_version_num() != 7 || belief_id.get_version_num() != 7
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let subject_entity_id: Uuid = row
        .try_get::<_, Option<Uuid>>("subject_entity_id")
        .map_err(|_| InspectorReadError::InvalidStoredState)?
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let projection_revision: i64 = row.get("projection_revision");
    let probability: f64 = row.get("probability");
    let purpose_scope: Vec<String> = row.get("purpose_scope");
    let alternative_values = row
        .get::<_, Value>("alternative_values")
        .as_array()
        .cloned()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let independent_evidence_count: i64 = row.get("independent_evidence_count");
    let validator_runs: Vec<ValidatorRunDto> = serde_json::from_value(row.get("validator_runs"))
        .map_err(|_| InspectorReadError::InvalidStoredState)?;
    let expected_validator_snapshot_count: i32 = row.get("expected_validator_snapshot_count");
    if [belief_history_id, belief_id, subject_entity_id]
        .iter()
        .any(|id| id.get_version_num() != 7)
        || projection_revision <= 0
        || !probability.is_finite()
        || !(0.0..=1.0).contains(&probability)
        || purpose_scope.len() != 1
        || row.get::<_, String>("projection_profile") != "OWNED_BY_V1"
        || !row.get::<_, bool>("canonical_valid")
        || !row.get::<_, bool>("projection_output_valid")
        || !row.get::<_, bool>("stable_key_valid")
        || usize::try_from(expected_validator_snapshot_count).ok() != Some(validator_runs.len())
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let status = nonempty(row.get("status"))?;
    let selected_value: Option<Value> = row.get("selected_value");
    if (status == "UNKNOWN" && (selected_value.is_some() || !alternative_values.is_empty()))
        || (status == "DISPUTED" && (selected_value.is_some() || alternative_values.len() < 2))
        || (!matches!(status.as_str(), "UNKNOWN" | "DISPUTED") && selected_value.is_none())
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let valid_time = exact_interval_from_columns(
        row,
        "valid_from_seconds",
        "valid_from_nanos",
        "valid_until_seconds",
        "valid_until_nanos",
    )?;
    let scope = ScopeDto {
        tenant_id: row.get("tenant_id"),
        site_id: row.get("site_id"),
        organization_scope_id: row.get("organization_scope_id"),
        household_scope_id: row.get("household_scope_id"),
        user_scope_id: row.get("user_scope_id"),
        robot_scope_id: row.get("robot_scope_id"),
        task_scope_id: row.get("task_scope_id"),
        purpose: purpose_scope[0].clone(),
        visibility_groups: row.get("visibility_groups"),
    };
    Ok(BeliefRow {
        belief_history_id,
        belief_id,
        subject_entity_id,
        predicate: nonempty(row.get("predicate"))?,
        selected_value,
        alternative_values,
        probability,
        status,
        projection_version: nonempty(row.get("projection_version"))?,
        adjudicator_version: nonempty(row.get("adjudicator_version"))?,
        projection_revision,
        valid_time,
        evaluated_at: exact_from_columns(row, "evaluated_at_seconds", "evaluated_at_nanos")?,
        computed_at: exact_from_columns(row, "computed_at_seconds", "computed_at_nanos")?,
        recorded_at: exact_from_columns(row, "recorded_at_seconds", "recorded_at_nanos")?,
        scope,
        privacy_class: nonempty(row.get("privacy_class"))?,
        independent_evidence_count: u32::try_from(independent_evidence_count)
            .map_err(|_| InspectorReadError::InvalidStoredState)?,
        validator_reason_codes: row.get("validator_reason_codes"),
        validator_runs,
        snapshot: row.get("snapshot"),
    })
}

fn exact_from_columns(
    row: &Row,
    seconds: &str,
    nanos: &str,
) -> Result<ExactTime, InspectorReadError> {
    ExactTime::from_parts(row.get(seconds), row.get(nanos))
}

fn exact_interval_from_columns(
    row: &Row,
    from_seconds: &str,
    from_nanos: &str,
    until_seconds: &str,
    until_nanos: &str,
) -> Result<TimeIntervalDto, InspectorReadError> {
    let start = ExactTime::from_parts(row.get(from_seconds), row.get(from_nanos))?;
    let end_seconds: Option<i64> = row.get(until_seconds);
    let end_nanos: Option<i32> = row.get(until_nanos);
    let end = match (end_seconds, end_nanos) {
        (None, None) => None,
        (Some(seconds), Some(nanos)) => Some(ExactTime::from_parts(seconds, nanos)?),
        _ => return Err(InspectorReadError::InvalidStoredState),
    };
    if end.as_ref().is_some_and(|value| {
        value
            .parts()
            .ok()
            .zip(start.parts().ok())
            .is_none_or(|(end, start)| end <= start)
    }) {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(TimeIntervalDto { start, end })
}

#[allow(
    clippy::struct_field_names,
    reason = "claim and edge ID sets are intentionally explicit"
)]
#[derive(Clone, Default)]
struct BeliefLinks {
    supporting_claim_ids: BTreeSet<Uuid>,
    contradicting_claim_ids: BTreeSet<Uuid>,
    unresolved_claim_ids: BTreeSet<Uuid>,
    claim_edge_ids: BTreeSet<Uuid>,
    replay_claim_ids: BTreeSet<Uuid>,
    replay_edge_ids: BTreeSet<Uuid>,
}

#[allow(
    clippy::too_many_lines,
    reason = "all normalized and replay lineage tables are bounded and cross-checked per revision"
)]
async fn load_belief_links_for_rows(
    transaction: &Transaction<'_>,
    beliefs: &[BeliefRow],
) -> Result<BTreeMap<Uuid, BeliefLinks>, InspectorReadError> {
    if beliefs.is_empty() {
        return Ok(BTreeMap::new());
    }
    let history_ids = beliefs
        .iter()
        .map(|belief| belief.belief_history_id)
        .collect::<Vec<_>>();
    let mut output = BTreeMap::new();
    for history_id in &history_ids {
        if output.insert(*history_id, BeliefLinks::default()).is_some() {
            return Err(InspectorReadError::InvalidStoredState);
        }
    }
    let claim_rows = transaction
        .query(
            "SELECT belief_history_id, claim_id, relationship::text AS relationship
             FROM engram.belief_history_claims
             WHERE belief_history_id = ANY($1) AND belief_contract_version = 1
             ORDER BY belief_history_id, claim_id, relationship
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_CLAIM_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&claim_rows, MAX_HISTORY_CLAIM_LINKS)?;
    let unresolved_rows = transaction
        .query(
            "SELECT belief_history_id, claim_id
             FROM engram.belief_history_unresolved_claims
             WHERE belief_history_id = ANY($1) AND belief_contract_version = 1
             ORDER BY belief_history_id, claim_id
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_CLAIM_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&unresolved_rows, MAX_HISTORY_CLAIM_LINKS)?;
    let edge_rows = transaction
        .query(
            "SELECT belief_history_id, edge_id
             FROM engram.belief_history_claim_edges
             WHERE belief_history_id = ANY($1) AND belief_contract_version = 1
             ORDER BY belief_history_id, edge_id
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_EDGE_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&edge_rows, MAX_HISTORY_EDGE_LINKS)?;
    let replay_claim_rows = transaction
        .query(
            "SELECT belief_history_id, claim_id
             FROM engram.belief_history_replay_claims
             WHERE belief_history_id = ANY($1)
               AND belief_contract_version = 1 AND claim_contract_version = 1
             ORDER BY belief_history_id, claim_id
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_CLAIM_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&replay_claim_rows, MAX_HISTORY_CLAIM_LINKS)?;
    let replay_edge_rows = transaction
        .query(
            "SELECT belief_history_id, edge_id
             FROM engram.belief_history_replay_claim_edges
             WHERE belief_history_id = ANY($1)
               AND belief_contract_version = 1
               AND claim_edge_contract_version = 1
             ORDER BY belief_history_id, edge_id
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_EDGE_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&replay_edge_rows, MAX_HISTORY_EDGE_LINKS)?;

    for row in claim_rows {
        let links = links_for_row(&mut output, &row)?;
        let claim_id = checked_uuid(row.get("claim_id"))?;
        match row.get::<_, String>("relationship").as_str() {
            "SUPPORTS" => links.supporting_claim_ids.insert(claim_id),
            "CONTRADICTS" => links.contradicting_claim_ids.insert(claim_id),
            _ => return Err(InspectorReadError::InvalidStoredState),
        };
    }
    for row in unresolved_rows {
        links_for_row(&mut output, &row)?
            .unresolved_claim_ids
            .insert(checked_uuid(row.get("claim_id"))?);
    }
    for row in edge_rows {
        links_for_row(&mut output, &row)?
            .claim_edge_ids
            .insert(checked_uuid(row.get("edge_id"))?);
    }
    for row in replay_claim_rows {
        links_for_row(&mut output, &row)?
            .replay_claim_ids
            .insert(checked_uuid(row.get("claim_id"))?);
    }
    for row in replay_edge_rows {
        links_for_row(&mut output, &row)?
            .replay_edge_ids
            .insert(checked_uuid(row.get("edge_id"))?);
    }
    for links in output.values() {
        validate_belief_links(links)?;
    }
    Ok(output)
}

fn links_for_row<'a>(
    links: &'a mut BTreeMap<Uuid, BeliefLinks>,
    row: &Row,
) -> Result<&'a mut BeliefLinks, InspectorReadError> {
    let history_id = checked_uuid(row.get("belief_history_id"))?;
    links
        .get_mut(&history_id)
        .ok_or(InspectorReadError::InvalidStoredState)
}

fn validate_belief_links(links: &BeliefLinks) -> Result<(), InspectorReadError> {
    if !links
        .supporting_claim_ids
        .is_subset(&links.replay_claim_ids)
        || !links
            .contradicting_claim_ids
            .is_subset(&links.replay_claim_ids)
        || !links
            .unresolved_claim_ids
            .is_subset(&links.replay_claim_ids)
        || !links.claim_edge_ids.is_subset(&links.replay_edge_ids)
    {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(())
    }
}

fn checked_uuid(value: Uuid) -> Result<Uuid, InspectorReadError> {
    if value.get_version_num() == 7 {
        Ok(value)
    } else {
        Err(InspectorReadError::InvalidStoredState)
    }
}

#[derive(Clone, Debug)]
struct BeliefSegment {
    selected_value: Option<DisplayValueDto>,
    alternative_values: Vec<DisplayValueDto>,
    probability: f64,
    status: String,
    valid_time: TimeIntervalDto,
    projection_version: String,
    adjudicator_version: String,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    unresolved_claim_ids: Vec<Uuid>,
    claim_edge_ids: Vec<Uuid>,
    evidence_keys: Vec<(Uuid, u32)>,
}

type BeliefDtoBundle = (Option<BeliefDto>, Vec<BeliefHistoryDto>, Vec<ConflictDto>);

#[allow(
    clippy::too_many_lines,
    reason = "current, history, and conflicts share one validated segment parse"
)]
fn belief_dtos(
    selected_row: &BeliefRow,
    rows: &[BeliefRow],
    links_by_history: &BTreeMap<Uuid, BeliefLinks>,
    event_refs: &EventReferenceMap,
    query: &InspectorQuery,
) -> Result<BeliefDtoBundle, InspectorReadError> {
    let links = links_by_history
        .get(&selected_row.belief_history_id)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    validate_belief_scope(&selected_row.scope)?;
    let current_json = selected_row
        .snapshot
        .get("current")
        .ok_or(InspectorReadError::InvalidStoredState)?;
    validate_snapshot_header(selected_row)?;
    let current = belief_segment(current_json)?;
    validate_current_projection(selected_row, &current, links)?;
    let mut candidates = vec![current_json];
    if let Some(history) = selected_row
        .snapshot
        .get("history")
        .and_then(Value::as_array)
    {
        candidates.extend(history);
    } else {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let active = select_belief_segment(&candidates, query.world_at.as_ref())?;

    let mut previous = None;
    let mut history = Vec::new();
    for row in rows
        .iter()
        .filter(|row| row.belief_id == selected_row.belief_id)
    {
        validate_snapshot_header(row)?;
        let segment = belief_segment(
            row.snapshot
                .get("current")
                .ok_or(InspectorReadError::InvalidStoredState)?,
        )?;
        let row_links = links_by_history
            .get(&row.belief_history_id)
            .ok_or(InspectorReadError::InvalidStoredState)?;
        validate_current_projection(row, &segment, row_links)?;
        let mut change_reason_codes = row.validator_reason_codes.clone();
        for reason in structural_change_reasons(previous.as_ref(), &segment)? {
            if !change_reason_codes.contains(&reason) {
                change_reason_codes.push(reason);
            }
        }
        history.push(BeliefHistoryDto {
            belief_history_id: row.belief_history_id,
            projection_revision: row.projection_revision.to_string(),
            selected_value: segment.selected_value.clone(),
            alternative_values: segment.alternative_values.clone(),
            probability: segment.probability,
            status: segment.status.clone(),
            valid_time: segment.valid_time.clone(),
            evaluated_at: row.evaluated_at.clone(),
            computed_at: row.computed_at.clone(),
            recorded_at: row.recorded_at.clone(),
            versions: BeliefVersionsDto {
                projection: segment.projection_version.clone(),
                adjudicator: segment.adjudicator_version.clone(),
            },
            supporting_claim_ids: segment.supporting_claim_ids.clone(),
            contradicting_claim_ids: segment.contradicting_claim_ids.clone(),
            unresolved_claim_ids: segment.unresolved_claim_ids.clone(),
            validator_runs: row.validator_runs.clone(),
            change_reason_codes,
        });
        previous = Some(segment);
    }

    let Some(active) = active else {
        return Ok((None, history, Vec::new()));
    };
    ensure_segment_in_replay(&active, links)?;
    let evidence_refs = active
        .evidence_keys
        .iter()
        .map(|key| {
            event_refs
                .get(key)
                .cloned()
                .ok_or(InspectorReadError::InvalidStoredState)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let dominant_evidence_roots = evidence_refs
        .iter()
        .map(|reference| reference.event_id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let conflicts = if active.status == "DISPUTED" {
        vec![ConflictDto {
            belief_id: selected_row.belief_id,
            status: "UNRESOLVED".to_owned(),
            summary: "Canonical DISPUTED alternatives remain unresolved.".to_owned(),
            alternative_values: active.alternative_values.clone(),
            contradicting_claim_ids: active.contradicting_claim_ids.clone(),
            unresolved_claim_ids: active.unresolved_claim_ids.clone(),
        }]
    } else {
        Vec::new()
    };
    let belief = BeliefDto {
        belief_id: selected_row.belief_id,
        projection_revision: selected_row.projection_revision.to_string(),
        subject_entity_id: selected_row.subject_entity_id,
        predicate: selected_row.predicate.clone(),
        selected_value: active.selected_value,
        alternative_values: active.alternative_values,
        probability: active.probability,
        status: active.status,
        valid_time: active.valid_time,
        evaluated_at: selected_row.evaluated_at.clone(),
        computed_at: selected_row.computed_at.clone(),
        versions: BeliefVersionsDto {
            projection: active.projection_version,
            adjudicator: active.adjudicator_version,
        },
        scope: selected_row.scope.clone(),
        privacy_class: selected_row.privacy_class.clone(),
        supporting_claim_ids: active.supporting_claim_ids,
        contradicting_claim_ids: active.contradicting_claim_ids,
        unresolved_claim_ids: active.unresolved_claim_ids,
        claim_edge_ids: active.claim_edge_ids,
        independent_evidence_count: selected_row.independent_evidence_count,
        dominant_evidence_roots,
        evidence_refs,
    };
    Ok((Some(belief), history, conflicts))
}

fn select_belief_segment(
    candidates: &[&Value],
    world_at: Option<&ExactTime>,
) -> Result<Option<BeliefSegment>, InspectorReadError> {
    let segments = candidates
        .iter()
        .map(|value| belief_segment(value))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(world_at) = world_at else {
        return Ok(segments.into_iter().next());
    };
    let mut matching = segments
        .into_iter()
        .filter(|segment| interval_contains(&segment.valid_time, world_at))
        .collect::<Vec<_>>();
    if matching.len() > 1 {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(matching.pop())
    }
}

fn structural_change_reasons(
    previous: Option<&BeliefSegment>,
    current: &BeliefSegment,
) -> Result<Vec<String>, InspectorReadError> {
    let Some(previous) = previous else {
        return Ok(vec!["INITIAL_PROJECTION".to_owned()]);
    };
    let mut reasons = Vec::new();
    if previous.status != current.status {
        reasons.push("STATUS_CHANGED".to_owned());
    }
    if previous.probability.to_bits() != current.probability.to_bits() {
        reasons.push("PROBABILITY_CHANGED".to_owned());
    }
    if serde_json::to_value(&previous.selected_value)
        .map_err(|_| InspectorReadError::InvalidStoredState)?
        != serde_json::to_value(&current.selected_value)
            .map_err(|_| InspectorReadError::InvalidStoredState)?
    {
        reasons.push("SELECTED_VALUE_CHANGED".to_owned());
    }
    if serde_json::to_value(&previous.alternative_values)
        .map_err(|_| InspectorReadError::InvalidStoredState)?
        != serde_json::to_value(&current.alternative_values)
            .map_err(|_| InspectorReadError::InvalidStoredState)?
    {
        reasons.push("ALTERNATIVES_CHANGED".to_owned());
    }
    if previous.valid_time.start.parts()? != current.valid_time.start.parts()?
        || previous
            .valid_time
            .end
            .as_ref()
            .map(ExactTime::parts)
            .transpose()?
            != current
                .valid_time
                .end
                .as_ref()
                .map(ExactTime::parts)
                .transpose()?
    {
        reasons.push("VALID_TIME_CHANGED".to_owned());
    }
    if previous.supporting_claim_ids != current.supporting_claim_ids
        || previous.contradicting_claim_ids != current.contradicting_claim_ids
        || previous.unresolved_claim_ids != current.unresolved_claim_ids
        || previous.claim_edge_ids != current.claim_edge_ids
    {
        reasons.push("LINEAGE_CHANGED".to_owned());
    }
    if reasons.is_empty() {
        reasons.push("RECOMPUTED_EQUIVALENT_PROJECTION".to_owned());
    }
    Ok(reasons)
}

fn validate_belief_scope(scope: &ScopeDto) -> Result<(), InspectorReadError> {
    if scope.tenant_id.get_version_num() != 7
        || scope.site_id.get_version_num() != 7
        || scope.purpose.trim().is_empty()
        || [
            scope.organization_scope_id,
            scope.household_scope_id,
            scope.user_scope_id,
            scope.robot_scope_id,
            scope.task_scope_id,
        ]
        .into_iter()
        .flatten()
        .any(|id| id.get_version_num() != 7)
    {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(())
    }
}

fn validate_snapshot_header(row: &BeliefRow) -> Result<(), InspectorReadError> {
    let snapshot = row
        .snapshot
        .as_object()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let target = snapshot
        .get("target")
        .and_then(Value::as_object)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    if snapshot
        .get("belief_contract_version")
        .and_then(Value::as_i64)
        != Some(1)
        || target.get("subject_entity_id").and_then(Value::as_str)
            != Some(row.subject_entity_id.hyphenated().to_string().as_str())
        || target.get("predicate").and_then(Value::as_str) != Some(row.predicate.as_str())
        || row.predicate != "owned_by"
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(())
}

fn validate_current_projection(
    row: &BeliefRow,
    current: &BeliefSegment,
    links: &BeliefLinks,
) -> Result<(), InspectorReadError> {
    let selected = row
        .selected_value
        .as_ref()
        .map(belief_display_value)
        .transpose()?;
    let alternatives = row
        .alternative_values
        .iter()
        .map(belief_display_value)
        .collect::<Result<Vec<_>, _>>()?;
    if serde_json::to_value(&selected).ok() != serde_json::to_value(&current.selected_value).ok()
        || serde_json::to_value(&alternatives).ok()
            != serde_json::to_value(&current.alternative_values).ok()
        || current.status != row.status
        || current.probability.to_bits() != row.probability.to_bits()
        || current.valid_time.start.parts()? != row.valid_time.start.parts()?
        || current
            .valid_time
            .end
            .as_ref()
            .map(ExactTime::parts)
            .transpose()?
            != row
                .valid_time
                .end
                .as_ref()
                .map(ExactTime::parts)
                .transpose()?
        || current.projection_version != row.projection_version
        || current.adjudicator_version != row.adjudicator_version
        || current
            .supporting_claim_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != links.supporting_claim_ids
        || current
            .contradicting_claim_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != links.contradicting_claim_ids
        || current
            .unresolved_claim_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != links.unresolved_claim_ids
        || current
            .claim_edge_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != links.claim_edge_ids
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(())
}

fn ensure_segment_in_replay(
    segment: &BeliefSegment,
    links: &BeliefLinks,
) -> Result<(), InspectorReadError> {
    let claims = segment
        .supporting_claim_ids
        .iter()
        .chain(&segment.contradicting_claim_ids)
        .chain(&segment.unresolved_claim_ids);
    if claims
        .clone()
        .any(|id| !links.replay_claim_ids.contains(id))
        || segment
            .claim_edge_ids
            .iter()
            .any(|id| !links.replay_edge_ids.contains(id))
    {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(())
    }
}

fn belief_segment(value: &Value) -> Result<BeliefSegment, InspectorReadError> {
    let object = value
        .as_object()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let selected_value = object
        .get("selected_value")
        .filter(|value| !value.is_null())
        .map(belief_display_value)
        .transpose()?;
    let alternative_values = object
        .get("alternative_values")
        .and_then(Value::as_array)
        .ok_or(InspectorReadError::InvalidStoredState)?
        .iter()
        .map(belief_display_value)
        .collect::<Result<Vec<_>, _>>()?;
    let probability = object
        .get("probability")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let status = object
        .get("status")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    if (status == "UNKNOWN" && (selected_value.is_some() || !alternative_values.is_empty()))
        || (status == "DISPUTED" && (selected_value.is_some() || alternative_values.len() < 2))
        || (!matches!(status.as_str(), "UNKNOWN" | "DISPUTED") && selected_value.is_none())
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let valid_time = interval_from_json(
        object
            .get("valid_time")
            .ok_or(InspectorReadError::InvalidStoredState)?,
    )?;
    let lineage = object
        .get("lineage")
        .and_then(Value::as_object)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let claim_edge_ids = lineage
        .get("claim_relations")
        .and_then(Value::as_array)
        .ok_or(InspectorReadError::InvalidStoredState)?
        .iter()
        .chain(
            lineage
                .get("evidence_relations")
                .and_then(Value::as_array)
                .ok_or(InspectorReadError::InvalidStoredState)?
                .iter(),
        )
        .map(|value| json_uuid(value, "edge_id"))
        .collect::<Result<Vec<_>, _>>()?;
    let evidence_keys = lineage
        .get("evidence_relations")
        .and_then(Value::as_array)
        .ok_or(InspectorReadError::InvalidStoredState)?
        .iter()
        .map(|value| {
            let event_id = json_uuid(value, "event_id")?;
            let ordinal = value
                .get("reference_ordinal")
                .and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(InspectorReadError::InvalidStoredState)?;
            Ok((event_id, ordinal))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(BeliefSegment {
        selected_value,
        alternative_values,
        probability,
        status,
        valid_time,
        projection_version: object
            .get("projection_version")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(InspectorReadError::InvalidStoredState)?,
        adjudicator_version: object
            .get("adjudicator_version")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(InspectorReadError::InvalidStoredState)?,
        supporting_claim_ids: json_uuid_array(lineage, "supporting_claim_ids")?,
        contradicting_claim_ids: json_uuid_array(lineage, "contradicting_claim_ids")?,
        unresolved_claim_ids: json_uuid_array(lineage, "unresolved_claim_ids")?,
        claim_edge_ids,
        evidence_keys,
    })
}

fn belief_display_value(value: &Value) -> Result<DisplayValueDto, InspectorReadError> {
    let entity_id = json_uuid(value, "entity_id")?;
    Ok(DisplayValueDto {
        kind: "ENTITY".to_owned(),
        entity_id: Some(entity_id),
        display: None,
        value: None,
        probability: None,
    })
}

fn interval_from_json(value: &Value) -> Result<TimeIntervalDto, InspectorReadError> {
    let start = exact_time_from_json(
        value
            .get("start")
            .ok_or(InspectorReadError::InvalidStoredState)?,
    )?;
    let end = value
        .get("end")
        .filter(|value| !value.is_null())
        .map(exact_time_from_json)
        .transpose()?;
    Ok(TimeIntervalDto { start, end })
}

fn exact_time_from_json(value: &Value) -> Result<ExactTime, InspectorReadError> {
    let seconds = value
        .get("seconds")
        .and_then(Value::as_i64)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let nanos = value
        .get("nanos")
        .and_then(Value::as_u64)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or(InspectorReadError::InvalidStoredState)?;
    ExactTime::from_parts(seconds, nanos)
}

fn json_uuid(value: &Value, name: &str) -> Result<Uuid, InspectorReadError> {
    value
        .get(name)
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .and_then(|value| (value.get_version_num() == 7).then_some(value))
        .ok_or(InspectorReadError::InvalidStoredState)
}

fn json_uuid_array(
    object: &serde_json::Map<String, Value>,
    name: &str,
) -> Result<Vec<Uuid>, InspectorReadError> {
    let values = object
        .get(name)
        .and_then(Value::as_array)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let output = values
        .iter()
        .map(|value| {
            value
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .and_then(|value| (value.get_version_num() == 7).then_some(value))
                .ok_or(InspectorReadError::InvalidStoredState)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if output.iter().copied().collect::<BTreeSet<_>>().len() != output.len() {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(output)
}

fn interval_contains(interval: &TimeIntervalDto, value: &ExactTime) -> bool {
    let Ok(value) = value.parts() else {
        return false;
    };
    let Ok(start) = interval.start.parts() else {
        return false;
    };
    time_at_or_before(start, value)
        && interval
            .end
            .as_ref()
            .and_then(|end| end.parts().ok())
            .is_none_or(|end| value < end)
}

const fn time_at_or_before(left: (i64, i32), right: (i64, i32)) -> bool {
    left.0 < right.0 || (left.0 == right.0 && left.1 <= right.1)
}

async fn load_corrections(
    transaction: &Transaction<'_>,
    claim_ids: &[Uuid],
    query: &InspectorQuery,
    belief_links: &BeliefLinks,
) -> Result<Vec<CorrectionDto>, InspectorReadError> {
    if claim_ids.is_empty() {
        return Ok(Vec::new());
    }
    let recorded_as_of = query
        .recorded_as_of
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let rows = transaction
        .query(
            "SELECT audit.correction_event_id, audit.target_claim_id,
                    audit.new_claim_id, audit.corrects_edge_id,
                    audit.evidence_edge_id, audit.actor_id, audit.accepted_at,
                    admission.event_id IS NOT NULL AS admitted
             FROM engram.memory_correction_audit AS audit
             LEFT JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = audit.tenant_id
              AND admission.site_id = audit.site_id
              AND admission.event_id = audit.correction_event_id
             WHERE (audit.target_claim_id = ANY($1) OR audit.new_claim_id = ANY($1))
               AND ($2::timestamptz IS NULL OR audit.accepted_at <= $2)
             ORDER BY audit.accepted_at, audit.correction_event_id
             LIMIT $3",
            &[&claim_ids, &recorded_as_of, &(MAX_ENTITY_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_ENTITY_LINKS)?;
    rows.iter()
        .map(|row| {
            if !row.get::<_, bool>("admitted") {
                return Err(InspectorReadError::InvalidStoredState);
            }
            let new_claim_id = checked_uuid(row.get("new_claim_id"))?;
            let corrects_edge_id = checked_uuid(row.get("corrects_edge_id"))?;
            Ok(CorrectionDto {
                correction_event_id: checked_uuid(row.get("correction_event_id"))?,
                target_claim_id: checked_uuid(row.get("target_claim_id"))?,
                new_claim_id,
                corrects_edge_id,
                evidence_edge_id: row
                    .get::<_, Option<Uuid>>("evidence_edge_id")
                    .map(checked_uuid)
                    .transpose()?,
                actor_id: checked_uuid(row.get("actor_id"))?,
                accepted_at: ExactTime::from_database(row.get("accepted_at"))?,
                propagation_state: correction_propagation_state(
                    new_claim_id,
                    corrects_edge_id,
                    belief_links,
                )
                .to_owned(),
            })
        })
        .collect()
}

fn correction_propagation_state(
    new_claim_id: Uuid,
    corrects_edge_id: Uuid,
    belief_links: &BeliefLinks,
) -> &'static str {
    if belief_links.replay_claim_ids.contains(&new_claim_id)
        && belief_links.replay_edge_ids.contains(&corrects_edge_id)
    {
        "PROJECTED"
    } else {
        "ACCEPTED_PENDING_PROJECTION"
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InspectorReadError {
    Database,
    InvalidStoredState,
    ResourceLimit,
    SyncResourceLimit,
    Ambiguous,
}

#[cfg(test)]
#[derive(Clone)]
struct FixtureInspectorData {
    envelope: InspectorEnvelope,
    events: Vec<(Uuid, EventJson, Arc<[u8]>)>,
    robot_history: Option<RobotManifestHistory>,
    sync_entries: Vec<SyncRobotIndexEntry>,
    sync_list_calls: Arc<AtomicUsize>,
}

#[cfg(test)]
impl InspectorData for FixtureInspectorData {
    fn read_world(&self, _request: InspectorWorldRequest) -> WorldReadFuture<'_> {
        Box::pin(async { Err(world::InspectorWorldError::OwnerUnavailable) })
    }
    fn read(&self, request: InspectorRequest) -> ReadFuture<'_> {
        let envelope = self.envelope.clone().for_request(request);
        Box::pin(async move { Ok(Some(envelope)) })
    }

    fn read_event(&self, event_id: Uuid) -> EventReadFuture<'_> {
        let event = self
            .events
            .iter()
            .find(|(stored_event_id, _, _)| *stored_event_id == event_id)
            .cloned()
            .map(|(_, event, exact_event_wire)| EventDetailEnvelope {
                contract_version: EVENT_DETAIL_CONTRACT_VERSION,
                authority_evaluated: false,
                access_profile: ACCESS_PROFILE,
                rerun_available: false,
                event,
                exact_event_wire,
            });
        Box::pin(async move { Ok(event) })
    }

    fn list_entities(&self) -> EntityListFuture<'_> {
        let entity = &self.envelope.entity;
        let entry = match (&entity.entity_type, &entity.status) {
            (Some(entity_type), Some(status)) => Ok(EntityIndexEntry {
                entity_id: entity.entity_id,
                entity_type: entity_type.clone(),
                status: status.clone(),
                merge_target_entity_id: None,
                privacy_scope: entity.privacy_scope.clone(),
            }),
            _ => Err(InspectorReadError::InvalidStoredState),
        };
        Box::pin(async move { entry.map(|value| vec![value]) })
    }

    fn list_robots(&self) -> RobotListFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn get_robot_manifest_history(&self, robot_id: Uuid) -> RobotHistoryFuture<'_> {
        let history = self
            .robot_history
            .clone()
            .filter(|history| history.robot_id == robot_id);
        Box::pin(async move { Ok(history) })
    }

    fn list_sync(&self, _projection: SyncIndexProjection) -> SyncListFuture<'_> {
        self.sync_list_calls.fetch_add(1, Ordering::Relaxed);
        let entries = self.sync_entries.clone();
        Box::pin(async move { Ok(entries) })
    }

    fn get_sync_event_errors(
        &self,
        robot_id: Uuid,
        robot_boot_id: Uuid,
    ) -> SyncEventErrorsFuture<'_> {
        let value = if robot_id == Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap()
            && robot_boot_id == Uuid::parse_str("01989abc-0000-7000-8000-000000000006").unwrap()
        {
            fixture_sync_event_errors().map(Some)
        } else {
            Ok(None)
        };
        Box::pin(async move { value })
    }
}

#[cfg(test)]
fn fixture_event_wire(event_id: Uuid) -> Arc<[u8]> {
    let mut event = EventEnvelope::decode(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/golden_event.pb"
        ))
        .as_slice(),
    )
    .expect("golden fixture Event decodes");
    event.event_id = event_id.as_bytes().to_vec();
    let reference = event
        .evidence_refs
        .first()
        .cloned()
        .expect("golden fixture has Evidence");
    event.evidence_refs.push(reference);
    event.encode_to_vec().into()
}

#[cfg(test)]
fn fixture_sync_event_errors() -> Result<SyncEventErrorEnvelope, InspectorReadError> {
    Ok(SyncEventErrorEnvelope {
        contract_version: SYNC_EVENT_ERRORS_CONTRACT_VERSION,
        authority_evaluated: false,
        access_profile: ACCESS_PROFILE,
        receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
        observation_profile: "PERSISTED_HUB_EVENT_RESULT_REASONS_ONLY",
        window_profile: "LATEST_64_PERSISTED_ERROR_RESULTS",
        scope_interpretation: "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE",
        newest_first: true,
        robot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap(),
        robot_boot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000006").unwrap(),
        diagnosis: "CAUSES_FOUND",
        included_error_count: "3".to_owned(),
        more_errors_available: false,
        causes: vec![
            SyncEventErrorCauseDto {
                result_status: "REJECTED",
                reason_code: "SCOPE_MISMATCH",
                recent_occurrence_count: "2".to_owned(),
                latest_result_persisted_at: ExactTime::from_parts(1_700_000_010, 0)?,
            },
            SyncEventErrorCauseDto {
                result_status: "QUARANTINED",
                reason_code: "UNKNOWN_SCHEMA",
                recent_occurrence_count: "1".to_owned(),
                latest_result_persisted_at: ExactTime::from_parts(1_700_000_009, 0)?,
            },
        ],
    })
}

struct InspectorHttpError {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
    retryable: bool,
    recovery: &'static str,
}

impl InspectorHttpError {
    const fn access_denied() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "ENGRAM_MEMORY_ACCESS_DENIED",
            message: "memory Inspector access was denied",
            retryable: false,
            recovery: "Present the configured local memory capability.",
        }
    }

    const fn evidence_access_denied() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "ENGRAM_EVIDENCE_ACCESS_DENIED",
            message: "exact Evidence access was denied",
            retryable: false,
            recovery: "Present the configured local Evidence capability.",
        }
    }

    const fn invalid() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "ENGRAM_INVALID_ARGUMENT",
            message: "memory Inspector request is invalid",
            retryable: false,
            recovery: "Correct the resource identity or exact temporal cuts and retry.",
        }
    }

    const fn not_configured() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "ENGRAM_NOT_CONFIGURED",
            message: "memory Inspector is not configured",
            retryable: false,
            recovery: "Configure the scoped PostgreSQL memory Inspector and restart.",
        }
    }

    const fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "ENGRAM_NOT_FOUND",
            message: "memory Inspector resource was not found",
            retryable: false,
            recovery: "Check the authorized scoped resource identity.",
        }
    }

    const fn rerun_not_configured() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "ENGRAM_RERUN_NOT_CONFIGURED",
            message: "exact Evidence Rerun opening is not configured",
            retryable: false,
            recovery: "Configure the local exact-Evidence Rerun adapter and restart.",
        }
    }

    const fn from_rerun(error: RerunOpenError) -> Self {
        match error {
            RerunOpenError::Missing => Self::not_found(),
            RerunOpenError::Unavailable => Self {
                status: StatusCode::SERVICE_UNAVAILABLE,
                code: "ENGRAM_RERUN_UNAVAILABLE",
                message: "the local Rerun viewer is unavailable",
                retryable: true,
                recovery: "Retry after the local Rerun viewer is available.",
            },
            RerunOpenError::InvalidStoredState => Self {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                code: "ENGRAM_INVALID_STORED_STATE",
                message: "the exact Evidence projection is invalid",
                retryable: false,
                recovery: "Inspect the exact Evidence projection before retrying.",
            },
            RerunOpenError::ResourceLimit => Self {
                status: StatusCode::PAYLOAD_TOO_LARGE,
                code: "ENGRAM_RESOURCE_LIMIT",
                message: "the exact Evidence projection exceeds its local resource policy",
                retryable: false,
                recovery: "Narrow the signed Evidence selection before retrying.",
            },
            RerunOpenError::ContentChanged => Self {
                status: StatusCode::CONFLICT,
                code: "ENGRAM_EVIDENCE_CHANGED",
                message: "the cataloged Evidence content changed",
                retryable: false,
                recovery: "Re-index and re-admit the exact Evidence before retrying.",
            },
        }
    }

    const fn from_read(error: InspectorReadError) -> Self {
        match error {
            InspectorReadError::Database => Self {
                status: StatusCode::SERVICE_UNAVAILABLE,
                code: "ENGRAM_STORAGE_UNAVAILABLE",
                message: "memory Inspector storage is unavailable",
                retryable: true,
                recovery: "Retry after scoped PostgreSQL storage is available.",
            },
            InspectorReadError::InvalidStoredState => Self {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                code: "ENGRAM_INVALID_STORED_STATE",
                message: "memory Inspector encountered invalid durable state",
                retryable: false,
                recovery: "Inspect the canonical memory contracts before retrying.",
            },
            InspectorReadError::ResourceLimit => Self {
                status: StatusCode::PAYLOAD_TOO_LARGE,
                code: "ENGRAM_RESOURCE_LIMIT",
                message: "memory Inspector result exceeds its bounded limit",
                retryable: false,
                recovery: "Narrow the requested resource or temporal cuts.",
            },
            InspectorReadError::SyncResourceLimit => Self {
                status: StatusCode::PAYLOAD_TOO_LARGE,
                code: "ENGRAM_RESOURCE_LIMIT",
                message: "synchronization Inspector fleet or retained history exceeds its bounded local policy",
                retryable: false,
                recovery: "Contact the site administrator; this endpoint cannot safely represent the current scoped fleet or retained history and returns no partial result.",
            },
            InspectorReadError::Ambiguous => Self {
                status: StatusCode::CONFLICT,
                code: "ENGRAM_AMBIGUOUS_RESULT",
                message: "memory Inspector resource resolves to multiple Beliefs",
                retryable: false,
                recovery: "Open one exact Belief identity instead.",
            },
        }
    }
}

impl IntoResponse for InspectorHttpError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({
                "error": {
                    "code": self.code,
                    "message": self.message,
                    "retryable": self.retryable,
                    "trace_id": null,
                    "related_object_ids": [],
                    "reason_code": null,
                    "suggested_recovery": self.recovery,
                }
            })),
        )
            .into_response()
    }
}

#[cfg(test)]
fn test_router(capability: &str, envelope: InspectorEnvelope) -> Router {
    router(
        InspectorHttpState::enabled(
            capability,
            Arc::new(FixtureInspectorData {
                envelope,
                events: Vec::new(),
                robot_history: None,
                sync_entries: Vec::new(),
                sync_list_calls: Arc::new(AtomicUsize::new(0)),
            }),
        )
        .unwrap(),
    )
}

#[cfg(test)]
fn test_router_with_sync_counter(
    capability: &str,
    envelope: InspectorEnvelope,
) -> (Router, Arc<AtomicUsize>) {
    let sync_list_calls = Arc::new(AtomicUsize::new(0));
    let state = InspectorHttpState::enabled(
        capability,
        Arc::new(FixtureInspectorData {
            envelope,
            events: Vec::new(),
            robot_history: None,
            sync_entries: Vec::new(),
            sync_list_calls: Arc::clone(&sync_list_calls),
        }),
    )
    .unwrap();
    (router(state), sync_list_calls)
}

#[cfg(test)]
fn test_router_with_event(
    capability: &str,
    envelope: InspectorEnvelope,
    event: EventJson,
) -> Router {
    let event_id = Uuid::parse_str(&event.event_id).expect("fixture event ID is canonical");
    router(
        InspectorHttpState::enabled(
            capability,
            Arc::new(FixtureInspectorData {
                envelope,
                events: vec![(event_id, event, fixture_event_wire(event_id))],
                robot_history: None,
                sync_entries: Vec::new(),
                sync_list_calls: Arc::new(AtomicUsize::new(0)),
            }),
        )
        .unwrap(),
    )
}

#[cfg(test)]
const TEST_RERUN_EVIDENCE_CAPABILITY: &str = "local-evidence-capability-0123456789abcdef";

#[cfg(test)]
fn test_router_with_event_and_rerun(
    capability: &str,
    envelope: InspectorEnvelope,
    event: EventJson,
    opener: Arc<dyn RerunOpener>,
) -> Router {
    test_rerun_router(capability, envelope, event, Some(opener))
}

#[cfg(test)]
fn test_rerun_router(
    capability: &str,
    envelope: InspectorEnvelope,
    event: EventJson,
    opener: Option<Arc<dyn RerunOpener>>,
) -> Router {
    let event_id = Uuid::parse_str(&event.event_id).expect("fixture event ID is canonical");
    let mut state = InspectorHttpState::enabled(
        capability,
        Arc::new(FixtureInspectorData {
            envelope,
            events: vec![(event_id, event, fixture_event_wire(event_id))],
            robot_history: None,
            sync_entries: Vec::new(),
            sync_list_calls: Arc::new(AtomicUsize::new(0)),
        }),
    )
    .unwrap();
    if let Some(opener) = opener {
        state = state.with_rerun_opener(opener);
    }
    state = state.with_rerun_authorizer(Arc::new(|capability| {
        valid_local_capability(capability)
            && constant_time_eq(
                &blake3::derive_key("engram.fixture.rerun-capability.v1", capability.as_bytes()),
                &blake3::derive_key(
                    "engram.fixture.rerun-capability.v1",
                    TEST_RERUN_EVIDENCE_CAPABILITY.as_bytes(),
                ),
            )
    }));
    Router::new()
        .route(
            "/v1/events/{event_id}/evidence/{rerun_action}",
            axum::routing::post(open_event_in_rerun),
        )
        .with_state(state)
}

#[cfg(test)]
fn test_rerun_router_without_authorizer(
    capability: &str,
    envelope: InspectorEnvelope,
    event: EventJson,
) -> Router {
    let event_id = Uuid::parse_str(&event.event_id).expect("fixture event ID is canonical");
    let state = InspectorHttpState::enabled(
        capability,
        Arc::new(FixtureInspectorData {
            envelope,
            events: vec![(event_id, event, fixture_event_wire(event_id))],
            robot_history: None,
            sync_entries: Vec::new(),
            sync_list_calls: Arc::new(AtomicUsize::new(0)),
        }),
    )
    .unwrap();
    Router::new()
        .route(
            "/v1/events/{event_id}/evidence/{rerun_action}",
            axum::routing::post(open_event_in_rerun),
        )
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use engram_core::proto::{
        CoordinateFrameDefinition, EdgeRuntimeBacklog, EdgeRuntimeDegradedMode, EdgeRuntimeDisk,
        EdgeRuntimeDurableCapturePosture, EdgeRuntimeMemoryReadPosture, EdgeRuntimeObservation,
        EdgeRuntimeObservationStatus, EdgeRuntimeOperationalEnvelope,
        EdgeRuntimeProtectedActionPosture, EdgeRuntimeVerificationPosture, NetworkCapability,
        RobotManifest, SafetyProfile, SkillCapability, SyncGoodbye, SyncHeartbeat,
    };
    use engram_core::robot_manifest::ValidatedRobotManifest;
    use engram_hub::append::TrustedEventScope;
    use engram_hub::robots::{ActiveManifestToken, RobotManifestActivation, RobotRegistry};
    use engram_hub::sync::inspector::{
        RobotBootSyncSnapshot, SyncEventResultCounts, SyncEvidenceCounts, SYNC_EVENT_ERROR_QUERY,
        SYNC_INDEX_BOUNDS_QUERY,
    };
    use prost_types::{value::Kind, Any, Struct, Timestamp, Value as ProtoValue};
    use serde_json::{json, Value};
    use tokio_postgres::NoTls;
    use tower::ServiceExt as _;

    use super::*;

    const CAPABILITY: &str = "local-memory-inspector-capability-0123456789";
    const EVIDENCE_CAPABILITY: &str = TEST_RERUN_EVIDENCE_CAPABILITY;
    const ENTITY_ID: &str = "01950000-0000-7000-8000-000000000601";
    const ALICE_ID: &str = "01950000-0000-7000-8000-000000000602";
    const BOB_ID: &str = "01950000-0000-7000-8000-000000000603";
    const EVENT_ID: &str = "0195abcd-0000-7000-8000-abcdef000604";
    const MODEL_RUN_EVENT_ID: &str = "019c8f20-0000-7000-8000-000000000021";

    fn validated_robot_fixture(robot_id: Uuid, version: &str) -> ValidatedRobotManifest {
        ValidatedRobotManifest::try_from_proto(RobotManifest {
            robot_id: robot_id.as_bytes().to_vec(),
            manifest_version: version.to_owned(),
            embodiment_family: "mobile-base".to_owned(),
            software_versions: vec![],
            sensor_capabilities: vec![],
            effector_capabilities: vec![],
            skills: vec![SkillCapability {
                skill_name: "navigate".to_owned(),
                versions: vec!["1".to_owned()],
                procedure_ids: vec![],
                adapter_id: "nav-adapter".to_owned(),
                certificate_id: vec![],
                status: CapabilityStatus::Available as i32,
            }],
            coordinate_frames: vec![CoordinateFrameDefinition {
                frame_id: "base".to_owned(),
                parent_frame_id: String::new(),
                transform_from_parent: None,
                transform_evidence_id: vec![],
            }],
            payload_and_reach_limits: Some(Struct::default()),
            supported_privacy_classes: vec![PrivacyClass::SiteInternal as i32],
            local_model_capabilities: vec!["obstacle-detection".to_owned()],
            network_capabilities: Some(NetworkCapability {
                public_cloud_available: false,
                site_network_available: true,
                estimated_upstream_bytes_per_second: u64::MAX,
                estimated_downstream_bytes_per_second: u64::MAX,
                supported_transports: vec!["grpc".to_owned()],
            }),
            safety_profile: Some(SafetyProfile {
                profile_id: "fixture-safe".to_owned(),
                version: "1".to_owned(),
                protected_effect_classes: vec![],
                hard_stop_conditions: vec!["estop".to_owned()],
                content_hash: vec![2; 32],
            }),
            issued_at: Some(Timestamp {
                seconds: 1_700_000_000,
                nanos: 0,
            }),
            signature: None,
            content_hash: vec![3; 32],
        })
        .unwrap()
    }

    #[derive(Clone)]
    struct FixtureRerunOpener {
        calls: Arc<Mutex<Vec<(Uuid, u8)>>>,
        result: Result<(), RerunOpenError>,
    }

    #[tokio::test]
    async fn model_proposal_authorizes_before_parsing_the_exact_event_target() {
        let app = test_router(CAPABILITY, fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/model-proposals/not-a-uuid?probe=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);

        for uri in [
            "/v1/model-proposals/not-a-uuid",
            "/v1/model-proposals/0195abcd-0000-7000-8000-abcdef000604?probe=1",
        ] {
            let malformed = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(malformed.status(), StatusCode::BAD_REQUEST, "{uri}");
        }

        let missing = app
            .oneshot(
                Request::builder()
                    .uri("/v1/model-proposals/0195abcd-0000-7000-8000-abcdef000604")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn model_proposal_route_projects_the_exact_run_and_signed_evidence_window() {
        let model_event_id = Uuid::parse_str(MODEL_RUN_EVENT_ID).unwrap();
        let source_event_id = Uuid::parse_str(EVENT_ID).unwrap();
        let exact_model_wire = model_run_fixture_wire();
        let model_event = EventEnvelope::decode(exact_model_wire.as_ref()).unwrap();
        let model_event_json = EventJson::from_envelope(LOCAL_ADMISSION_SCOPE, model_event)
            .unwrap_or_else(|_| panic!("model-run fixture must project"));
        let state = InspectorHttpState::enabled(
            CAPABILITY,
            Arc::new(FixtureInspectorData {
                envelope: fixture(),
                events: vec![
                    (model_event_id, model_event_json, exact_model_wire),
                    (
                        source_event_id,
                        event_fixture(),
                        fixture_event_wire(source_event_id),
                    ),
                ],
                robot_history: None,
                sync_entries: Vec::new(),
                sync_list_calls: Arc::new(AtomicUsize::new(0)),
            }),
        )
        .unwrap();
        let response = router(state)
            .oneshot(
                Request::builder()
                    .uri(format!("/v1/model-proposals/{MODEL_RUN_EVENT_ID}"))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(body["run"]["event_id"], MODEL_RUN_EVENT_ID);
        assert_eq!(body["truth_boundary"]["model_output_kind"], "PROPOSAL");
        assert_eq!(body["truth_boundary"]["belief_status"], "NOT_A_BELIEF");
        assert_eq!(body["output"]["claims"][0]["status"], "PROPOSED");
        assert_eq!(body["evidence"]["event_id"], EVENT_ID);
        assert_eq!(body["evidence"]["reference_ordinal"], 0);
        assert_eq!(body["evidence"]["exact_mcap_available"], true);
        assert_eq!(body["evidence"]["rerun_available"], false);
    }

    #[tokio::test]
    async fn model_proposal_route_rejects_hostile_source_evidence_strings() {
        for (field, value) in [
            ("coordinate_frame", "x".repeat(257)),
            ("channel_or_topic", "\u{7f}".to_owned()),
            ("transcript_span", "x".repeat(4097)),
        ] {
            let model_event_id = Uuid::parse_str(MODEL_RUN_EVENT_ID).unwrap();
            let source_event_id = Uuid::parse_str(EVENT_ID).unwrap();
            let exact_model_wire = model_run_fixture_wire();
            let model_event = EventEnvelope::decode(exact_model_wire.as_ref()).unwrap();
            let model_event_json = EventJson::from_envelope(LOCAL_ADMISSION_SCOPE, model_event)
                .unwrap_or_else(|_| panic!("model-run fixture must project"));
            let mut source_event = event_fixture();
            match field {
                "coordinate_frame" => source_event.evidence_refs[0].coordinate_frame = value,
                "channel_or_topic" => source_event.evidence_refs[0].channel_or_topic = value,
                "transcript_span" => source_event.evidence_refs[0].transcript_span = value,
                _ => unreachable!("test field is exhaustive"),
            }
            let state = InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(FixtureInspectorData {
                    envelope: fixture(),
                    events: vec![
                        (model_event_id, model_event_json, exact_model_wire),
                        (
                            source_event_id,
                            source_event,
                            fixture_event_wire(source_event_id),
                        ),
                    ],
                    robot_history: None,
                    sync_entries: Vec::new(),
                    sync_list_calls: Arc::new(AtomicUsize::new(0)),
                }),
            )
            .unwrap();
            let response = router(state)
                .oneshot(
                    Request::builder()
                        .uri(format!("/v1/model-proposals/{MODEL_RUN_EVENT_ID}"))
                        .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                StatusCode::INTERNAL_SERVER_ERROR,
                "{field}"
            );
            assert_eq!(
                json_body(response).await["error"]["code"],
                "ENGRAM_INVALID_STORED_STATE",
                "{field}"
            );
        }
    }

    fn model_run_fixture_wire() -> Arc<[u8]> {
        let mut batch: Value = serde_json::from_slice(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/model/smolvlm-red-mug-proposal.json"
        )))
        .unwrap();
        batch["source_event_id"] = EVENT_ID.into();
        let payload = Struct {
            fields: BTreeMap::from([
                model_run_string("contract_version", "engram.model-proposal-run/v1"),
                model_run_string(
                    "proposal_batch_json",
                    &serde_json::to_string(&batch).unwrap(),
                ),
                model_run_string("calibration_domain", "visual-relation-demo"),
                model_run_string("domain_policy_epoch", "1"),
                model_run_string("domain_policy_sha256", &"a3".repeat(32)),
                model_run_string("serving_runtime", "llama.cpp-b10567"),
                model_run_string("prompt_template_id", "vlm-claim-proposals-v1"),
                model_run_string("sampling_parameters_json", r#"{"temperature":0}"#),
                model_run_string("latency_us", "125000"),
                model_run_string("cost_microusd", "0"),
                model_run_string("prompt_tokens", "128"),
                model_run_string("completion_tokens", "32"),
                model_run_string("media_units", "1"),
                model_run_string("cache_status", "MISS"),
                model_run_string("safety_filters_json", r#"{"enabled":true}"#),
                model_run_string("disposition", "PROPOSED"),
            ]),
        };
        EventEnvelope {
            event_id: Uuid::parse_str(MODEL_RUN_EVENT_ID)
                .unwrap()
                .as_bytes()
                .to_vec(),
            tenant_id: Uuid::parse_str("019c8f20-0000-7000-8000-000000000030")
                .unwrap()
                .as_bytes()
                .to_vec(),
            site_id: Uuid::parse_str("019c8f20-0000-7000-8000-000000000031")
                .unwrap()
                .as_bytes()
                .to_vec(),
            source_actor_id: Uuid::parse_str("019c8f20-0000-7000-8000-000000000032")
                .unwrap()
                .as_bytes()
                .to_vec(),
            robot_id: Vec::new(),
            robot_boot_id: Vec::new(),
            source_sequence: None,
            observed_at: Some(Timestamp {
                seconds: 1_787_321_600,
                nanos: 123_000_000,
            }),
            recorded_at: Some(Timestamp {
                seconds: 1_787_321_601,
                nanos: 456_000_000,
            }),
            clock_uncertainty_ms: 0,
            hlc: Some(engram_core::proto::HybridLogicalClock {
                physical_time_ms: 1_787_321_600_123,
                logical_counter: 0,
                node_id: b"model-proposer".to_vec(),
                source_clock_uncertainty_ms: 0,
            }),
            event_type: "engram.model.proposal.recorded".to_owned(),
            schema_version: "draft-0001".to_owned(),
            payload: Some(Any {
                type_url: "type.googleapis.com/google.protobuf.Struct".to_owned(),
                value: payload.encode_to_vec(),
            }),
            causal_parent_ids: vec![Uuid::parse_str(EVENT_ID).unwrap().as_bytes().to_vec()],
            evidence_refs: Vec::new(),
            trace_id: vec![0x44; 16],
            content_hash: vec![0x55; 32],
            signature: None,
            privacy_class: PrivacyClass::SiteInternal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
        }
        .encode_to_vec()
        .into()
    }

    fn model_run_string(key: &str, value: &str) -> (String, ProtoValue) {
        (
            key.to_owned(),
            ProtoValue {
                kind: Some(Kind::StringValue(value.to_owned())),
            },
        )
    }

    impl RerunOpener for FixtureRerunOpener {
        fn authorize_capability(&self, capability: &str) -> bool {
            valid_local_capability(capability)
                && constant_time_eq(
                    &blake3::derive_key(
                        "engram.fixture.rerun-capability.v1",
                        capability.as_bytes(),
                    ),
                    &blake3::derive_key(
                        "engram.fixture.rerun-capability.v1",
                        EVIDENCE_CAPABILITY.as_bytes(),
                    ),
                )
        }

        fn open(&self, request: RerunOpenRequest) -> RerunOpenFuture<'_> {
            let event = EventEnvelope::decode(request.exact_event_wire.as_ref())
                .expect("fixture opener receives an exact admitted Event wire");
            let event_id = Uuid::from_slice(&event.event_id)
                .expect("fixture opener receives a canonical Event identity");
            self.calls
                .lock()
                .expect("fixture Rerun call log remains available")
                .push((event_id, request.reference_ordinal));
            let result = self.result;
            Box::pin(async move { result })
        }
    }

    #[tokio::test]
    async fn rerun_open_hides_configuration_without_evidence_authorizer() {
        let no_evidence_authorizer =
            test_rerun_router_without_authorizer(CAPABILITY, fixture(), event_fixture());
        let hidden_configuration = no_evidence_authorizer
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/v1/events/{EVENT_ID}/evidence/0:open-rerun"))
                    .header(RERUN_EVIDENCE_CAPABILITY_HEADER, EVIDENCE_CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hidden_configuration.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn rerun_open_authorizes_before_target_parsing_and_defaults_closed() {
        let unconfigured_app = test_rerun_router(CAPABILITY, fixture(), event_fixture(), None);
        let unauthorized = unconfigured_app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/events/not-a-uuid/evidence/00:open-rerun?leak=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);

        let wrong_gate = unconfigured_app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/v1/events/{EVENT_ID}/evidence/0:open-rerun"))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong_gate.status(), StatusCode::FORBIDDEN);

        let calls = Arc::new(Mutex::new(Vec::new()));
        let configured_app = test_router_with_event_and_rerun(
            CAPABILITY,
            fixture(),
            event_fixture(),
            Arc::new(FixtureRerunOpener {
                calls: Arc::clone(&calls),
                result: Ok(()),
            }),
        );

        for uri in [
            "/v1/events/not-a-uuid/evidence/0:open-rerun",
            "/v1/events/0195abcd-0000-7000-8000-abcdef000604/evidence/00:open-rerun",
            "/v1/events/0195abcd-0000-7000-8000-abcdef000604/evidence/256:open-rerun",
            "/v1/events/0195abcd-0000-7000-8000-abcdef000604/evidence/0:open-rerun?unexpected=1",
        ] {
            let malformed = configured_app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(uri)
                        .header(RERUN_EVIDENCE_CAPABILITY_HEADER, EVIDENCE_CAPABILITY)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(malformed.status(), StatusCode::BAD_REQUEST, "{uri}");
        }
        assert!(calls.lock().unwrap().is_empty());

        let nonempty_body = configured_app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/v1/events/{EVENT_ID}/evidence/0:open-rerun"))
                    .header(RERUN_EVIDENCE_CAPABILITY_HEADER, EVIDENCE_CAPABILITY)
                    .body(Body::from("x"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(nonempty_body.status(), StatusCode::BAD_REQUEST);
        assert!(calls.lock().unwrap().is_empty());

        let unconfigured = unconfigured_app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/v1/events/{EVENT_ID}/evidence/0:open-rerun"))
                    .header(RERUN_EVIDENCE_CAPABILITY_HEADER, EVIDENCE_CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unconfigured.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            json_body(unconfigured).await["error"]["code"],
            "ENGRAM_RERUN_NOT_CONFIGURED"
        );
    }

    #[tokio::test]
    async fn rerun_open_accepts_only_a_projected_signed_ordinal_and_returns_no_locator() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let opener = Arc::new(FixtureRerunOpener {
            calls: Arc::clone(&calls),
            result: Ok(()),
        });
        let app = test_router_with_event_and_rerun(CAPABILITY, fixture(), event_fixture(), opener);
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/v1/events/{EVENT_ID}/evidence/1:open-rerun"))
                    .header(RERUN_EVIDENCE_CAPABILITY_HEADER, EVIDENCE_CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(
            body,
            json!({
                "contract_version": "engram.inspector-rerun-open/draft-v1",
                "authority_evaluated": false,
                "access_profile": "engram.local-evidence-capability/v1",
                "status": "LAUNCHED",
                "viewer_profile": "engram.rerun-native-loopback-ephemeral/v1",
                "evidence_profile": "EXACT_SIGNED_MCAP_RAW_ONLY",
                "semantic_media_decoded": false
            })
        );
        assert_eq!(
            calls.lock().unwrap().as_slice(),
            &[(Uuid::parse_str(EVENT_ID).unwrap(), 1)]
        );
        let serialized = body.to_string().to_ascii_lowercase();
        assert!(!serialized.contains("path"));
        assert!(!serialized.contains("url"));
        assert!(!serialized.contains("mcap://"));
        assert!(!serialized.contains(&EVIDENCE_CAPABILITY.to_ascii_lowercase()));
    }

    #[tokio::test]
    async fn rerun_open_hides_unprojected_evidence_and_maps_adapter_failure() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let opener = Arc::new(FixtureRerunOpener {
            calls: Arc::clone(&calls),
            result: Ok(()),
        });
        let mut event = event_fixture();
        event.evidence_refs[0].exact_mcap_available = false;
        let unavailable = test_router_with_event_and_rerun(CAPABILITY, fixture(), event, opener)
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/v1/events/{EVENT_ID}/evidence/0:open-rerun"))
                    .header(RERUN_EVIDENCE_CAPABILITY_HEADER, EVIDENCE_CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unavailable.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            json_body(unavailable).await["error"]["code"],
            "ENGRAM_NOT_FOUND"
        );
        assert!(calls.lock().unwrap().is_empty());

        let failing_calls = Arc::new(Mutex::new(Vec::new()));
        let failing = test_router_with_event_and_rerun(
            CAPABILITY,
            fixture(),
            event_fixture(),
            Arc::new(FixtureRerunOpener {
                calls: Arc::clone(&failing_calls),
                result: Err(RerunOpenError::Unavailable),
            }),
        )
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/v1/events/{EVENT_ID}/evidence/0:open-rerun"))
                .header(RERUN_EVIDENCE_CAPABILITY_HEADER, EVIDENCE_CAPABILITY)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(failing.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            json_body(failing).await["error"]["code"],
            "ENGRAM_RERUN_UNAVAILABLE"
        );
        assert_eq!(failing_calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn rerun_projection_failures_keep_resource_and_content_recovery_truthful() {
        let missing = InspectorHttpError::from_rerun(RerunOpenError::Missing);
        assert_eq!(missing.status, StatusCode::NOT_FOUND);
        assert_eq!(missing.code, "ENGRAM_NOT_FOUND");
        assert!(!missing.retryable);

        let limit = InspectorHttpError::from_rerun(RerunOpenError::ResourceLimit);
        assert_eq!(limit.status, StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(limit.code, "ENGRAM_RESOURCE_LIMIT");
        assert!(!limit.retryable);

        let changed = InspectorHttpError::from_rerun(RerunOpenError::ContentChanged);
        assert_eq!(changed.status, StatusCode::CONFLICT);
        assert_eq!(changed.code, "ENGRAM_EVIDENCE_CHANGED");
        assert!(!changed.retryable);
    }

    #[test]
    fn sync_history_limit_has_route_specific_recovery() {
        let limit = InspectorHttpError::from_read(InspectorReadError::SyncResourceLimit);
        assert_eq!(limit.status, StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(limit.code, "ENGRAM_RESOURCE_LIMIT");
        assert_eq!(
            limit.message,
            "synchronization Inspector fleet or retained history exceeds its bounded local policy"
        );
        assert_eq!(
            limit.recovery,
            "Contact the site administrator; this endpoint cannot safely represent the current scoped fleet or retained history and returns no partial result."
        );
        assert!(!limit.retryable);
    }

    #[tokio::test]
    async fn exact_event_detail_authorizes_then_replays_signed_references_in_order() {
        let app = test_router_with_event(CAPABILITY, fixture(), event_fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/events/not-a-uuid")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);

        let malformed = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/events/not-a-uuid")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/v1/events/{EVENT_ID}"))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(
            body["contract_version"],
            "engram.inspector-event-detail/draft-v1"
        );
        assert_eq!(body["authority_evaluated"], false);
        assert_eq!(
            body["access_profile"],
            "engram.local-memory-inspector-capability/v1"
        );
        assert_eq!(body["event"]["event_id"], EVENT_ID);
        assert_eq!(body["event"]["admission_scope"], LOCAL_ADMISSION_SCOPE);
        assert_eq!(body["event"]["evidence_refs"][0]["reference_ordinal"], 0);
        assert_eq!(body["event"]["evidence_refs"][1]["reference_ordinal"], 1);
        assert_eq!(
            body["event"]["evidence_refs"][0]["exact_mcap_available"],
            true
        );
        assert_eq!(
            body["event"]["evidence_refs"][1]["exact_mcap_available"],
            true
        );
        assert_eq!(
            body["event"]["evidence_refs"][0]["evidence_id"],
            "0195abcd-0000-7000-8000-abcdef000701"
        );
        assert_eq!(
            body["event"]["evidence_refs"][1]["evidence_id"],
            "0195abcd-0000-7000-8000-abcdef000702"
        );

        let missing = app
            .oneshot(
                Request::builder()
                    .uri("/v1/events/0195abcd-0000-7000-8000-abcdef0006ff")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            json_body(missing).await["error"]["code"],
            "ENGRAM_NOT_FOUND"
        );
    }

    #[test]
    fn exact_event_shape_rejects_invalid_signed_reference_and_trace_state() {
        let event = signed_event_fixture();
        assert!(validate_signed_event_shape(&event).is_ok());

        let mut self_parent = event.clone();
        self_parent.causal_parent_ids = vec![self_parent.event_id.clone()];
        assert_eq!(
            validate_signed_event_shape(&self_parent),
            Err(InspectorReadError::InvalidStoredState)
        );

        let mut end_without_start = event.clone();
        let reference = &mut end_without_start.evidence_refs[0];
        reference.start_time = None;
        reference.end_time = Some(prost_types::Timestamp {
            seconds: 1,
            nanos: 0,
        });
        assert_eq!(
            validate_signed_event_shape(&end_without_start),
            Err(InspectorReadError::InvalidStoredState)
        );

        let mut reversed_time = event.clone();
        let reference = &mut reversed_time.evidence_refs[0];
        reference.start_time = Some(prost_types::Timestamp {
            seconds: 2,
            nanos: 0,
        });
        reference.end_time = Some(prost_types::Timestamp {
            seconds: 1,
            nanos: 0,
        });
        assert_eq!(
            validate_signed_event_shape(&reversed_time),
            Err(InspectorReadError::InvalidStoredState)
        );

        let mut end_frame_without_start = event.clone();
        let reference = &mut end_frame_without_start.evidence_refs[0];
        reference.frame_start = None;
        reference.frame_end = Some(2);
        assert_eq!(
            validate_signed_event_shape(&end_frame_without_start),
            Err(InspectorReadError::InvalidStoredState)
        );

        let mut reversed_frame = event.clone();
        let reference = &mut reversed_frame.evidence_refs[0];
        reference.frame_start = Some(2);
        reference.frame_end = Some(1);
        assert_eq!(
            validate_signed_event_shape(&reversed_frame),
            Err(InspectorReadError::InvalidStoredState)
        );

        let mut padded_frame = event.clone();
        padded_frame.evidence_refs[0].coordinate_frame = " map".to_owned();
        assert_eq!(
            validate_signed_event_shape(&padded_frame),
            Err(InspectorReadError::InvalidStoredState)
        );

        let mut missing_trace = event;
        missing_trace.trace_id.clear();
        assert_eq!(
            validate_signed_event_shape(&missing_trace),
            Err(InspectorReadError::InvalidStoredState)
        );
    }

    #[test]
    fn exact_mcap_availability_rejects_unsupported_signed_selectors() {
        let mut event = signed_event_fixture();
        let reference = &mut event.evidence_refs[0];
        reference.coordinate_frame = "map".to_owned();
        assert!(signed_mcap_selection(reference).is_err());
    }

    #[tokio::test]
    async fn capability_precedes_path_and_query_decoding() {
        let app = test_router(CAPABILITY, fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/entities/not-a-uuid?world_at=not-a-time")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            json_body(unauthorized).await["error"]["code"],
            "ENGRAM_MEMORY_ACCESS_DENIED"
        );

        let malformed = app
            .oneshot(
                Request::builder()
                    .uri("/v1/entities/not-a-uuid?world_at=not-a-time")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn entity_index_authorizes_before_query_and_returns_registry_projection() {
        let app = test_router(CAPABILITY, fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/entities?unexpected=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);

        let unexpected_query = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/entities?unexpected=1")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unexpected_query.status(), StatusCode::BAD_REQUEST);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/entities")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(
            body["contract_version"],
            "engram.inspector-entity-index/draft-v1"
        );
        assert_eq!(body["authority_evaluated"], false);
        assert_eq!(
            body["access_profile"],
            "engram.local-memory-inspector-capability/v1"
        );
        assert_eq!(body["entities"][0]["entity_id"], ENTITY_ID);
        assert_eq!(body["entities"][0]["entity_type"], "OBJECT_INSTANCE");
        assert_eq!(body["entities"][0]["status"], "ACTIVE");
        assert_eq!(body["entities"][0]["merge_target_entity_id"], Value::Null);
        assert_eq!(body["entities"][0]["privacy_scope"], json!(["HOUSEHOLD"]));
    }

    #[tokio::test]
    async fn robot_index_authorizes_before_query_and_labels_draft_integrity() {
        let app = test_router(CAPABILITY, fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/robots?unexpected=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);

        let unexpected_query = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/robots?unexpected=1")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unexpected_query.status(), StatusCode::BAD_REQUEST);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/robots")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(
            body["contract_version"],
            "engram.inspector-robot-index/draft-v1"
        );
        assert_eq!(body["authority_evaluated"], false);
        assert_eq!(body["integrity_profile"], "UNVERIFIED_DRAFT");
        assert_eq!(body["robots"], json!([]));
    }

    #[tokio::test]
    async fn sync_index_authorizes_before_query_and_exposes_only_local_observations() {
        let app = test_router(CAPABILITY, fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync?unexpected=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);

        let v2_unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v2/sync?unexpected=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(v2_unauthorized.status(), StatusCode::FORBIDDEN);

        let unexpected_query = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync?unexpected=1")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unexpected_query.status(), StatusCode::BAD_REQUEST);

        let v2_unexpected_query = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v2/sync?unexpected=1")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(v2_unexpected_query.status(), StatusCode::BAD_REQUEST);

        let legacy_response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(legacy_response.status(), StatusCode::OK);
        let legacy_body = json_body(legacy_response).await;
        assert_eq!(
            legacy_body["contract_version"],
            "engram.inspector-sync-index/draft-v1"
        );
        assert_eq!(
            legacy_body["observation_profile"],
            "PERSISTED_HUB_FACTS_ONLY"
        );
        assert_eq!(legacy_body["connectivity_status_available"], false);
        assert_eq!(legacy_body["edge_runtime_status_available"], false);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v2/sync")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(
            body["contract_version"],
            "engram.inspector-sync-index/draft-v2"
        );
        assert_eq!(body["authority_evaluated"], false);
        assert_eq!(body["receipt_authority"], "LOCAL_DEVELOPMENT_ONLY");
        assert_eq!(body["connectivity_status_available"], true);
        assert_eq!(body["edge_runtime_status_available"], true);
        assert_eq!(body["controls_available"], false);
        assert_eq!(body["robots"], json!([]));
    }

    #[tokio::test]
    async fn sync_index_rejects_body_after_authorization_without_backend_read() {
        let (app, sync_list_calls) = test_router_with_sync_counter(CAPABILITY, fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync")
                    .body(Body::from("not accepted"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);
        assert_eq!(sync_list_calls.load(Ordering::Relaxed), 0);

        let nonempty_body = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::from("not accepted"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(nonempty_body.status(), StatusCode::BAD_REQUEST);
        assert_eq!(sync_list_calls.load(Ordering::Relaxed), 0);

        let v2_nonempty_body = app
            .oneshot(
                Request::builder()
                    .uri("/v2/sync")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::from("not accepted"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(v2_nonempty_body.status(), StatusCode::BAD_REQUEST);
        assert_eq!(sync_list_calls.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn sync_event_errors_authorizes_before_path_or_query() {
        let app = test_router(CAPABILITY, fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync/not-a-uuid/boots/not-a-uuid/event-errors?unexpected=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);

        let unexpected_query = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync/01989abc-0000-7000-8000-000000000005/boots/01989abc-0000-7000-8000-000000000006/event-errors?unexpected=1")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unexpected_query.status(), StatusCode::BAD_REQUEST);

        let malformed_path = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync/not-a-uuid/boots/not-a-uuid/event-errors")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(malformed_path.status(), StatusCode::BAD_REQUEST);

        let wrong_variant = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync/01989abc-0000-7000-7000-000000000005/boots/01989abc-0000-7000-8000-000000000006/event-errors")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong_variant.status(), StatusCode::BAD_REQUEST);

        let nonempty_body = app
            .oneshot(
                Request::builder()
                    .uri("/v1/sync/01989abc-0000-7000-8000-000000000005/boots/01989abc-0000-7000-8000-000000000006/event-errors")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::from("not accepted"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(nonempty_body.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn sync_event_errors_returns_strict_exact_boot_projection_and_hides_missing_boot() {
        let app = test_router(CAPABILITY, fixture());
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(
                        "/v1/sync/01989abc-0000-7000-8000-000000000005/boots/01989abc-0000-7000-8000-000000000006/event-errors",
                    )
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        let mut keys = body
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "access_profile",
                "authority_evaluated",
                "causes",
                "contract_version",
                "diagnosis",
                "included_error_count",
                "more_errors_available",
                "newest_first",
                "observation_profile",
                "receipt_authority",
                "robot_boot_id",
                "robot_id",
                "scope_interpretation",
                "window_profile",
            ]
        );
        assert_eq!(
            body["contract_version"],
            "engram.inspector-sync-event-errors/draft-v1"
        );
        assert_eq!(body["authority_evaluated"], false);
        assert_eq!(
            body["observation_profile"],
            "PERSISTED_HUB_EVENT_RESULT_REASONS_ONLY"
        );
        assert_eq!(
            body["scope_interpretation"],
            "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE"
        );
        assert_eq!(body["window_profile"], "LATEST_64_PERSISTED_ERROR_RESULTS");
        assert_eq!(body["newest_first"], true);
        assert_eq!(body["diagnosis"], "CAUSES_FOUND");
        assert_eq!(body["included_error_count"], "3");
        assert_eq!(body["more_errors_available"], false);
        assert_eq!(body["causes"][0]["result_status"], "REJECTED");
        assert_eq!(body["causes"][0]["reason_code"], "SCOPE_MISMATCH");
        assert_eq!(body["causes"][0]["recent_occurrence_count"], "2");
        assert_eq!(
            body["causes"][0]["latest_result_persisted_at"]["rfc3339"],
            "2023-11-14T22:13:30.000000000Z"
        );
        assert!(body.get("message_id").is_none());
        assert!(body.get("payload").is_none());
        assert!(body.get("truncated").is_none());

        let missing = app
            .oneshot(
                Request::builder()
                    .uri(
                        "/v1/sync/01989abc-0000-7000-8000-000000000005/boots/01989abc-0000-7000-8000-000000000007/event-errors",
                    )
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn sync_event_errors_use_no_results_diagnosis_without_causes() {
        let drilldown = SyncEventErrorDrilldown {
            robot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap(),
            robot_boot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000006").unwrap(),
            included_error_count: 0,
            more_errors_available: false,
            groups: Vec::new(),
        };
        let envelope = sync_event_errors_envelope(&drilldown).unwrap();
        let body = serde_json::to_value(envelope).unwrap();
        assert_eq!(body["diagnosis"], "NO_REJECTED_OR_QUARANTINED_RESULTS");
        assert_eq!(body["included_error_count"], "0");
        assert_eq!(body["causes"], json!([]));
    }

    #[test]
    fn exact_time_rejects_mismatched_rfc3339() {
        let mut exact = ExactTime::from_parts(1_700_000_000, 123_000_000).unwrap();
        exact.rfc3339 = "2023-11-14T22:13:21.123000000Z".to_owned();
        assert_eq!(
            exact.database_projection(),
            Err(InspectorReadError::InvalidStoredState)
        );
    }

    #[test]
    fn sync_event_errors_reject_invalid_read_model_invariants() {
        fn group(
            status: SyncEventErrorStatus,
            reason_code: EventAppendReason,
            recent_occurrence_count: u64,
            seconds: i64,
        ) -> engram_hub::sync::inspector::SyncEventErrorGroup {
            engram_hub::sync::inspector::SyncEventErrorGroup {
                status,
                reason_code,
                recent_occurrence_count,
                latest_result_persisted_at: DateTime::<Utc>::from_timestamp(seconds, 0).unwrap(),
            }
        }

        fn base() -> SyncEventErrorDrilldown {
            SyncEventErrorDrilldown {
                robot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap(),
                robot_boot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000006").unwrap(),
                included_error_count: 3,
                more_errors_available: false,
                groups: vec![group(
                    SyncEventErrorStatus::Rejected,
                    EventAppendReason::ScopeMismatch,
                    3,
                    1_700_000_010,
                )],
            }
        }

        let mut too_many_groups = base();
        too_many_groups.included_error_count = 13;
        too_many_groups.groups = (0..13)
            .map(|_| {
                group(
                    SyncEventErrorStatus::Rejected,
                    EventAppendReason::ScopeMismatch,
                    1,
                    1_700_000_010,
                )
            })
            .collect();

        let mut duplicate_group = base();
        duplicate_group.groups.push(group(
            SyncEventErrorStatus::Rejected,
            EventAppendReason::ScopeMismatch,
            1,
            1_700_000_009,
        ));
        duplicate_group.included_error_count = 4;

        let mut zero_count = base();
        zero_count.included_error_count = 0;
        zero_count.groups[0].recent_occurrence_count = 0;

        let mut sum_mismatch = base();
        sum_mismatch.included_error_count = 2;

        let mut over_window = base();
        over_window.included_error_count = 65;
        over_window.groups[0].recent_occurrence_count = 65;

        let mut truncated_without_full_window = base();
        truncated_without_full_window.more_errors_available = true;

        let mut invalid_timestamp = base();
        invalid_timestamp.groups[0].latest_result_persisted_at =
            DateTime::<Utc>::from_timestamp(253_402_300_800, 0).unwrap();

        for malformed in [
            too_many_groups,
            duplicate_group,
            zero_count,
            sum_mismatch,
            over_window,
            truncated_without_full_window,
            invalid_timestamp,
        ] {
            assert!(matches!(
                sync_event_errors_envelope(&malformed),
                Err(InspectorReadError::InvalidStoredState)
            ));
        }
    }

    #[test]
    fn sync_event_errors_sort_valid_groups_deterministically_before_serialization() {
        let drilldown = SyncEventErrorDrilldown {
            robot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap(),
            robot_boot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000006").unwrap(),
            included_error_count: 3,
            more_errors_available: false,
            groups: vec![
                engram_hub::sync::inspector::SyncEventErrorGroup {
                    status: SyncEventErrorStatus::Quarantined,
                    reason_code: EventAppendReason::UnknownSchema,
                    recent_occurrence_count: 1,
                    latest_result_persisted_at: DateTime::<Utc>::from_timestamp(1_700_000_010, 0)
                        .unwrap(),
                },
                engram_hub::sync::inspector::SyncEventErrorGroup {
                    status: SyncEventErrorStatus::Rejected,
                    reason_code: EventAppendReason::IdentityConflict,
                    recent_occurrence_count: 1,
                    latest_result_persisted_at: DateTime::<Utc>::from_timestamp(1_700_000_010, 0)
                        .unwrap(),
                },
                engram_hub::sync::inspector::SyncEventErrorGroup {
                    status: SyncEventErrorStatus::Rejected,
                    reason_code: EventAppendReason::InvalidEnvelope,
                    recent_occurrence_count: 1,
                    latest_result_persisted_at: DateTime::<Utc>::from_timestamp(1_700_000_009, 0)
                        .unwrap(),
                },
            ],
        };

        let envelope = sync_event_errors_envelope(&drilldown).unwrap();
        let body = serde_json::to_value(envelope).unwrap();
        let keys = body["causes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|cause| {
                (
                    cause["result_status"].as_str().unwrap(),
                    cause["reason_code"].as_str().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            keys,
            vec![
                ("REJECTED", "IDENTITY_CONFLICT"),
                ("QUARANTINED", "UNKNOWN_SCHEMA"),
                ("REJECTED", "INVALID_ENVELOPE"),
            ]
        );
    }

    #[test]
    fn robot_projection_preserves_capabilities_and_exact_uint64_values() {
        let robot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap();
        let manifest = validated_robot_fixture(robot_id, "2");
        let storage_digest = *manifest.identity().storage_digest();
        let entry = robot_index_entry(&ActiveRobotManifest {
            token: ActiveManifestToken {
                robot_id,
                manifest_version: "2".to_owned(),
                activation_generation: u64::MAX,
                manifest_storage_sha256: storage_digest,
            },
            manifest,
            registered_at: DateTime::<Utc>::from_timestamp(1_700_000_001, 0).unwrap(),
            integrity_verified: false,
        })
        .unwrap();
        let value = serde_json::to_value(entry).unwrap();

        assert_eq!(value["activation_generation"], u64::MAX.to_string());
        assert_eq!(value["skills"][0]["adapter_id"], "nav-adapter");
        assert_eq!(
            value["network"]["estimated_upstream_bytes_per_second"],
            u64::MAX.to_string()
        );
        assert_eq!(value["offline_capabilities_defined"], false);
    }

    #[tokio::test]
    #[allow(
        clippy::too_many_lines,
        reason = "one route test proves capability ordering and the complete response boundary"
    )]
    async fn robot_manifest_history_is_capability_first_and_truthfully_recomputed() {
        let robot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap();
        let first = validated_robot_fixture(robot_id, "1");
        let second = validated_robot_fixture(robot_id, "2");
        let compatibility = first.diff(&second).unwrap();
        let actor_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000004").unwrap();
        let first_time = DateTime::<Utc>::from_timestamp(1_700_000_001, 0).unwrap();
        let second_time = DateTime::<Utc>::from_timestamp(1_700_000_002, 0).unwrap();
        let history = RobotManifestHistory {
            robot_id,
            active_manifest_version: "2".to_owned(),
            active_activation_generation: 2,
            versions: vec![
                RobotManifestHistoryVersion {
                    manifest: first,
                    registered_by_actor_id: actor_id,
                    registered_at: first_time,
                    activation: Some(RobotManifestActivation {
                        generation: 1,
                        activated_by_actor_id: actor_id,
                        activated_at: first_time,
                    }),
                    integrity_verified: false,
                    compatibility_from_previous: None,
                },
                RobotManifestHistoryVersion {
                    manifest: second,
                    registered_by_actor_id: actor_id,
                    registered_at: second_time,
                    activation: Some(RobotManifestActivation {
                        generation: 2,
                        activated_by_actor_id: actor_id,
                        activated_at: second_time,
                    }),
                    integrity_verified: false,
                    compatibility_from_previous: Some(compatibility),
                },
            ],
        };
        let app = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(FixtureInspectorData {
                    envelope: fixture(),
                    events: Vec::new(),
                    robot_history: Some(history),
                    sync_entries: Vec::new(),
                    sync_list_calls: Arc::new(AtomicUsize::new(0)),
                }),
            )
            .unwrap(),
        );

        let denied = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/robots/not-a-uuid/manifest-history?unexpected=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);

        for path in [
            "/v1/robots/not-a-uuid/manifest-history",
            "/v1/robots/01989abc-0000-7000-8000-000000000005/manifest-history?unexpected=1",
        ] {
            let invalid = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
        }

        let response = app
            .oneshot(
                Request::builder()
                    .uri(format!("/v1/robots/{robot_id}/manifest-history"))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(
            body["contract_version"],
            "engram.inspector-robot-manifest-history/draft-v1"
        );
        assert_eq!(body["authority_evaluated"], false);
        assert_eq!(body["activation_approval_evaluated"], false);
        assert_eq!(body["diff_recorded_at_activation"], false);
        assert_eq!(body["active_activation_generation_at_read"], "2");
        assert_eq!(body["versions"][0]["active_at_read"], false);
        assert_eq!(body["versions"][1]["active_at_read"], true);
        assert_eq!(
            body["versions"][1]["change_from_previous_activation"]["compatibility_kind"],
            "INDETERMINATE"
        );
        assert_eq!(
            body["versions"][1]["change_from_previous_activation"]["classification_only"],
            true
        );
    }

    #[test]
    fn sync_projection_preserves_exact_values_and_truthful_source_gaps() {
        let robot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap();
        let snapshot = RobotSyncSnapshot {
            robot_id,
            active_manifest: None,
            boots: vec![RobotBootSyncSnapshot {
                robot_boot_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000006").unwrap(),
                active_session_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000007").unwrap(),
                active_session_epoch: u64::MAX,
                session_count: u64::MAX,
                selected_protocol_version: "engram.sync.v1".to_owned(),
                active_session_opened_at: Utc::now(),
                head_updated_at: Utc::now(),
                cursor_receipt_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000008").unwrap(),
                resolved_through_source_sequence: Some(0),
                durable_watermark: Some(u64::MAX),
                event_batch_operation_count: u64::MAX,
                event_results: SyncEventResultCounts {
                    accepted: u64::MAX,
                    duplicate: 0,
                    rejected: 0,
                    quarantined: 0,
                },
                latest_result_persisted_at: None,
                evidence: SyncEvidenceCounts {
                    tickets: u64::MAX,
                    upload_observations: 0,
                    durability_receipts: 0,
                    tickets_without_upload_observation: u64::MAX,
                    uploads_without_durability_receipt: 0,
                },
                latest_ticket_issued_at: None,
                latest_upload_verified_at: None,
                latest_durability_persisted_at: None,
                runtime_observation: None,
            }],
        };
        let value = serde_json::to_value(sync_index_entry(&snapshot).unwrap()).unwrap();

        assert_eq!(value["connectivity_status"], "UNKNOWN");
        assert_eq!(value["edge_event_backlog_status"], "NOT_REPORTED");
        assert_eq!(value["controls_available"], false);
        assert_eq!(
            value["boots"][0]["active_session_epoch"],
            u64::MAX.to_string()
        );
        assert_eq!(
            value["boots"][0]["event_results"]["accepted"],
            u64::MAX.to_string()
        );
        assert_eq!(
            value["boots"][0]["evidence"]["ticket_count"],
            u64::MAX.to_string()
        );
        assert_eq!(value["boots"][0]["resolved_through_source_sequence"], "0");
        assert_eq!(value["boots"][0]["durable_beyond_contiguous_prefix"], true);
    }

    #[tokio::test]
    #[allow(deprecated)]
    #[allow(
        clippy::too_many_lines,
        reason = "one route fixture proves the complete retained runtime projection"
    )]
    async fn sync_v2_route_serializes_persisted_runtime_facts_and_provenance() {
        let robot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap();
        let boot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000006").unwrap();
        let session_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000007").unwrap();
        let heartbeat_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000010").unwrap();
        let source_time = DateTime::<Utc>::from_timestamp(1_700_000_010, 0).unwrap();
        let recorded_time = DateTime::<Utc>::from_timestamp(1_700_000_000, 0).unwrap();
        let heartbeat = SyncHeartbeatObservation {
            observation_id: heartbeat_id,
            producer_revision: 9,
            robot_boot_id: boot_id,
            session_id,
            session_epoch: 7,
            observed_at: source_time,
            recorded_at: recorded_time,
            transport: SyncTransportProvenance {
                profile: "WORKLOAD_MTLS".to_owned(),
                authentication: "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED".to_owned(),
            },
            observation_provenance: "EDGE_HEARTBEAT_RUNTIME_SNAPSHOT".to_owned(),
            event_queue: SyncQueueObservation {
                item_count: Some(0),
                byte_count: Some(0),
                status: "REPORTED".to_owned(),
            },
            evidence_queue: SyncQueueObservation {
                item_count: Some(2),
                byte_count: Some(4096),
                status: "REPORTED".to_owned(),
            },
            disk: SyncDiskObservation {
                free_bytes: Some(0),
                status: "REPORTED".to_owned(),
            },
            degraded: SyncDegradedObservation {
                mode: "VERIFY_ONLY".to_owned(),
                generation: 4,
                reasons: vec![
                    SyncDegradedReason {
                        code: "POLICY_STALE".to_owned(),
                        minimum_mode: "NORMAL".to_owned(),
                        guidance: "refresh policy".to_owned(),
                        recovery_condition: "policy is current".to_owned(),
                    },
                    SyncDegradedReason {
                        code: "AUTHORITY_MISSING".to_owned(),
                        minimum_mode: "VERIFY_ONLY".to_owned(),
                        guidance: "do not dispatch".to_owned(),
                        recovery_condition: "authority is present".to_owned(),
                    },
                ],
                envelope: SyncOperationalEnvelope {
                    durable_capture: "NO_ADDITIONAL_RESTRICTION".to_owned(),
                    memory_reads: "REFUSE_MEMORY_DEPENDENT".to_owned(),
                    verification: "REQUIRED".to_owned(),
                    protected_actions: "ABSTAIN_OR_DENY".to_owned(),
                },
            },
            artifacts: vec![SyncArtifactAssertion {
                artifact_name: "controller".to_owned(),
                version: "1.2.3".to_owned(),
                content_hash: [0; 32],
                status: "DECLARED_ASSERTION".to_owned(),
                source: "DECLARED_ASSERTION".to_owned(),
            }],
        };
        let snapshot = RobotSyncSnapshot {
            robot_id,
            active_manifest: None,
            boots: vec![RobotBootSyncSnapshot {
                robot_boot_id: boot_id,
                active_session_id: session_id,
                active_session_epoch: 7,
                session_count: 1,
                selected_protocol_version: "engram.sync.v1".to_owned(),
                active_session_opened_at: recorded_time,
                head_updated_at: recorded_time,
                cursor_receipt_id: Uuid::parse_str("01989abc-0000-7000-8000-000000000008").unwrap(),
                resolved_through_source_sequence: None,
                durable_watermark: None,
                event_batch_operation_count: 0,
                event_results: SyncEventResultCounts::default(),
                latest_result_persisted_at: None,
                evidence: SyncEvidenceCounts::default(),
                latest_ticket_issued_at: None,
                latest_upload_verified_at: None,
                latest_durability_persisted_at: None,
                runtime_observation: Some(SyncRuntimeObservationSnapshot {
                    robot_id,
                    lifecycle_observation_id: heartbeat_id,
                    lifecycle_producer_revision: 9,
                    lifecycle_kind: SyncLifecycleKind::Heartbeat,
                    lifecycle_observed_at: source_time,
                    lifecycle_recorded_at: recorded_time,
                    robot_boot_id: boot_id,
                    session_id,
                    session_epoch: 7,
                    lifecycle_transport: heartbeat.transport.clone(),
                    lifecycle_provenance: "PERSISTED_CANONICAL_HEARTBEAT".to_owned(),
                    heartbeat: Some(heartbeat),
                }),
            }],
        };
        let entry = sync_index_entry(&snapshot).unwrap();
        let app = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(FixtureInspectorData {
                    envelope: fixture(),
                    events: Vec::new(),
                    robot_history: None,
                    sync_entries: vec![entry],
                    sync_list_calls: Arc::new(AtomicUsize::new(0)),
                }),
            )
            .unwrap(),
        );
        let legacy_response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/sync")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(legacy_response.status(), StatusCode::OK);
        let legacy_body = json_body(legacy_response).await;
        assert_eq!(
            legacy_body["contract_version"],
            "engram.inspector-sync-index/draft-v1"
        );
        assert_eq!(
            legacy_body["observation_profile"],
            "PERSISTED_HUB_FACTS_ONLY"
        );
        assert_eq!(legacy_body["connectivity_status_available"], false);
        assert_eq!(legacy_body["edge_runtime_status_available"], false);
        let legacy_robot = legacy_body["robots"][0].as_object().unwrap();
        assert_eq!(legacy_robot["connectivity_status"], "UNKNOWN");
        assert!(!legacy_robot.contains_key("runtime_observation"));
        for field in [
            "edge_event_backlog_status",
            "edge_evidence_backlog_status",
            "edge_disk_status",
            "degraded_mode_status",
            "policy_version_status",
            "model_version_status",
            "artifact_update_hint_status",
        ] {
            assert_eq!(legacy_robot[field], "NOT_REPORTED");
        }
        assert_eq!(legacy_robot["controls_available"], false);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v2/sync")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(body["contract_version"], SYNC_INDEX_V2_CONTRACT_VERSION);
        assert_eq!(
            body["observation_profile"],
            SYNC_INDEX_V2_OBSERVATION_PROFILE
        );
        assert_eq!(body["connectivity_status_available"], true);
        assert_eq!(body["edge_runtime_status_available"], true);
        assert_eq!(body["robots"][0]["connectivity_status"], "ONLINE");
        assert_eq!(
            body["robots"][0]["runtime_observation"]["lifecycle"]["producer_revision"],
            "9"
        );
        assert_eq!(
            body["robots"][0]["runtime_observation"]["lifecycle"]["transport"]["authentication"],
            "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED"
        );
        assert_eq!(
            body["robots"][0]["runtime_observation"]["heartbeat"]["event_queue"]["item_count"],
            "0"
        );
        assert_eq!(
            body["robots"][0]["runtime_observation"]["heartbeat"]["artifacts"][0]["content_hash"],
            "0".repeat(64)
        );
    }

    #[tokio::test]
    #[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
    #[allow(
        clippy::too_many_lines,
        reason = "one disposable transaction proves registration through all public robot reads"
    )]
    async fn postgres_registered_robot_is_visible_through_route() {
        let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
        let tenant_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000002").unwrap();
        let site_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000003").unwrap();
        let actor_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000004").unwrap();
        let robot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap();
        let scope =
            TrustedEventScope::new(tenant_id, site_id, actor_id, robot_id, "fixture").unwrap();
        let registry = RobotRegistry::open_local_candidate(&database_url, scope).unwrap();
        registry
            .register_manifest(&validated_robot_fixture(robot_id, "1"))
            .await
            .unwrap();
        registry
            .register_manifest(&validated_robot_fixture(robot_id, "2"))
            .await
            .unwrap();
        let ownership = Arc::new(OwnershipStore::test_candidate(
            &database_url,
            tenant_id,
            site_id,
            actor_id,
            "fixture",
        ));
        let app = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(PostgresInspectorData::new(Arc::clone(&ownership))),
            )
            .unwrap(),
        );
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/robots")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;

        assert_eq!(body["robots"][0]["robot_id"], robot_id.to_string());
        assert_eq!(body["robots"][0]["active_manifest_version"], "2");
        assert_eq!(body["robots"][0]["activation_generation"], "2");
        assert_eq!(body["robots"][0]["skills"][0]["skill_name"], "navigate");

        let history_response = app
            .oneshot(
                Request::builder()
                    .uri(format!("/v1/robots/{robot_id}/manifest-history"))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(history_response.status(), StatusCode::OK);
        let history_body = json_body(history_response).await;
        assert_eq!(history_body["active_manifest_version_at_read"], "2");
        assert_eq!(history_body["active_activation_generation_at_read"], "2");
        assert_eq!(history_body["versions"][0]["manifest_version"], "1");
        assert_eq!(history_body["versions"][1]["manifest_version"], "2");
        assert_eq!(
            history_body["versions"][1]["change_from_previous_activation"]["compatibility_kind"],
            "INDETERMINATE"
        );
        assert_eq!(history_body["diff_recorded_at_activation"], false);

        let sync_response = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(PostgresInspectorData::new(Arc::new(
                    OwnershipStore::test_candidate(
                        &database_url,
                        tenant_id,
                        site_id,
                        actor_id,
                        "fixture",
                    ),
                ))),
            )
            .unwrap(),
        )
        .oneshot(
            Request::builder()
                .uri("/v1/sync")
                .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(sync_response.status(), StatusCode::OK);
        let sync_body = json_body(sync_response).await;
        assert_eq!(sync_body["receipt_authority"], "LOCAL_DEVELOPMENT_ONLY");
        assert_eq!(sync_body["robots"][0]["robot_id"], robot_id.to_string());
        assert_eq!(
            sync_body["robots"][0]["active_manifest"]["active_manifest_version"],
            "2"
        );
        assert_eq!(sync_body["robots"][0]["connectivity_status"], "UNKNOWN");
        assert_eq!(sync_body["robots"][0]["boots"], json!([]));

        let mut plan_client = ownership.connect().await.unwrap();
        let plan_transaction = plan_client.transaction().await.unwrap();
        ownership
            .scope_transaction(&plan_transaction)
            .await
            .unwrap();
        plan_transaction
            .batch_execute("SET LOCAL enable_seqscan = off")
            .await
            .unwrap();
        let history_fetch_limit = 16_385_i64;
        let manifest_plan = plan_transaction
            .query(
                &format!("EXPLAIN (COSTS OFF) {SYNC_INDEX_BOUNDS_QUERY}"),
                &[&history_fetch_limit],
            )
            .await
            .unwrap()
            .into_iter()
            .map(|row| row.get::<_, String>(0))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            manifest_plan.contains("robot_manifest_active_inspector_scope_idx"),
            "bounded manifest preflight lost its purpose-aware index:\n{manifest_plan}"
        );
        plan_transaction.rollback().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
    #[allow(
        clippy::too_many_lines,
        reason = "one disposable transaction builds and verifies the complete public route seam"
    )]
    async fn postgres_sync_index_preserves_exact_head_and_unknowns() {
        let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
        let tenant_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000002").unwrap();
        let site_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000003").unwrap();
        let actor_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000004").unwrap();
        let robot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000005").unwrap();
        let robot_boot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000006").unwrap();
        let active_session_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000007").unwrap();
        let previous_session_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000009").unwrap();
        let cursor_receipt_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000008").unwrap();
        let hidden_boot_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000010").unwrap();
        let hidden_session_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000011").unwrap();
        let hidden_receipt_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000012").unwrap();
        let wildcard_session_id = Uuid::parse_str("01989abc-0000-7000-8000-000000000013").unwrap();
        let ownership = Arc::new(OwnershipStore::test_candidate(
            &database_url,
            tenant_id,
            site_id,
            actor_id,
            "fixture",
        ));
        let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
        let (mut admin, admin_connection) =
            tokio_postgres::connect(&admin_url, NoTls).await.unwrap();
        tokio::spawn(async move {
            let _ = admin_connection.await;
        });

        // The purpose-aware expression index reads `purpose_scope[1]`. Prove
        // the migration rejects cardinality-one arrays whose dimensional shape
        // or token would make that expression noncanonical.
        let invalid_purpose_digest = [0xec_u8; 32];
        for invalid_purpose in [
            "'[0:0]={fixture}'::text[]",
            "ARRAY[['fixture']]::text[]",
            "ARRAY[NULL::text]::text[]",
            "ARRAY['']::text[]",
        ] {
            let invalid_purpose_transaction = admin.transaction().await.unwrap();
            let error = invalid_purpose_transaction
                .execute(
                    &format!(
                        "INSERT INTO engram.hub_sync_event_results (
                            tenant_id, site_id, robot_id, robot_boot_id, message_id,
                            input_index, exact_wire_sha256, result_status, reason_code,
                            purpose_scope
                         ) VALUES ($1, $2, $3, $4, $5, 0, $6,
                                   'REJECTED', 'UNKNOWN_SCHEMA', {invalid_purpose})"
                    ),
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &b"invalid-purpose-shape".as_slice(),
                        &invalid_purpose_digest.as_slice(),
                    ],
                )
                .await
                .expect_err("noncanonical purpose arrays must fail the schema constraint");
            assert_eq!(
                error.code().map(tokio_postgres::error::SqlState::code),
                Some("23514")
            );
            assert_eq!(
                error.as_db_error().and_then(|error| error.constraint()),
                Some("hub_sync_event_results_single_purpose_scope_check")
            );
            invalid_purpose_transaction.rollback().await.unwrap();
        }

        let hidden_transaction = admin.transaction().await.unwrap();
        let hidden_cursor = [0xbb_u8; 32];
        hidden_transaction
            .execute(
                "INSERT INTO engram.hub_sync_heads (
                    tenant_id, site_id, robot_id, robot_boot_id,
                    active_session_id, active_session_epoch, current_cursor_token,
                    cursor_receipt_id, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, 1, $6, $7,
                           ARRAY['other-purpose'])",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &hidden_boot_id,
                    &hidden_session_id,
                    &hidden_cursor.as_slice(),
                    &hidden_receipt_id,
                ],
            )
            .await
            .unwrap();
        hidden_transaction
            .execute(
                "INSERT INTO engram.hub_sync_sessions (
                    tenant_id, site_id, robot_id, robot_boot_id,
                    session_id, session_epoch, selected_protocol_version,
                    purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, 1, 'engram.sync.v1',
                           ARRAY['other-purpose'])",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &hidden_boot_id,
                    &hidden_session_id,
                ],
            )
            .await
            .unwrap();
        hidden_transaction
            .execute(
                "INSERT INTO engram.hub_sync_checkpoints (
                    tenant_id, site_id, robot_id, robot_boot_id, cursor_token,
                    cursor_receipt_id, created_by_session_id,
                    created_by_session_epoch, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, 1,
                           ARRAY['other-purpose'])",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &hidden_boot_id,
                    &hidden_cursor.as_slice(),
                    &hidden_receipt_id,
                    &hidden_session_id,
                ],
            )
            .await
            .unwrap();
        hidden_transaction.commit().await.unwrap();

        let mut client = ownership.connect().await.unwrap();
        let transaction = client.transaction().await.unwrap();
        ownership.scope_transaction(&transaction).await.unwrap();
        let maximum_epoch = u64::MAX.to_string();
        let previous_epoch = (u64::MAX - 1).to_string();
        let wildcard_epoch = (u64::MAX - 2).to_string();
        let cursor_token = [0xaa_u8; 32];
        transaction
            .execute(
                "INSERT INTO engram.hub_sync_heads (
                    tenant_id, site_id, robot_id, robot_boot_id,
                    active_session_id, active_session_epoch, current_cursor_token,
                    cursor_receipt_id, resolved_through_source_sequence,
                    durable_watermark, admission_scope, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6::text::numeric, $7, $8,
                           0, 9, 'local-development-only', ARRAY['fixture'])",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &robot_boot_id,
                    &active_session_id,
                    &maximum_epoch,
                    &cursor_token.as_slice(),
                    &cursor_receipt_id,
                ],
            )
            .await
            .unwrap();
        for (session_id, epoch) in [
            (previous_session_id, previous_epoch.as_str()),
            (active_session_id, maximum_epoch.as_str()),
        ] {
            transaction
                .execute(
                    "INSERT INTO engram.hub_sync_sessions (
                        tenant_id, site_id, robot_id, robot_boot_id,
                        session_id, session_epoch, selected_protocol_version,
                        admission_scope, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6::text::numeric,
                               'engram.sync.v1', 'local-development-only',
                               ARRAY['fixture'])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &session_id,
                        &epoch,
                    ],
                )
                .await
                .unwrap();
        }
        transaction
            .execute(
                "INSERT INTO engram.hub_sync_sessions (
                    tenant_id, site_id, robot_id, robot_boot_id,
                    session_id, session_epoch, selected_protocol_version,
                    admission_scope, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6::text::numeric,
                           'engram.sync.v1', 'local-development-only', ARRAY['*'])",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &robot_boot_id,
                    &wildcard_session_id,
                    &wildcard_epoch,
                ],
            )
            .await
            .unwrap();
        transaction
            .execute(
                "INSERT INTO engram.hub_sync_checkpoints (
                    tenant_id, site_id, robot_id, robot_boot_id, cursor_token,
                    cursor_receipt_id, created_by_session_id,
                    created_by_session_epoch, resolved_through_source_sequence,
                    durable_watermark, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7,
                           $8::text::numeric, 0, 9, ARRAY['fixture'])",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &robot_boot_id,
                    &cursor_token.as_slice(),
                    &cursor_receipt_id,
                    &active_session_id,
                    &maximum_epoch,
                ],
            )
            .await
            .unwrap();

        for (message_id, batch_id, digest_byte) in [
            (
                b"event-batch-message-1".as_slice(),
                b"event-batch-id-1".as_slice(),
                0x11_u8,
            ),
            (
                b"event-batch-message-2".as_slice(),
                b"event-batch-id-2".as_slice(),
                0x12_u8,
            ),
        ] {
            let digest = [digest_byte; 32];
            transaction
                .execute(
                    "INSERT INTO engram.hub_sync_operations (
                        tenant_id, site_id, robot_id, robot_boot_id, message_id,
                        operation_digest, batch_id, batch_sha256,
                        applied_session_id, applied_session_epoch,
                        committed_cursor_token, resolved_through_source_sequence,
                        durable_watermark, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $6, $8,
                               $9::text::numeric, $10, 0, 9, ARRAY['fixture'])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &message_id,
                        &digest.as_slice(),
                        &batch_id,
                        &active_session_id,
                        &maximum_epoch,
                        &cursor_token.as_slice(),
                    ],
                )
                .await
                .unwrap();
        }
        let wildcard_operation_digest = [0x13_u8; 32];
        transaction
            .execute(
                "INSERT INTO engram.hub_sync_operations (
                    tenant_id, site_id, robot_id, robot_boot_id, message_id,
                    operation_digest, batch_id, batch_sha256,
                    applied_session_id, applied_session_epoch,
                    committed_cursor_token, resolved_through_source_sequence,
                    durable_watermark, purpose_scope
                 ) VALUES ($1, $2, $3, $4, 'event-batch-message-wildcard'::bytea,
                           $5, 'event-batch-id-wildcard'::bytea, $5, $6,
                           $7::text::numeric, $8, 0, 9, ARRAY['*'])",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &robot_boot_id,
                    &wildcard_operation_digest.as_slice(),
                    &wildcard_session_id,
                    &wildcard_epoch,
                    &cursor_token.as_slice(),
                ],
            )
            .await
            .unwrap();
        for (message_id, input_index, status, reason, digest_byte) in [
            (
                b"event-batch-message-1".as_slice(),
                0_i16,
                "REJECTED",
                "UNKNOWN_SCHEMA",
                0x21_u8,
            ),
            (
                b"event-batch-message-1".as_slice(),
                1_i16,
                "QUARANTINED",
                "SCOPE_MISMATCH",
                0x22_u8,
            ),
            (
                b"event-batch-message-2".as_slice(),
                0_i16,
                "QUARANTINED",
                "SCOPE_MISMATCH",
                0x23_u8,
            ),
        ] {
            let exact_wire_sha256 = [digest_byte; 32];
            transaction
                .execute(
                    "INSERT INTO engram.hub_sync_event_results (
                        tenant_id, site_id, robot_id, robot_boot_id, message_id,
                        input_index, exact_wire_sha256, result_status,
                        reason_code, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9,
                               ARRAY['fixture'])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &message_id,
                        &input_index,
                        &exact_wire_sha256.as_slice(),
                        &status,
                        &reason,
                    ],
                )
                .await
                .unwrap();
        }
        let wildcard_wire_sha256 = [0x24_u8; 32];
        transaction
            .execute(
                "INSERT INTO engram.hub_sync_event_results (
                    tenant_id, site_id, robot_id, robot_boot_id, message_id,
                    input_index, exact_wire_sha256, result_status,
                    reason_code, purpose_scope
                 ) VALUES ($1, $2, $3, $4, 'event-batch-message-wildcard'::bytea,
                           0, $5, 'REJECTED', 'UNKNOWN_SCHEMA', ARRAY['*'])",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &robot_boot_id,
                    &wildcard_wire_sha256.as_slice(),
                ],
            )
            .await
            .unwrap();

        let source_created_at = DateTime::<Utc>::from_timestamp(1_700_000_000, 0).unwrap();
        let evidence_fixtures = [
            (
                Uuid::parse_str("01989abc-0000-7000-8000-000000000021").unwrap(),
                Uuid::parse_str("01989abc-0000-7000-8000-000000000031").unwrap(),
                0x31_u8,
                10_u64,
                "fixture",
            ),
            (
                Uuid::parse_str("01989abc-0000-7000-8000-000000000022").unwrap(),
                Uuid::parse_str("01989abc-0000-7000-8000-000000000032").unwrap(),
                0x32_u8,
                11_u64,
                "fixture",
            ),
            (
                Uuid::parse_str("01989abc-0000-7000-8000-000000000023").unwrap(),
                Uuid::parse_str("01989abc-0000-7000-8000-000000000033").unwrap(),
                0x33_u8,
                12_u64,
                "fixture",
            ),
            (
                Uuid::parse_str("01989abc-0000-7000-8000-000000000024").unwrap(),
                Uuid::parse_str("01989abc-0000-7000-8000-000000000034").unwrap(),
                0x34_u8,
                13_u64,
                "*",
            ),
        ];
        for (evidence_id, ticket_id, digest_byte, byte_size, purpose) in evidence_fixtures {
            let digest = [digest_byte; 32];
            let manifest_message_id = format!("evidence-manifest-{digest_byte}");
            let relative_path = format!("capture-{digest_byte}.mcap");
            transaction
                .execute(
                    "INSERT INTO engram.evidence_objects (
                        evidence_id, tenant_id, site_id, kind, uri, mime_type,
                        byte_size, sha256, created_at, retention_class,
                        privacy_class, source_actor_id, purpose_scope
                     ) VALUES ($1, $2, $3, 'MCAP', 'engram://fixture/sync',
                               'application/mcap', $4::text::numeric, $5, $6,
                               'AUDIT_REQUIRED', 'SITE_INTERNAL', $7,
                               ARRAY[$8])",
                    &[
                        &evidence_id,
                        &tenant_id,
                        &site_id,
                        &byte_size.to_string(),
                        &digest.as_slice(),
                        &source_created_at,
                        &robot_id,
                        &purpose,
                    ],
                )
                .await
                .unwrap();
            transaction
                .execute(
                    "INSERT INTO engram.hub_evidence_upload_tickets (
                        tenant_id, site_id, robot_id, robot_boot_id,
                        manifest_message_id, manifest_operation_digest,
                        ticket_id, evidence_id, evidence_kind, mime_type,
                        evidence_byte_size, evidence_sha256, source_created_at,
                        encrypted, key_reference, retention_class,
                        privacy_class, source_actor_id,
                        ticket_token_sha256, local_root_id, relative_path,
                        expires_at, applied_session_id, applied_session_epoch,
                        purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'MCAP',
                               'application/mcap', $9::text::numeric, $10, $11,
                               false, NULL, 'AUDIT_REQUIRED', 'SITE_INTERNAL', $3, $6,
                               'fixture-root', $12, clock_timestamp() + interval '10 minutes',
                               $13, $14::text::numeric, ARRAY[$15])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &manifest_message_id.as_bytes(),
                        &digest.as_slice(),
                        &ticket_id,
                        &evidence_id,
                        &byte_size.to_string(),
                        &digest.as_slice(),
                        &source_created_at,
                        &relative_path,
                        &active_session_id,
                        &maximum_epoch,
                        &purpose,
                    ],
                )
                .await
                .unwrap();
        }
        for (evidence_id, ticket_id, digest_byte, byte_size, purpose) in
            evidence_fixtures.into_iter().skip(1)
        {
            let digest = [digest_byte; 32];
            let object_version = format!("{digest_byte:02x}").repeat(32);
            transaction
                .execute(
                    "INSERT INTO engram.hub_evidence_upload_observations (
                        tenant_id, site_id, robot_id, robot_boot_id, ticket_id,
                        evidence_id, evidence_sha256, uploaded_bytes,
                        object_version, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7,
                               $8::text::numeric, $9, ARRAY[$10])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &ticket_id,
                        &evidence_id,
                        &digest.as_slice(),
                        &byte_size.to_string(),
                        &object_version,
                        &purpose,
                    ],
                )
                .await
                .unwrap();
        }
        for (
            receipt_index,
            (durable_evidence_id, durable_ticket_id, digest_byte, durable_byte_size, purpose),
        ) in evidence_fixtures.into_iter().enumerate().skip(2)
        {
            let durable_digest = [digest_byte; 32];
            let durable_object_version = format!("{digest_byte:02x}").repeat(32);
            let completion_message_id = format!("evidence-completion-{receipt_index}");
            transaction
                .execute(
                    "INSERT INTO engram.hub_evidence_durability_receipts (
                        tenant_id, site_id, robot_id, robot_boot_id,
                        completion_message_id, completion_operation_digest,
                        ticket_id, evidence_id, object_digest, durable_bytes,
                        verified_object_version, applied_session_id,
                        applied_session_epoch, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6,
                               $7, $8, $6, $9::text::numeric, $10, $11,
                               $12::text::numeric, ARRAY[$13])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &completion_message_id.as_bytes(),
                        &durable_digest.as_slice(),
                        &durable_ticket_id,
                        &durable_evidence_id,
                        &durable_byte_size.to_string(),
                        &durable_object_version,
                        &active_session_id,
                        &maximum_epoch,
                        &purpose,
                    ],
                )
                .await
                .unwrap();
        }

        let heartbeat_source_time = Timestamp {
            seconds: 1_700_000_010,
            nanos: 0,
        };
        let heartbeat_body = SyncHeartbeat {
            sent_at: Some(heartbeat_source_time),
            clock: None,
            last_local_source_sequence: 0,
            #[allow(deprecated)]
            last_acknowledged_source_sequence: 0,
            cursor: None,
            producer_revision: 1,
            runtime_observation: Some(EdgeRuntimeObservation {
                event_backlog: Some(EdgeRuntimeBacklog {
                    status: EdgeRuntimeObservationStatus::Reported as i32,
                    unresolved_count: 0,
                    unresolved_bytes: 0,
                }),
                evidence_backlog: Some(EdgeRuntimeBacklog {
                    status: EdgeRuntimeObservationStatus::Reported as i32,
                    unresolved_count: 0,
                    unresolved_bytes: 0,
                }),
                disk: Some(EdgeRuntimeDisk {
                    status: EdgeRuntimeObservationStatus::Reported as i32,
                    available_disk_bytes: Some(0),
                }),
                degraded: Some(engram_core::proto::EdgeRuntimeDegradedSnapshot {
                    mode: EdgeRuntimeDegradedMode::Normal as i32,
                    generation: 1,
                    reasons: Vec::new(),
                    envelope: Some(EdgeRuntimeOperationalEnvelope {
                        durable_capture: EdgeRuntimeDurableCapturePosture::NoAdditionalRestriction
                            as i32,
                        memory_reads: EdgeRuntimeMemoryReadPosture::NoAdditionalRestriction as i32,
                        verification: EdgeRuntimeVerificationPosture::NoAdditionalRestriction
                            as i32,
                        protected_actions:
                            EdgeRuntimeProtectedActionPosture::NoAdditionalRestriction as i32,
                    }),
                }),
                declared_artifacts: Vec::new(),
            }),
        };
        let heartbeat_wire = prost::Message::encode_to_vec(&heartbeat_body);
        let heartbeat_operation_digest = sync_operation_digest(
            BodyKind::Heartbeat.field_number(),
            heartbeat_wire.as_slice(),
        );
        let goodbye_source_time = Timestamp {
            seconds: 1_700_000_020,
            nanos: 0,
        };
        let goodbye_body = SyncGoodbye {
            safe_reason: "fixture close".to_owned(),
            clean_shutdown: true,
            producer_revision: 2,
            observed_at: Some(goodbye_source_time),
        };
        let goodbye_wire = prost::Message::encode_to_vec(&goodbye_body);
        let goodbye_operation_digest =
            sync_operation_digest(BodyKind::Goodbye.field_number(), goodbye_wire.as_slice());
        for (
            server_observation_id,
            message_id,
            operation_digest,
            producer_revision,
            observation_kind,
            observed_at,
            last_local_source_sequence,
            canonical_observation_bytes,
            transport_profile,
        ) in [
            (
                Uuid::parse_str("01989abc-0000-7000-8000-000000000014").unwrap(),
                b"runtime-heartbeat-message".as_slice(),
                heartbeat_operation_digest,
                1_u64,
                "HEARTBEAT",
                heartbeat_source_time,
                Some(0_u64),
                heartbeat_wire.as_slice(),
                "WORKLOAD_MTLS",
            ),
            (
                Uuid::parse_str("01989abc-0000-7000-8000-000000000015").unwrap(),
                b"runtime-goodbye-message".as_slice(),
                goodbye_operation_digest,
                2_u64,
                "GOODBYE",
                goodbye_source_time,
                None,
                goodbye_wire.as_slice(),
                "WORKLOAD_MTLS",
            ),
        ] {
            let last_local_source_sequence =
                last_local_source_sequence.map(|value| value.to_string());
            transaction
                .execute(
                    "INSERT INTO engram.hub_sync_runtime_observations (
                        tenant_id, site_id, robot_id, robot_boot_id, session_id,
                        session_epoch, server_observation_id, message_id,
                        operation_digest, producer_revision, observation_kind,
                        transport_profile, observed_at_seconds, observed_at_nanos,
                        last_local_source_sequence, canonical_observation_bytes,
                        purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6::text::numeric, $7, $8,
                               $9, $10::text::numeric, $11, $12, $13, $14,
                               $15::text::numeric, $16, ARRAY['fixture'])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &active_session_id,
                        &maximum_epoch,
                        &server_observation_id,
                        &message_id,
                        &operation_digest.as_slice(),
                        &producer_revision.to_string(),
                        &observation_kind,
                        &transport_profile,
                        &observed_at.seconds,
                        &observed_at.nanos,
                        &last_local_source_sequence,
                        &canonical_observation_bytes,
                    ],
                )
                .await
                .unwrap();
        }
        transaction.commit().await.unwrap();

        let response = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(PostgresInspectorData::new(ownership.clone())),
            )
            .unwrap(),
        )
        .oneshot(
            Request::builder()
                .uri("/v2/sync")
                .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        let robot = &body["robots"][0];
        let boot = &robot["boots"][0];
        assert_eq!(robot["robot_id"], robot_id.to_string());
        assert_eq!(robot["active_manifest"], Value::Null);
        assert_eq!(robot["connectivity_status"], "OFFLINE");
        assert_eq!(robot["edge_disk_status"], "REPORTED");
        assert_eq!(robot["runtime_observation"]["lifecycle"]["kind"], "GOODBYE");
        assert_ne!(
            robot["runtime_observation"]["lifecycle"]["observation_id"],
            robot["runtime_observation"]["heartbeat"]["observation_id"]
        );
        assert_eq!(
            robot["runtime_observation"]["heartbeat"]["event_queue"]["item_count"],
            "0"
        );
        assert_eq!(robot["controls_available"], false);
        assert_eq!(robot["boots"].as_array().unwrap().len(), 1);
        assert_eq!(boot["robot_boot_id"], robot_boot_id.to_string());
        assert_eq!(boot["active_session_epoch"], u64::MAX.to_string());
        assert_eq!(boot["session_count"], "3");
        assert_eq!(boot["resolved_through_source_sequence"], "0");
        assert_eq!(boot["durable_watermark"], "9");
        assert_eq!(boot["durable_beyond_contiguous_prefix"], true);
        assert_eq!(boot["event_batch_operation_count"], "3");
        assert_eq!(boot["event_results"]["accepted"], "0");
        assert_eq!(boot["event_results"]["duplicate"], "0");
        assert_eq!(boot["event_results"]["rejected"], "2");
        assert_eq!(boot["event_results"]["quarantined"], "2");
        assert_eq!(boot["evidence"]["ticket_count"], "4");
        assert_eq!(boot["evidence"]["upload_observation_count"], "3");
        assert_eq!(boot["evidence"]["durability_receipt_count"], "2");
        assert_eq!(
            boot["evidence"]["tickets_without_upload_observation_count"],
            "1"
        );
        assert_eq!(
            boot["evidence"]["uploads_without_durability_receipt_count"],
            "1"
        );

        // Exercise all six SQL sentinel/count columns with a deliberately low
        // fetch limit. The public call above proves exact and wildcard rows are
        // both included; the production-limit test below proves HTTP 413 and
        // no partial envelope at the real 16,385-row sentinel.
        let mut bounds_client = ownership.connect().await.unwrap();
        let bounds_transaction = bounds_client.transaction().await.unwrap();
        ownership
            .scope_transaction(&bounds_transaction)
            .await
            .unwrap();
        for (fetch_limit, expected) in [
            (1_i64, ["1", "1", "1", "1", "1", "1"]),
            (2_i64, ["2", "2", "2", "2", "2", "2"]),
            (5_i64, ["3", "3", "4", "4", "3", "2"]),
        ] {
            let bounds = bounds_transaction
                .query_one(SYNC_INDEX_BOUNDS_QUERY, &[&fetch_limit])
                .await
                .unwrap();
            let actual = std::array::from_fn::<String, 6, _>(|index| bounds.get(index + 2));
            assert_eq!(
                actual,
                expected.map(str::to_owned),
                "retained-history sentinel columns diverged at limit {fetch_limit}"
            );
        }
        bounds_transaction.rollback().await.unwrap();

        // Keep a high-volume history for another purpose on this exact boot. The
        // Inspector query must not walk these RLS-hidden rows before finding the
        // bounded fixture-purpose result window.
        let hidden_results_transaction = admin.transaction().await.unwrap();
        for operation_index in 0..20_u8 {
            let message_id = format!("hidden-event-message-{operation_index}").into_bytes();
            let batch_id = format!("hidden-event-batch-{operation_index}").into_bytes();
            let digest = [0xde_u8; 32];
            hidden_results_transaction
                .execute(
                    "INSERT INTO engram.hub_sync_operations (
                        tenant_id, site_id, robot_id, robot_boot_id, message_id,
                        operation_digest, batch_id, batch_sha256,
                        applied_session_id, applied_session_epoch,
                        committed_cursor_token, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $6, $8,
                               $9::text::numeric, $10, ARRAY['other-purpose'])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &message_id,
                        &digest.as_slice(),
                        &batch_id,
                        &active_session_id,
                        &maximum_epoch,
                        &cursor_token.as_slice(),
                    ],
                )
                .await
                .unwrap();
        }
        for (message_id, first_hidden_index) in [
            (b"event-batch-message-1".as_slice(), 2_i16),
            (b"event-batch-message-2".as_slice(), 1_i16),
        ] {
            for input_index in first_hidden_index..=63 {
                let exact_wire_sha256 = [0xdd_u8; 32];
                hidden_results_transaction
                    .execute(
                        "INSERT INTO engram.hub_sync_event_results (
                            tenant_id, site_id, robot_id, robot_boot_id, message_id,
                            input_index, exact_wire_sha256, result_status, reason_code,
                            purpose_scope
                         ) VALUES ($1, $2, $3, $4, $5, $6, $7,
                                   'REJECTED', 'UNKNOWN_SCHEMA', ARRAY['other-purpose'])",
                        &[
                            &tenant_id,
                            &site_id,
                            &robot_id,
                            &robot_boot_id,
                            &message_id,
                            &input_index,
                            &exact_wire_sha256.as_slice(),
                        ],
                    )
                    .await
                    .unwrap();
            }
        }
        for operation_index in 0..20_u8 {
            let message_id = format!("hidden-event-message-{operation_index}").into_bytes();
            for input_index in 0_i16..=63 {
                let exact_wire_sha256 = [0xdf_u8; 32];
                hidden_results_transaction
                    .execute(
                        "INSERT INTO engram.hub_sync_event_results (
                            tenant_id, site_id, robot_id, robot_boot_id, message_id,
                            input_index, exact_wire_sha256, result_status, reason_code,
                            purpose_scope
                         ) VALUES ($1, $2, $3, $4, $5, $6, $7,
                                   'REJECTED', 'UNKNOWN_SCHEMA', ARRAY['other-purpose'])",
                        &[
                            &tenant_id,
                            &site_id,
                            &robot_id,
                            &robot_boot_id,
                            &message_id,
                            &input_index,
                            &exact_wire_sha256.as_slice(),
                        ],
                    )
                    .await
                    .unwrap();
            }
        }
        hidden_results_transaction
            .batch_execute("ANALYZE engram.hub_sync_event_results")
            .await
            .unwrap();
        hidden_results_transaction.commit().await.unwrap();

        let hidden_history_response = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(PostgresInspectorData::new(ownership.clone())),
            )
            .unwrap(),
        )
        .oneshot(
            Request::builder()
                .uri("/v1/sync")
                .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(hidden_history_response.status(), StatusCode::OK);
        let hidden_history_body = json_body(hidden_history_response).await;
        let visible_boot = &hidden_history_body["robots"][0]["boots"][0];
        assert_eq!(visible_boot["event_results"]["rejected"], "2");
        assert_eq!(visible_boot["event_results"]["quarantined"], "2");

        let mut explain_client = ownership.connect().await.unwrap();
        let explain_transaction = explain_client.transaction().await.unwrap();
        ownership
            .scope_transaction(&explain_transaction)
            .await
            .unwrap();
        let plan_rows = explain_transaction
            .query(
                &format!("EXPLAIN (ANALYZE, COSTS OFF, SUMMARY OFF) {SYNC_EVENT_ERROR_QUERY}"),
                &[&robot_id, &robot_boot_id, &"fixture"],
            )
            .await
            .unwrap();
        let plan = plan_rows
            .iter()
            .map(|row| row.get::<_, String>(0))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            plan.contains("hub_sync_event_results_error_inspector_idx"),
            "bounded error query lost its purpose-aware index access path:\n{plan}"
        );
        assert!(
            !plan.contains("Rows Removed by Filter:"),
            "RLS-hidden other-purpose history was scanned by the error query:\n{plan}"
        );
        let fetched_rows = explain_transaction
            .query(
                SYNC_EVENT_ERROR_QUERY,
                &[&robot_id, &robot_boot_id, &"fixture"],
            )
            .await
            .unwrap();
        assert!(fetched_rows.len() <= 65);
        let history_fetch_limit = 16_385_i64;
        let bounds_plan_rows = explain_transaction
            .query(
                &format!("EXPLAIN (ANALYZE, COSTS OFF, SUMMARY OFF) {SYNC_INDEX_BOUNDS_QUERY}"),
                &[&history_fetch_limit],
            )
            .await
            .unwrap();
        let bounds_plan = bounds_plan_rows
            .iter()
            .map(|row| row.get::<_, String>(0))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            bounds_plan.contains("hub_sync_event_results_fleet_inspector_idx"),
            "fleet sentinel lost its purpose-first Event-result access path:\n{bounds_plan}"
        );
        assert!(
            !bounds_plan.contains("Rows Removed by Filter: 20")
                && !bounds_plan.contains("Rows Removed by Filter: 1405"),
            "fleet sentinel scanned the hostile hidden history:\n{bounds_plan}"
        );
        explain_transaction.rollback().await.unwrap();

        let event_error_app = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(PostgresInspectorData::new(Arc::new(
                    OwnershipStore::test_candidate(
                        &database_url,
                        tenant_id,
                        site_id,
                        actor_id,
                        "fixture",
                    ),
                ))),
            )
            .unwrap(),
        );
        let event_error_response = event_error_app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/v1/sync/{robot_id}/boots/{robot_boot_id}/event-errors"
                    ))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(event_error_response.status(), StatusCode::OK);
        let event_error_body = json_body(event_error_response).await;
        assert_eq!(event_error_body["included_error_count"], "4");
        assert_eq!(event_error_body["more_errors_available"], false);
        assert_eq!(event_error_body["diagnosis"], "CAUSES_FOUND");
        let causes = event_error_body["causes"].as_array().unwrap();
        assert_eq!(causes.len(), 2);
        let rejected = causes
            .iter()
            .find(|cause| cause["result_status"] == "REJECTED")
            .unwrap();
        assert_eq!(rejected["reason_code"], "UNKNOWN_SCHEMA");
        assert_eq!(rejected["recent_occurrence_count"], "2");
        let quarantined = causes
            .iter()
            .find(|cause| cause["result_status"] == "QUARANTINED")
            .unwrap();
        assert_eq!(quarantined["reason_code"], "SCOPE_MISMATCH");
        assert_eq!(quarantined["recent_occurrence_count"], "2");
        let event_error_serialized = serde_json::to_string(&event_error_body).unwrap();
        for private_name in [
            "message_id",
            "input_index",
            "exact_wire_sha256",
            "purpose_scope",
        ] {
            assert!(!event_error_serialized.contains(private_name));
        }

        let hidden_error_response = event_error_app
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/v1/sync/{robot_id}/boots/{hidden_boot_id}/event-errors"
                    ))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hidden_error_response.status(), StatusCode::NOT_FOUND);
        let serialized = serde_json::to_string(&body).unwrap();
        assert!(!serialized.contains(&hidden_boot_id.to_string()));
        assert!(!serialized.contains("current_cursor_token"));
        assert!(!serialized.contains(&"aa".repeat(32)));

        let malformed_runtime_transaction = admin.transaction().await.unwrap();
        malformed_runtime_transaction
            .batch_execute(
                "ALTER TABLE engram.hub_sync_runtime_observations
                 DISABLE TRIGGER USER",
            )
            .await
            .unwrap();
        let updated_runtime_rows = malformed_runtime_transaction
            .execute(
                "UPDATE engram.hub_sync_runtime_observations
                    SET canonical_observation_bytes = $1
                  WHERE server_observation_id = $2",
                &[
                    &b"malformed-runtime-body".as_slice(),
                    &Uuid::parse_str("01989abc-0000-7000-8000-000000000014").unwrap(),
                ],
            )
            .await
            .unwrap();
        assert_eq!(updated_runtime_rows, 1);
        malformed_runtime_transaction
            .batch_execute(
                "ALTER TABLE engram.hub_sync_runtime_observations
                 ENABLE TRIGGER USER",
            )
            .await
            .unwrap();
        malformed_runtime_transaction.commit().await.unwrap();

        let malformed_runtime_response = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(PostgresInspectorData::new(ownership.clone())),
            )
            .unwrap(),
        )
        .oneshot(
            Request::builder()
                .uri("/v2/sync")
                .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(malformed_runtime_response.status(), StatusCode::OK);
        let malformed_runtime_body = json_body(malformed_runtime_response).await;
        assert_eq!(
            malformed_runtime_body["robots"][0]["connectivity_status"],
            "UNKNOWN"
        );
        assert_eq!(
            malformed_runtime_body["robots"][0]["runtime_observation"],
            Value::Null
        );
        assert_eq!(
            malformed_runtime_body["robots"][0]["edge_event_backlog_status"],
            "NOT_REPORTED"
        );
        assert!(!serde_json::to_string(&malformed_runtime_body)
            .unwrap()
            .contains("OFFLINE"));

        // The Inspector index/query use purpose_scope[1]. Exercise the
        // database contract directly so PostgreSQL's array dimensions,
        // lower bounds, null elements, and token shape cannot invalidate
        // that expression-level assumption.
        let shape_transaction = admin.transaction().await.unwrap();
        for (case_index, (label, purpose_scope, accepted)) in [
            ("canonical fixture", "ARRAY['fixture']::text[]", true),
            ("canonical wildcard", "ARRAY['*']::text[]", true),
            ("zero-based singleton", "'[0:0]={fixture}'::text[]", false),
            (
                "one-element multidimensional",
                "ARRAY[ARRAY['fixture']]::text[]",
                false,
            ),
            ("null singleton", "ARRAY[NULL::text]::text[]", false),
            ("empty token", "ARRAY['']::text[]", false),
            (
                "leading whitespace token",
                "ARRAY[' fixture']::text[]",
                false,
            ),
            ("non-ASCII token", "ARRAY['fïxture']::text[]", false),
            ("oversized token", "ARRAY[repeat('x', 257)]::text[]", false),
            (
                "multiple tokens",
                "ARRAY['fixture', 'other']::text[]",
                false,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            shape_transaction
                .batch_execute("SAVEPOINT purpose_scope_shape")
                .await
                .unwrap();
            let operation_message_id = format!("purpose-shape-operation-{case_index}");
            let operation_digest = [0xb0_u8 + u8::try_from(case_index).unwrap(); 32];
            let batch_id = format!("purpose-shape-batch-{case_index}");
            shape_transaction
                .execute(
                    "INSERT INTO engram.hub_sync_operations (
                        tenant_id, site_id, robot_id, robot_boot_id, message_id,
                        operation_digest, batch_id, batch_sha256,
                        applied_session_id, applied_session_epoch,
                        committed_cursor_token, resolved_through_source_sequence,
                        durable_watermark, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $6, $8,
                               $9::text::numeric, $10, 0, 9, ARRAY['fixture'])",
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &operation_message_id.as_bytes(),
                        &operation_digest.as_slice(),
                        &batch_id.as_bytes(),
                        &active_session_id,
                        &maximum_epoch,
                        &cursor_token.as_slice(),
                    ],
                )
                .await
                .unwrap();
            let exact_wire_sha256 = [0xa1_u8; 32];
            let input_index = 2_i16;
            let result = shape_transaction
                .execute(
                    &format!(
                        "INSERT INTO engram.hub_sync_event_results (
                            tenant_id, site_id, robot_id, robot_boot_id, message_id,
                            input_index, exact_wire_sha256, result_status, reason_code,
                            purpose_scope
                         ) VALUES ($1, $2, $3, $4, $5, $6, $7,
                                   'REJECTED', 'UNKNOWN_SCHEMA', {purpose_scope})"
                    ),
                    &[
                        &tenant_id,
                        &site_id,
                        &robot_id,
                        &robot_boot_id,
                        &operation_message_id.as_bytes(),
                        &input_index,
                        &exact_wire_sha256.as_slice(),
                    ],
                )
                .await;
            if accepted {
                result.unwrap_or_else(|error| {
                    panic!("{label} purpose scope must be accepted: {error}")
                });
            } else {
                let error = result.expect_err("noncanonical purpose scope must be rejected");
                assert_eq!(
                    error
                        .as_db_error()
                        .and_then(tokio_postgres::error::DbError::constraint),
                    Some("hub_sync_event_results_single_purpose_scope_check"),
                    "{label} failed for the wrong reason"
                );
            }
            shape_transaction
                .batch_execute("ROLLBACK TO SAVEPOINT purpose_scope_shape")
                .await
                .unwrap();
        }
        shape_transaction.rollback().await.unwrap();

        // The fleet response is exact rather than truncated. Once one scoped
        // retained-history domain exceeds its explicit budget, fail the whole
        // read before aggregating an unbounded history.
        let overflow_transaction = admin.transaction().await.unwrap();
        overflow_transaction
            .execute(
                "INSERT INTO engram.hub_sync_operations (
                    tenant_id, site_id, robot_id, robot_boot_id, message_id,
                    operation_digest, batch_id, batch_sha256,
                    applied_session_id, applied_session_epoch,
                    committed_cursor_token, purpose_scope
                 )
                 SELECT $1, $2, $3, $4,
                        convert_to('fleet-limit-operation-' || series::text, 'UTF8'),
                        decode(repeat('ab', 32), 'hex'),
                        convert_to('fleet-limit-batch-' || series::text, 'UTF8'),
                        decode(repeat('ab', 32), 'hex'),
                        $5, $6::text::numeric, $7, ARRAY['fixture']
                   FROM generate_series(1, 257) AS series",
                &[
                    &tenant_id,
                    &site_id,
                    &robot_id,
                    &robot_boot_id,
                    &active_session_id,
                    &maximum_epoch,
                    &cursor_token.as_slice(),
                ],
            )
            .await
            .unwrap();
        overflow_transaction
            .execute(
                "INSERT INTO engram.hub_sync_event_results (
                    tenant_id, site_id, robot_id, robot_boot_id, message_id,
                    input_index, exact_wire_sha256, result_status, reason_code,
                    purpose_scope
                 )
                 SELECT $1, $2, $3, $4,
                        convert_to('fleet-limit-operation-' || operation::text, 'UTF8'),
                        input_index::smallint,
                        decode(repeat('cd', 32), 'hex'),
                        'REJECTED', 'UNKNOWN_SCHEMA', ARRAY['fixture']
                   FROM generate_series(1, 257) AS operation
                  CROSS JOIN generate_series(0, 63) AS input_index",
                &[&tenant_id, &site_id, &robot_id, &robot_boot_id],
            )
            .await
            .unwrap();
        overflow_transaction.commit().await.unwrap();

        let overflow_response = router(
            InspectorHttpState::enabled(
                CAPABILITY,
                Arc::new(PostgresInspectorData::new(ownership.clone())),
            )
            .unwrap(),
        )
        .oneshot(
            Request::builder()
                .uri("/v1/sync")
                .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(overflow_response.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let overflow_body = json_body(overflow_response).await;
        assert_eq!(overflow_body["error"]["code"], "ENGRAM_RESOURCE_LIMIT");
        assert_eq!(
            overflow_body["error"]["suggested_recovery"],
            "Contact the site administrator; this endpoint cannot safely represent the current scoped fleet or retained history and returns no partial result."
        );
        assert!(
            overflow_body.get("robots").is_none(),
            "a resource-limit response must not publish a partial fleet"
        );
    }

    #[tokio::test]
    async fn entity_resource_preserves_exact_cuts_and_every_disputed_alternative() {
        let app = test_router(CAPABILITY, fixture());
        let response = app
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/v1/entities/{ENTITY_ID}?world_at=2026-08-05T12%3A34%3A56.123456789Z&recorded_as_of=2026-08-06T01%3A02%3A03.000000004Z"
                    ))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(
            body["contract_version"],
            "engram.inspector-lineage/draft-v1"
        );
        assert_eq!(
            body["record_time_basis"],
            "DATABASE_PRE_COMMIT_RECORDER_STAMP"
        );
        assert_eq!(body["focus"], json!({"kind": "ENTITY", "id": ENTITY_ID}));
        assert_eq!(
            body["query"]["world_at"],
            json!({
                "seconds": "1785933296",
                "nanos": 123_456_789,
                "rfc3339": "2026-08-05T12:34:56.123456789Z"
            })
        );
        assert_eq!(
            body["query"]["recorded_as_of"],
            json!({
                "seconds": "1785978123",
                "nanos": 4,
                "rfc3339": "2026-08-06T01:02:03.000000004Z"
            })
        );
        assert_eq!(body["entity"]["projection_record_time_evaluated"], false);
        assert_eq!(body["entity"]["entity_type"], Value::Null);
        assert_eq!(body["entity"]["status"], Value::Null);
        assert_eq!(body["entity"]["display_name"], Value::Null);
        assert_eq!(body["entity"]["privacy_scope"], json!([]));
        assert_eq!(body["entity"]["purpose_scope"], json!([]));
        assert_eq!(body["entity"]["aliases"], json!([]));
        assert_eq!(body["belief"]["status"], "DISPUTED");
        assert_eq!(
            body["belief"]["alternative_values"],
            json!([
                {"kind": "ENTITY", "entity_id": ALICE_ID},
                {"kind": "ENTITY", "entity_id": BOB_ID}
            ])
        );
        assert_eq!(
            body["conflicts"][0]["alternative_values"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            body["belief_history"][0]["recorded_at"]["seconds"],
            "1785542402"
        );
        assert_ne!(
            body["belief_history"][0]["recorded_at"],
            body["belief_history"][0]["computed_at"]
        );
    }

    #[tokio::test]
    async fn claim_and_belief_resources_share_the_capability_first_contract() {
        for (resource, id, expected_kind) in [
            ("claims", "01950000-0000-7000-8000-000000000701", "CLAIM"),
            ("beliefs", "01950000-0000-7000-8000-000000000801", "BELIEF"),
        ] {
            let response = test_router(CAPABILITY, fixture())
                .oneshot(
                    Request::builder()
                        .uri(format!("/v1/{resource}/{id}"))
                        .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = json_body(response).await;
            assert_eq!(body["focus"], json!({"kind": expected_kind, "id": id}));
            assert_eq!(body["authority_evaluated"], false);
        }
    }

    #[test]
    fn exact_cut_helpers_are_inclusive_for_record_time_and_half_open_for_world_time() {
        assert!(time_at_or_before((10, 5), (10, 5)));
        assert!(!time_at_or_before((10, 6), (10, 5)));
        let interval = TimeIntervalDto {
            start: exact(10, 5),
            end: Some(exact(20, 0)),
        };
        assert!(interval_contains(&interval, &exact(10, 5)));
        assert!(interval_contains(&interval, &exact(19, 999_999_999)));
        assert!(!interval_contains(&interval, &exact(20, 0)));
    }

    #[test]
    fn belief_segment_selection_preserves_disputes_and_reports_no_world_match() {
        let disputed = segment_fixture("DISPUTED", None, 10, Some(20));
        let parsed = belief_segment(&disputed).unwrap();
        assert!(parsed.selected_value.is_none());
        assert_eq!(parsed.alternative_values.len(), 2);
        assert!(select_belief_segment(&[&disputed], Some(&exact(20, 0)))
            .unwrap()
            .is_none());

        let selected = json!({"entity_id": ALICE_ID});
        let malformed = segment_fixture("DISPUTED", Some(&selected), 10, None);
        assert_eq!(
            belief_segment(&malformed).unwrap_err(),
            InspectorReadError::InvalidStoredState
        );
        let mut one_alternative = segment_fixture("DISPUTED", None, 10, None);
        one_alternative["alternative_values"] = json!([{"entity_id": ALICE_ID}]);
        assert_eq!(
            belief_segment(&one_alternative).unwrap_err(),
            InspectorReadError::InvalidStoredState
        );
    }

    #[test]
    fn ambiguous_belief_resolution_and_empty_belief_focus_fail_closed() {
        let first = Uuid::parse_str("01950000-0000-7000-8000-000000000801").unwrap();
        let second = Uuid::parse_str("01950000-0000-7000-8000-000000000802").unwrap();
        assert_eq!(
            require_unambiguous_ids([first, second]),
            Err(InspectorReadError::Ambiguous)
        );
        assert!(!focus_has_resource(FocusKind::Belief, false));
        assert!(focus_has_resource(FocusKind::Entity, false));
        assert!(focus_has_resource(FocusKind::Claim, false));
        let query = InspectorQuery {
            world_at: Some(exact(20, 0)),
            recorded_as_of: Some(exact(30, 0)),
        };
        let immutable_claim_query = claim_query_for_focus(FocusKind::Claim, &query);
        assert!(immutable_claim_query.world_at.is_none());
        assert_eq!(immutable_claim_query.recorded_as_of, query.recorded_as_of);

        let mut links = BeliefLinks::default();
        assert_eq!(
            correction_propagation_state(first, second, &links),
            "ACCEPTED_PENDING_PROJECTION"
        );
        links.replay_claim_ids.insert(first);
        links.replay_edge_ids.insert(second);
        assert_eq!(
            correction_propagation_state(first, second, &links),
            "PROJECTED"
        );
    }

    #[test]
    fn structural_reasons_distinguish_probability_only_revisions() {
        let previous = belief_segment(&segment_fixture("DISPUTED", None, 10, None)).unwrap();
        let mut changed_json = segment_fixture("DISPUTED", None, 10, None);
        changed_json["probability"] = json!(0.500_000_000_000_000_1);
        let changed = belief_segment(&changed_json).unwrap();
        assert_eq!(
            structural_change_reasons(Some(&previous), &changed).unwrap(),
            vec!["PROBABILITY_CHANGED"]
        );
        assert_eq!(
            structural_change_reasons(Some(&previous), &previous).unwrap(),
            vec!["RECOMPUTED_EQUIVALENT_PROJECTION"]
        );
    }

    #[test]
    fn pair_validator_runs_name_the_counterpart_for_each_claim() {
        let first = Uuid::parse_str("01950000-0000-7000-8000-000000000701").unwrap();
        let second = Uuid::parse_str("01950000-0000-7000-8000-000000000702").unwrap();
        let run = ClaimValidatorRunDto {
            validator_kind: "CLAIM_RELATION".to_owned(),
            validation_target_kind: "CLAIM_PAIR".to_owned(),
            contract_version: 1,
            validator_version: "fixture/v1".to_owned(),
            verdict: "PASS".to_owned(),
            reason_codes: vec![],
            evaluated_at: exact(30, 4),
            other_target_claim_id: None,
            relation_edge_id: None,
        };
        assert_eq!(
            validator_run_for_focal_claim(&run, first, Some(second), first)
                .unwrap()
                .other_target_claim_id,
            Some(second)
        );
        assert_eq!(
            validator_run_for_focal_claim(&run, first, Some(second), second)
                .unwrap()
                .other_target_claim_id,
            Some(first)
        );
        assert_eq!(
            validator_run_for_focal_claim(&run, first, Some(first), first).unwrap_err(),
            InspectorReadError::InvalidStoredState
        );
    }

    async fn json_body(response: axum::response::Response) -> Value {
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn event_fixture() -> EventJson {
        let mut event = signed_event_fixture();
        let mut first = event.evidence_refs.first().cloned().unwrap();
        first.evidence_id = Uuid::parse_str("0195abcd-0000-7000-8000-abcdef000701")
            .unwrap()
            .as_bytes()
            .to_vec();
        let mut second = first.clone();
        second.evidence_id = Uuid::parse_str("0195abcd-0000-7000-8000-abcdef000702")
            .unwrap()
            .as_bytes()
            .to_vec();
        event.evidence_refs = vec![first, second];
        let mut event = EventJson::from_envelope(LOCAL_ADMISSION_SCOPE, event)
            .unwrap_or_else(|_| panic!("fixture Event must serialize"));
        event
            .mark_exact_mcap_available(0)
            .unwrap_or_else(|_| panic!("first fixture reference exists"));
        event
            .mark_exact_mcap_available(1)
            .unwrap_or_else(|_| panic!("second fixture reference exists"));
        event
    }

    fn signed_event_fixture() -> EventEnvelope {
        let mut event = EventEnvelope::decode(
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/golden_event.pb"
            ))
            .as_slice(),
        )
        .unwrap();
        event.event_id = Uuid::parse_str(EVENT_ID).unwrap().as_bytes().to_vec();
        event
    }

    fn fixture() -> InspectorEnvelope {
        serde_json::from_value(json!({
            "contract_version": "engram.inspector-lineage/draft-v1",
            "authority_evaluated": false,
            "access_profile": "engram.local-memory-inspector-capability/v1",
            "record_time_basis": "DATABASE_PRE_COMMIT_RECORDER_STAMP",
            "focus": {"kind": "ENTITY", "id": ENTITY_ID},
            "query": {"world_at": null, "recorded_as_of": null},
            "entity": {
                "entity_id": ENTITY_ID,
                "projection_record_time_evaluated": true,
                "entity_type": "OBJECT_INSTANCE",
                "status": "ACTIVE",
                "canonical_name": null,
                "display_name": "Blue mug",
                "created_at": {"seconds": "1785542400", "nanos": 0, "rfc3339": "2026-08-01T00:00:00.000000000Z"},
                "retired_at": null,
                "privacy_scope": ["HOUSEHOLD"],
                "purpose_scope": ["household"],
                "privacy_class": "PERSONAL",
                "aliases": [],
                "identity_hypotheses": [],
                "merge_split_lineage": []
            },
            "claims": [],
            "belief": {
                "belief_id": "01950000-0000-7000-8000-000000000801",
                "projection_revision": "2",
                "selected_value": null,
                "alternative_values": [
                    {"kind": "ENTITY", "entity_id": ALICE_ID},
                    {"kind": "ENTITY", "entity_id": BOB_ID}
                ],
                "probability": 0.5,
                "status": "DISPUTED",
                "subject_entity_id": ENTITY_ID,
                "predicate": "owned_by",
                "valid_time": {"start": {"seconds": "1785542400", "nanos": 0, "rfc3339": "2026-08-01T00:00:00.000000000Z"}, "end": null},
                "evaluated_at": {"seconds": "1785933296", "nanos": 123_456_789, "rfc3339": "2026-08-05T12:34:56.123456789Z"},
                "computed_at": {"seconds": "1785933296", "nanos": 123_456_789, "rfc3339": "2026-08-05T12:34:56.123456789Z"},
                "versions": {"projection": "fixture/v1", "adjudicator": "fixture/v1"},
                "scope": {
                    "tenant_id": "01950000-0000-7000-8000-000000000501",
                    "site_id": "01950000-0000-7000-8000-000000000502",
                    "organization_scope_id": null,
                    "household_scope_id": null,
                    "user_scope_id": null,
                    "robot_scope_id": null,
                    "task_scope_id": null,
                    "purpose": "household",
                    "visibility_groups": []
                },
                "privacy_class": "PERSONAL",
                "supporting_claim_ids": [],
                "contradicting_claim_ids": [],
                "unresolved_claim_ids": [],
                "claim_edge_ids": [],
                "independent_evidence_count": 0,
                "dominant_evidence_roots": [],
                "evidence_refs": []
            },
            "belief_history": [{
                "belief_history_id": "01950000-0000-7000-8000-000000000802",
                "projection_revision": "1",
                "selected_value": {"kind": "ENTITY", "entity_id": ALICE_ID},
                "alternative_values": [],
                "probability": 0.9,
                "status": "PROVISIONAL",
                "valid_time": {"start": {"seconds": "1785542400", "nanos": 0, "rfc3339": "2026-08-01T00:00:00.000000000Z"}, "end": null},
                "evaluated_at": {"seconds": "1785542400", "nanos": 0, "rfc3339": "2026-08-01T00:00:00.000000000Z"},
                "computed_at": {"seconds": "1785542401", "nanos": 0, "rfc3339": "2026-08-01T00:00:01.000000000Z"},
                "recorded_at": {"seconds": "1785542402", "nanos": 0, "rfc3339": "2026-08-01T00:00:02.000000000Z"},
                "versions": {"projection": "fixture/v1", "adjudicator": "fixture/v1"},
                "supporting_claim_ids": [],
                "contradicting_claim_ids": [],
                "unresolved_claim_ids": [],
                "validator_runs": [],
                "change_reason_codes": []
            }],
            "conflicts": [{
                "belief_id": "01950000-0000-7000-8000-000000000801",
                "status": "UNRESOLVED",
                "summary": "Two active ownership claims remain unresolved.",
                "alternative_values": [
                    {"kind": "ENTITY", "entity_id": ALICE_ID},
                    {"kind": "ENTITY", "entity_id": BOB_ID}
                ],
                "contradicting_claim_ids": [],
                "unresolved_claim_ids": []
            }],
            "corrections": []
        })).unwrap()
    }

    fn exact(seconds: i64, nanos: i32) -> ExactTime {
        ExactTime::from_parts(seconds, nanos).unwrap()
    }

    fn segment_fixture(
        status: &str,
        selected_value: Option<&Value>,
        start_seconds: i64,
        end_seconds: Option<i64>,
    ) -> Value {
        json!({
            "selected_value": selected_value,
            "alternative_values": [
                {"entity_id": ALICE_ID},
                {"entity_id": BOB_ID}
            ],
            "probability": 0.5,
            "status": status,
            "valid_time": {
                "start": {"seconds": start_seconds, "nanos": 0},
                "end": end_seconds.map(|seconds| json!({"seconds": seconds, "nanos": 0}))
            },
            "projection_version": "fixture/v1",
            "adjudicator_version": "fixture/v1",
            "lineage": {
                "supporting_claim_ids": [],
                "contradicting_claim_ids": [],
                "unresolved_claim_ids": [],
                "claim_relations": [],
                "evidence_relations": []
            }
        })
    }
}

#[cfg(test)]
#[path = "inspector/world_tests.rs"]
mod world_tests;

#[cfg(test)]
#[path = "inspector/native_identity_tests.rs"]
mod native_identity_tests;

#[cfg(test)]
#[path = "inspector/native_evidence_tests.rs"]
mod native_evidence_tests;
