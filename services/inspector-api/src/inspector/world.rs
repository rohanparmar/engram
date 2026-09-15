//! Buffered canonical world consumption and separately scoped native identity reads.
use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use engram_core::claim::{ClaimScope, ExactTimestamp, Predicate};
use engram_core::entity::EntityId;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_hub::claims::ClaimStoreContext;
use engram_hub::homewalk::admission::{
    CapabilitySecret, HomewalkAdmissionError, HomewalkAdmissionStore, MeasurementProfile,
    NativeEvidenceReadError, NativeEvidenceSelection, NativeHumanTeaching, NativeImportOwner,
    NativeReadCandidates, NativeReadConsumption, NativeReviewQualification, NativeSourceEvidence,
};
use engram_projection_engine::{
    read_world_memory, read_world_memory_diff, RebuildError, RebuildPoint, WorldDiffRequest,
    WorldDiffResult, WorldReadEntry, WorldReadRequest, WorldReadResult,
};
use engram_state::starter::{StarterProfile, StarterProjectionTarget};
use tokio::sync::Mutex;
use uuid::Uuid;

use super::PostgresInspectorData;
use crate::ownership::OwnershipStore;

pub(crate) type WorldReadFuture<'a> =
    Pin<Box<dyn Future<Output = Result<InspectorWorldView, InspectorWorldError>> + Send + 'a>>;
pub(crate) type NativeIdentityReadFuture<'a> = Pin<
    Box<
        dyn Future<Output = Result<Vec<NativeReviewQualification>, InspectorWorldError>>
            + Send
            + 'a,
    >,
>;
pub(crate) struct NativeMeasurementRead {
    pub(super) report: NativeReviewQualification,
    pub(super) artifacts: [engram_core::proto::HomewalkArtifactReference; 3],
}
pub(crate) type NativeMeasurementReadFuture<'a> =
    Pin<Box<dyn Future<Output = Result<NativeMeasurementRead, InspectorWorldError>> + Send + 'a>>;
pub(crate) type NativeEvidenceReadFuture<'a> =
    Pin<Box<dyn Future<Output = Result<NativeSourceEvidence, InspectorWorldError>> + Send + 'a>>;
pub(crate) type NativeTeachingReadFuture<'a> =
    Pin<Box<dyn Future<Output = Result<NativeHumanTeaching, InspectorWorldError>> + Send + 'a>>;
type NativeExplanation = (
    Vec<NativeReviewQualification>,
    Option<[engram_core::proto::HomewalkArtifactReference; 3]>,
);
type WorldSourceDependencies = (Vec<(Uuid, Option<u32>)>, Vec<Uuid>);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InspectorWorldError {
    OwnerUnavailable,
    AccessDenied,
    InvalidRequest,
    ResourceLimit,
    InvalidStoredState,
    Database,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WorldObservationStatus {
    OwnerUnavailable,
}
#[derive(Clone, Copy)]
pub(crate) enum InspectorWorldMode {
    Current,
    RecordedThrough(ExactTimestamp),
    Diff {
        before: ExactTimestamp,
        after: ExactTimestamp,
    },
}
#[derive(Clone, Copy)]
pub(crate) struct InspectorWorldKey {
    subject: EntityId,
    profile: StarterProfile,
}
impl InspectorWorldKey {
    pub(crate) const fn new(subject: EntityId, profile: StarterProfile) -> Self {
        Self { subject, profile }
    }
}
pub(crate) struct InspectorWorldRequest {
    keys: Vec<InspectorWorldKey>,
    world_at: ExactTimestamp,
    mode: InspectorWorldMode,
    max_items: usize,
    // Internal retained canonical key/input/output bytes, not total heap or Homewalk reply wire size.
    max_bytes: usize,
    imports: Vec<Uuid>,
}
impl InspectorWorldRequest {
    pub(crate) fn new(
        keys: Vec<InspectorWorldKey>,
        world_at: ExactTimestamp,
        mode: InspectorWorldMode,
        max_items: usize,
        max_bytes: usize,
        imports: Vec<Uuid>,
    ) -> Result<Self, InspectorWorldError> {
        if keys.is_empty()
            || keys.len() > 32
            || imports.len() > 32
            || max_items == 0
            || max_items > 32
            || keys.len() > max_items
            || max_bytes == 0
            || max_bytes > 16 * 1_048_576
        {
            return Err(InspectorWorldError::ResourceLimit);
        }
        if matches!(mode, InspectorWorldMode::Diff {before,after} if before>=after) {
            return Err(InspectorWorldError::InvalidRequest);
        }
        let mut unique = BTreeSet::new();
        for key in &keys {
            if !unique.insert((key.subject, key.profile.predicate())) {
                return Err(InspectorWorldError::InvalidRequest);
            }
        }
        Ok(Self {
            keys,
            world_at,
            mode,
            max_items,
            max_bytes,
            imports,
        })
    }
}
pub(crate) struct InstalledWorldReadOwner {
    store: HomewalkAdmissionStore<'static>,
    secret: CapabilitySecret,
    subject: Uuid,
    profile: WorldMemoryProfile,
    native: Option<NativeImportOwner>,
    measurements: Option<MeasurementProfile>,
}
impl InstalledWorldReadOwner {
    pub(crate) const fn new(
        store: HomewalkAdmissionStore<'static>,
        secret: CapabilitySecret,
        subject: Uuid,
        profile: WorldMemoryProfile,
        native: Option<NativeImportOwner>,
    ) -> Self {
        Self {
            store,
            secret,
            subject,
            profile,
            native,
            measurements: None,
        }
    }
    // Trusted installation only; request bodies cannot supply measurement configuration.
    pub(crate) fn with_measurements(mut self, measurements: MeasurementProfile) -> Self {
        self.measurements = Some(measurements);
        self
    }
}
#[derive(Clone)]
pub(super) struct WorldReadInstallation {
    scope: ClaimScope,
    owner: Arc<Mutex<InstalledWorldReadOwner>>,
}
enum CanonicalRead {
    Single(WorldReadResult),
    Diff(WorldDiffResult),
}
pub(crate) struct InspectorWorldView {
    canonical: CanonicalRead,
    native_qualifications: Vec<NativeReviewQualification>,
}
impl InspectorWorldView {
    // Separate source explanations; no populated canonical Belief or observation DTO.
    pub(crate) fn native_qualifications(&self) -> &[NativeReviewQualification] {
        &self.native_qualifications
    }

    pub(crate) fn entries(&self) -> &[WorldReadEntry] {
        match &self.canonical {
            CanonicalRead::Single(r) => r.entries(),
            CanonicalRead::Diff(r) => r.after().entries(),
        }
    }
    pub(crate) fn before_entries(&self) -> Option<&[WorldReadEntry]> {
        match &self.canonical {
            CanonicalRead::Single(_) => None,
            CanonicalRead::Diff(r) => Some(r.before().entries()),
        }
    }
    #[allow(
        clippy::unused_self,
        reason = "Observation availability belongs to each read view; this installation has no observation owner"
    )]
    pub(crate) const fn observation_status(&self) -> WorldObservationStatus {
        WorldObservationStatus::OwnerUnavailable
    }
    pub(crate) fn read_at(&self) -> ExactTimestamp {
        match &self.canonical {
            CanonicalRead::Single(r) => r.read_at(),
            CanonicalRead::Diff(r) => r.read_at(),
        }
    }
    fn dependencies(
        &self,
        max_items: usize,
        max_bytes: usize,
    ) -> Result<WorldSourceDependencies, InspectorWorldError> {
        if self.entries().len() > max_items {
            return Err(InspectorWorldError::ResourceLimit);
        }
        let mut dependencies = BTreeSet::new();
        let mut claims = BTreeSet::new();
        let mut bytes = 0usize;
        for entry in self
            .entries()
            .iter()
            .chain(self.before_entries().unwrap_or_default())
        {
            bytes = bytes
                .checked_add(entry.target().canonical_key_bytes().len())
                .ok_or(InspectorWorldError::ResourceLimit)?;
            if let Some(revision) = entry.revision() {
                for encoded in [
                    revision.projection().canonical_input_v1_bytes(),
                    revision.projection().canonical_v1_bytes(),
                ] {
                    bytes = bytes
                        .checked_add(encoded.len())
                        .ok_or(InspectorWorldError::ResourceLimit)?;
                }
                let inputs = revision.inputs();
                for claim in inputs.claims() {
                    claims.insert(Uuid::from_bytes(claim.claim_id().into_bytes()));
                    dependencies.insert((
                        Uuid::from_bytes(claim.provenance().source_event_id().into_bytes()),
                        None,
                    ));
                }
                for edge in inputs.relations() {
                    dependencies.insert((
                        Uuid::from_bytes(
                            edge.provenance()
                                .claim_provenance()
                                .source_event_id()
                                .into_bytes(),
                        ),
                        None,
                    ));
                }
                for edge in inputs.evidence_relations() {
                    dependencies.insert((
                        Uuid::from_bytes(
                            edge.provenance()
                                .claim_provenance()
                                .source_event_id()
                                .into_bytes(),
                        ),
                        None,
                    ));
                    let reference = edge.evidence_reference();
                    dependencies.insert((
                        Uuid::from_bytes(reference.event_id().into_bytes()),
                        Some(reference.reference_ordinal()),
                    ));
                }
            }
            if bytes > max_bytes || dependencies.len() > 1024 || claims.len() > 1024 {
                return Err(InspectorWorldError::ResourceLimit);
            }
        }
        Ok((
            dependencies.into_iter().collect(),
            claims.into_iter().collect(),
        ))
    }
}
impl PostgresInspectorData {
    pub(super) async fn read_native_teaching_inner(
        &self,
        import: Uuid,
        assertion: Uuid,
    ) -> Result<NativeHumanTeaching, InspectorWorldError> {
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            let installed = self
                .world
                .as_ref()
                .ok_or(InspectorWorldError::OwnerUnavailable)?;
            let mut owner = installed.owner.lock().await;
            let InstalledWorldReadOwner {
                store,
                secret,
                subject,
                profile,
                native,
                ..
            } = &mut *owner;
            let native = native
                .as_mut()
                .ok_or(InspectorWorldError::OwnerUnavailable)?;
            store
                .read_native_human_teaching(secret, *subject, import, assertion, profile, native)
                .await
                .map_err(map_admission)
        })
        .await
        .map_err(|_| InspectorWorldError::Database)?
    }

    pub(super) async fn read_native_evidence_inner(
        &self,
        selection: NativeEvidenceSelection,
    ) -> Result<NativeSourceEvidence, InspectorWorldError> {
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            let installed = self
                .world
                .as_ref()
                .ok_or(InspectorWorldError::OwnerUnavailable)?;
            let mut owner = installed.owner.lock().await;
            let scope = self.ownership.context();
            let context = ClaimStoreContext::new(
                scope.tenant_id,
                scope.site_id,
                scope.actor_id,
                scope.purpose.as_ref(),
            )
            .map_err(|_| InspectorWorldError::InvalidRequest)?;
            let candidates = NativeReadCandidates::new(
                context,
                installed.scope.clone(),
                owner.subject,
                vec![selection.import_id()],
            )
            .map_err(map_admission)?;
            let InstalledWorldReadOwner {
                store,
                secret,
                profile,
                native,
                ..
            } = &mut *owner;
            let native = native
                .as_mut()
                .ok_or(InspectorWorldError::OwnerUnavailable)?;
            store
                .consume_current_native_evidence(secret, &candidates, profile, native, selection)
                .await
                .map_err(|error| match error {
                    NativeEvidenceReadError::Admission(error) => map_admission(error),
                    NativeEvidenceReadError::ResourceLimit => InspectorWorldError::ResourceLimit,
                })
        })
        .await
        .map_err(|_| InspectorWorldError::Database)?
    }
    pub(super) async fn read_native_identity_inner(
        &self,
        import: Uuid,
    ) -> Result<Vec<NativeReviewQualification>, InspectorWorldError> {
        self.read_native_explanation(import, false)
            .await
            .map(|(reports, _)| reports)
    }

    pub(super) async fn read_native_measurements_inner(
        &self,
        import: Uuid,
    ) -> Result<NativeMeasurementRead, InspectorWorldError> {
        let (mut reports, artifacts) = self.read_native_explanation(import, true).await?;
        if reports.len() != 1 || reports[0].import_id() != import {
            return Err(InspectorWorldError::InvalidStoredState);
        }
        Ok(NativeMeasurementRead {
            report: reports.remove(0),
            artifacts: artifacts.ok_or(InspectorWorldError::OwnerUnavailable)?,
        })
    }

    async fn read_native_explanation(
        &self,
        import: Uuid,
        require_measurements: bool,
    ) -> Result<NativeExplanation, InspectorWorldError> {
        // The deadline includes mutex queueing and both current-use checks.
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            let installed = self
                .world
                .as_ref()
                .ok_or(InspectorWorldError::OwnerUnavailable)?;
            let mut owner = installed.owner.lock().await;
            if require_measurements && owner.measurements.is_none() {
                return Err(InspectorWorldError::OwnerUnavailable);
            }
            let artifacts = owner
                .measurements
                .as_ref()
                .map(|profile| profile.artifact_references().clone());
            let scope = self.ownership.context();
            let context = ClaimStoreContext::new(
                scope.tenant_id,
                scope.site_id,
                scope.actor_id,
                scope.purpose.as_ref(),
            )
            .map_err(|_| InspectorWorldError::InvalidRequest)?;
            let candidates = NativeReadCandidates::new(
                context,
                installed.scope.clone(),
                owner.subject,
                vec![import],
            )
            .map_err(map_admission)?;
            let InstalledWorldReadOwner {
                store,
                secret,
                profile,
                native,
                measurements,
                ..
            } = &mut *owner;
            if native.is_none() {
                return Err(InspectorWorldError::OwnerUnavailable);
            }
            let ((), reports) = store
                .consume_current_native_read(
                    secret,
                    &candidates,
                    profile,
                    measurements.as_ref(),
                    native.as_mut(),
                    || async {
                        // Import-scoped explanation: no unrelated entity key or canonical projection.
                        Ok(NativeReadConsumption::new((), vec![], vec![]))
                    },
                )
                .await
                .map_err(map_admission)?;
            Ok((reports, artifacts))
        })
        .await
        .map_err(|_| InspectorWorldError::Database)?
    }

    pub(crate) fn with_world_owner(
        ownership: Arc<OwnershipStore>,
        server_scope: ClaimScope,
        owner: InstalledWorldReadOwner,
    ) -> Result<Self, InspectorWorldError> {
        let context = ownership.context();
        if server_scope.tenant_id().as_bytes() != context.tenant_id.as_bytes()
            || server_scope.site_id().as_bytes() != context.site_id.as_bytes()
            || server_scope.purpose().as_str() != context.purpose.as_ref()
        {
            return Err(InspectorWorldError::InvalidRequest);
        }
        Ok(Self {
            ownership,
            world: Some(WorldReadInstallation {
                scope: server_scope,
                owner: Arc::new(Mutex::new(owner)),
            }),
        })
    }
    pub(super) async fn read_world_inner(
        &self,
        request: InspectorWorldRequest,
    ) -> Result<InspectorWorldView, InspectorWorldError> {
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            self.read_world_held(request),
        )
        .await
        .map_err(|_| InspectorWorldError::Database)?
    }
    async fn read_world_held(
        &self,
        request: InspectorWorldRequest,
    ) -> Result<InspectorWorldView, InspectorWorldError> {
        let installed = self
            .world
            .as_ref()
            .ok_or(InspectorWorldError::OwnerUnavailable)?;
        let mut owner = installed.owner.lock().await;
        let context = self.ownership.context();
        let context = ClaimStoreContext::new(
            context.tenant_id,
            context.site_id,
            context.actor_id,
            context.purpose.as_ref(),
        )
        .map_err(|_| InspectorWorldError::InvalidRequest)?;
        let candidates = NativeReadCandidates::new(
            context.clone(),
            installed.scope.clone(),
            owner.subject,
            request.imports,
        )
        .map_err(map_admission)?;
        let targets = request
            .keys
            .iter()
            .map(|key| {
                StarterProjectionTarget::new(
                    key.subject,
                    Predicate::new(key.profile.predicate()).expect("closed starter predicate"),
                    installed.scope.clone(),
                    key.profile,
                    request.world_at,
                )
            })
            .collect();
        let InstalledWorldReadOwner {
            store,
            secret,
            profile,
            native,
            measurements,
            ..
        } = &mut *owner;
        // This concrete callback performs only the subordinate canonical read and
        // bounded in-memory assembly; it never streams or returns a use witness.
        let (result, native_qualifications) = store
            .consume_current_native_read(
                secret,
                &candidates,
                profile,
                measurements.as_ref(),
                native.as_mut(),
                || async {
                    let mut client = self
                        .ownership
                        .connect()
                        .await
                        .map_err(|_| HomewalkAdmissionError::Database)?;
                    let read = canonical_read(&mut client, context, targets, request.mode).await;
                    let (value, dependencies, claims) = match read {
                        Ok(canonical) => {
                            let view = InspectorWorldView {
                                canonical,
                                native_qualifications: Vec::new(),
                            };
                            match view.dependencies(request.max_items, request.max_bytes) {
                                Ok((dependencies, claims)) => (Ok(view), dependencies, claims),
                                Err(error) => (Err(error), vec![], vec![]),
                            }
                        }
                        Err(error) => (Err(map_rebuild(error)), vec![], vec![]),
                    };
                    // Even buffered errors pass the final current-access check;
                    // revoked callers never receive stale results or diagnostics.
                    Ok(NativeReadConsumption::new(value, dependencies, claims))
                },
            )
            .await
            .map_err(map_admission)?;
        result.map(|mut view| {
            view.native_qualifications = native_qualifications;
            view
        })
    }
}
fn map_admission(error: HomewalkAdmissionError) -> InspectorWorldError {
    match error {
        HomewalkAdmissionError::Database => InspectorWorldError::Database,
        HomewalkAdmissionError::InvalidConfiguration | HomewalkAdmissionError::InvalidEnvelope => {
            InspectorWorldError::InvalidRequest
        }
        _ => InspectorWorldError::AccessDenied,
    }
}
fn map_rebuild(error: RebuildError) -> InspectorWorldError {
    match error {
        RebuildError::Database => InspectorWorldError::Database,
        RebuildError::InputLimitExceeded => InspectorWorldError::ResourceLimit,
        RebuildError::InvalidRequest => InspectorWorldError::InvalidRequest,
        RebuildError::InvalidStoredState => InspectorWorldError::InvalidStoredState,
        _ => InspectorWorldError::AccessDenied,
    }
}
async fn canonical_read(
    client: &mut tokio_postgres::Client,
    context: ClaimStoreContext,
    targets: Vec<StarterProjectionTarget>,
    mode: InspectorWorldMode,
) -> Result<CanonicalRead, RebuildError> {
    Ok(match mode {
        InspectorWorldMode::Current => CanonicalRead::Single(
            read_world_memory(
                client,
                &WorldReadRequest::new(context, targets, RebuildPoint::Current)?,
            )
            .await?,
        ),
        InspectorWorldMode::RecordedThrough(cut) => CanonicalRead::Single(
            read_world_memory(
                client,
                &WorldReadRequest::new(context, targets, RebuildPoint::RecordedThrough(cut))?,
            )
            .await?,
        ),
        InspectorWorldMode::Diff { before, after } => CanonicalRead::Diff(
            read_world_memory_diff(
                client,
                &WorldDiffRequest::new(context, targets, before, after)?,
            )
            .await?,
        ),
    })
}
