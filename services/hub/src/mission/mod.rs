//! Same-transaction admitted history and rebuildable SIMULATED mission state.
//!
//! The caller authenticates the process/session before constructing an actor.
//! Assignment is task responsibility and reservation, never an actuator grant.

mod checkpoint;
mod restore;
pub use restore::{RestingRestorePhase, RestingRestoreStatus};
mod restore_wire;
pub use restore_wire::resting_restore_schema_registration;
mod context;
pub use checkpoint::MissionCheckpointWatermark;
mod context_history;
mod custody;
mod driver_work;
pub use custody::{CustodyStatus, PartCustody};
mod execution;
mod execution_carrier;
mod execution_carrier_wire;
pub use execution_carrier_wire::carrier_execution_schema_registrations;
mod execution_artifacts;
mod execution_construction;
mod execution_cooperative;
mod execution_decision;
mod execution_inspection;
mod execution_inspection_wire;
pub use execution_inspection_wire::inspection_execution_schema_registrations;
mod execution_lift;
mod execution_manipulation;
mod execution_observations;
mod execution_policy;
mod execution_policy_owner;
mod execution_postgres;
mod execution_reports;
mod execution_service;
mod execution_verification;
mod execution_wire;
pub mod local_database;
mod plan_codec;
mod plan_wire;
mod plans;
mod postgres;
mod presentation;
pub use presentation::MissionPresentation;
mod retained_setup;
mod wire;
pub use driver_work::{DriverWork, DriverWorkPage};
pub use execution::GatewaySession;
pub use execution_wire::{
    construction_execution_schema_registrations, execution_schema_registrations,
    lift_execution_schema_registrations, manipulation_execution_schema_registrations,
    mixed_execution_schema_registrations, service_execution_schema_registrations,
};
pub use plan_wire::{ancillary_plan_schema_registration, plan_schema_registration};
pub use retained_setup::RetainedMissionSetup;
pub use wire::mission_schema_registration;

/// Exact strict schema consumed by the pinned simulation Cedar evaluator.
/// Exposing these bytes grants no policy admission or activation authority.
pub const SIMULATION_CEDAR_SERVICE_SCHEMA: &str = execution_policy::SERVICE_SCHEMA;
pub const SIMULATION_CEDAR_SCHEMA: &str = execution_policy::SCHEMA;
/// Separately selected construction context; does not broaden the v1 schema.
pub const SIMULATION_CEDAR_LIFT_SCHEMA: &str = execution_policy::LIFT_SCHEMA;
/// Explicit mixed-profile schema; existing action contexts are composed unchanged.
pub const SIMULATION_CEDAR_MIXED_SCHEMA: &str = execution_policy::MIXED_SCHEMA;
/// Draft construction schema requires explicit staged capability selection.
pub const SIMULATION_CEDAR_CONSTRUCTION_SCHEMA: &str = execution_policy::CONSTRUCTION_SCHEMA;

/// Validate a candidate using the execution owner's unchanged wire checks.
///
/// # Errors
/// Returns `InvalidArgument` for an unsupported or malformed candidate.
pub fn validate_simulation_execution_profile(
    profile: &engram_core::demo::SimulationExecutionProfile,
) -> Result<(), engram_mission::MissionError> {
    execution_wire::validate_profile(profile)
}

/// Compile a candidate with the owner's exact pinned strict Cedar validator.
/// This does not admit the bundle or confer human policy approval.
///
/// # Errors
/// Returns `InvalidArgument` for a malformed or unsupported candidate.
pub fn validate_simulation_cedar_policy(
    policy: &engram_core::demo::SimulationCedarPolicy,
) -> Result<(), engram_mission::MissionError> {
    execution_policy::validate(policy)
}

use chrono::Utc;
use ed25519_dalek::SigningKey;
use engram_core::demo::{self, mission_history_event::Operation as Change, ProcessRole};
use engram_core::event::{EventSchemaRegistration, SchemaAdmission};
use engram_core::proto::{EventEnvelope, HybridLogicalClock, PrivacyClass, RetentionClass};
use engram_core::signature::{self, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_mission::{valid_id, valid_name, MissionDefinition, MissionError, MissionSnapshot};
use prost::Message;
use prost_types::{Any, Timestamp};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

use crate::events::{
    append_local_candidate_event_in_transaction, require_current_local_candidate,
    scope_transaction, EventAppendDisposition, SiteEventContext, SiteEventLedger,
};

/// Explicit operator-provisioned, local-development source and tenant scope.
#[derive(Clone)]
pub struct OwnerConfiguration {
    pub tenant_id: Uuid,
    pub site_id: Uuid,
    pub purpose: String,
    pub source_actor_id: Uuid,
    pub operator_actor_id: Uuid,
}

/// Identity from trusted transport/session configuration, never model JSON.
#[derive(Clone)]
pub struct AuthenticatedActor {
    tenant_id: Uuid,
    site_id: Uuid,
    purpose: String,
    actor_id: Uuid,
    role: ProcessRole,
    generation: u64,
}

impl AuthenticatedActor {
    /// Generation bound by the trusted session; reading it grants no authority.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Bind an already authenticated session. This constructor authenticates
    /// no credentials; the loopback/process adapter is responsible for that.
    ///
    /// # Errors
    /// Invalid scope or session identity fails closed.
    pub fn from_authenticated_session(
        tenant_id: Uuid,
        site_id: Uuid,
        purpose: String,
        actor_id: Uuid,
        role: ProcessRole,
        generation: u64,
    ) -> Result<Self, MissionError> {
        if ![tenant_id, site_id, actor_id].into_iter().all(valid_id)
            || !valid_name(&purpose)
            || generation == 0
            || role == ProcessRole::Unspecified
        {
            return Err(MissionError::InvalidArgument);
        }
        Ok(Self {
            tenant_id,
            site_id,
            purpose,
            actor_id,
            role,
            generation,
        })
    }
}

/// Concrete local-only `PostgreSQL` owner; no parallel Python/game-state store.
pub struct MissionStore<'registry> {
    ledger: SiteEventLedger<'registry>,
    configuration: OwnerConfiguration,
    candidate: SourceAdmissionPolicySnapshot,
    signing_key: SigningKey,
    key_validity: KeyValidity,
}

impl<'registry> MissionStore<'registry> {
    /// Open or byte-exactly compare the site's append-once local source policy.
    /// Operators provision one complete policy before runtime use; reopening
    /// never rotates the policy to accommodate a changed source.
    ///
    /// # Errors
    /// Rejects invalid scope, unavailable local `PostgreSQL` or changed policy.
    pub async fn open_local_candidate(
        database_url: &str,
        configuration: OwnerConfiguration,
        registry: &'registry [EventSchemaRegistration<'registry>],
        candidate: SourceAdmissionPolicySnapshot,
        signing_key: SigningKey,
        key_validity: KeyValidity,
    ) -> Result<Self, MissionError> {
        Self::open_candidate(
            database_url,
            configuration,
            registry,
            candidate,
            signing_key,
            key_validity,
            false,
        )
        .await
    }

    /// Reopen only an already retained local policy; never seed missing state.
    ///
    /// # Errors
    /// Invalid scope, missing or changed policy, or unavailable database refuses.
    pub async fn reopen_local_candidate(
        database_url: &str,
        configuration: OwnerConfiguration,
        registry: &'registry [EventSchemaRegistration<'registry>],
        candidate: SourceAdmissionPolicySnapshot,
        signing_key: SigningKey,
        key_validity: KeyValidity,
    ) -> Result<Self, MissionError> {
        Self::open_candidate(
            database_url,
            configuration,
            registry,
            candidate,
            signing_key,
            key_validity,
            true,
        )
        .await
    }

    async fn open_candidate(
        database_url: &str,
        configuration: OwnerConfiguration,
        registry: &'registry [EventSchemaRegistration<'registry>],
        candidate: SourceAdmissionPolicySnapshot,
        signing_key: SigningKey,
        key_validity: KeyValidity,
        require_existing: bool,
    ) -> Result<Self, MissionError> {
        if ![
            configuration.tenant_id,
            configuration.site_id,
            configuration.source_actor_id,
            configuration.operator_actor_id,
        ]
        .into_iter()
        .all(valid_id)
            || !valid_name(&configuration.purpose)
        {
            return Err(MissionError::InvalidArgument);
        }
        let copy = SourceAdmissionPolicySnapshot::compile(
            candidate.exact_bytes().to_vec().into_boxed_slice(),
        )
        .map_err(|_| MissionError::AdmissionDenied)?;
        let context = SiteEventContext::new(
            configuration.tenant_id,
            configuration.site_id,
            configuration.source_actor_id,
            &configuration.purpose,
        )
        .map_err(|_| MissionError::InvalidArgument)?;
        let ledger = if require_existing {
            SiteEventLedger::reopen_local_candidate(database_url, context, registry, candidate)
                .await
        } else {
            SiteEventLedger::open_local_candidate(database_url, context, registry, candidate).await
        }
        .map_err(|_| MissionError::AdmissionDenied)?;
        Ok(Self {
            ledger,
            configuration,
            candidate: copy,
            signing_key,
            key_validity,
        })
    }

    fn scope(&self, actor: &AuthenticatedActor) -> Result<(), MissionError> {
        if actor.tenant_id != self.configuration.tenant_id
            || actor.site_id != self.configuration.site_id
            || actor.purpose != self.configuration.purpose
        {
            return Err(MissionError::ScopeDenied);
        }
        Ok(())
    }

    /// Freeze one operator-authored SIMULATED mission and retain its receipt.
    ///
    /// # Errors
    /// Denies changed goals, scope/role/generation mismatch or failed admission.
    pub async fn create(
        &mut self,
        actor: &AuthenticatedActor,
        definition: &MissionDefinition,
        idempotency_key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        if actor.role != ProcessRole::Operator
            || actor.actor_id != self.configuration.operator_actor_id
            || definition.operator_actor_id != actor.actor_id
            || !valid_name(idempotency_key)
            || definition.scope.tenant_id != self.configuration.tenant_id
            || definition.scope.site_id != self.configuration.site_id
            || definition.scope.purpose != self.configuration.purpose
        {
            return Err(MissionError::ScopeDenied);
        }
        let state = MissionSnapshot::create(definition.clone())?;
        let scope = wire::scope_proto(&definition.scope);
        let created = wire::created_proto(definition);
        let digest = wire::request_hash(
            "create",
            &[&scope.encode_to_vec(), &created.encode_to_vec()],
        );
        let transaction = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&transaction, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&transaction, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        postgres::lock_creation(
            &transaction,
            &self.configuration,
            definition.scope.mission_id,
        )
        .await?;
        if let Some(current) = postgres::load(
            &transaction,
            &self.configuration,
            definition.scope.mission_id,
            true,
        )
        .await?
        {
            authorize(actor, &current, ProcessRole::Operator)?;
            return postgres::retained(
                &transaction,
                &self.configuration,
                actor,
                definition.scope.mission_id,
                idempotency_key,
                &digest,
            )
            .await?
            .ok_or(MissionError::IdempotencyConflict);
        }
        if actor.generation != 1 {
            return Err(MissionError::StaleGeneration);
        }
        let event = history(
            &state,
            actor,
            idempotency_key,
            digest,
            Change::Created(created),
        );
        let event_id = append(
            &transaction,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            wire::payload(&event),
            None,
        )
        .await?;
        postgres::insert_mission(&transaction, &state, event_id).await?;
        postgres::replace_projections(&transaction, &state, event_id).await?;
        let receipt = receipt(&state, idempotency_key, digest, vec![]);
        postgres::record(&transaction, &state, actor, &receipt, event_id).await?;
        transaction.commit().await.map_err(database)?;
        Ok(receipt)
    }

    /// Atomically reauthorize and reserve the complete sorted resource set.
    ///
    /// # Errors
    /// Denies stale or unauthorized requests; exact authorized retries return
    /// the original receipt, while changed bytes under that key conflict.
    #[allow(
        clippy::too_many_lines,
        reason = "one locked authorization and Event/projection commit is reviewed together"
    )]
    pub async fn assign(
        &mut self,
        actor: &AuthenticatedActor,
        intent: &demo::WorkerIntent,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        let request = wire::assignment_request(intent)?;
        let mission_id = wire::id(&intent.mission_id)?;
        let digest = wire::request_hash("assign", &[&intent.encode_to_vec()]);
        let transaction = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&transaction, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&transaction, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        // ponytail: serialize bounded mission-control mutations, never telemetry.
        // Split this lock only with a proven committed-order history protocol.
        let mut state = postgres::load(&transaction, &self.configuration, mission_id, true)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        authorize(actor, &state, ProcessRole::Supervisor)?;
        if let Some(receipt) = postgres::retained(
            &transaction,
            &self.configuration,
            actor,
            mission_id,
            &intent.idempotency_key,
            &digest,
        )
        .await?
        {
            return receipt_result(receipt);
        }
        let (_, planning, executions) = postgres::history_with_execution(
            &transaction,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        planning
            .check_current_task(
                &transaction,
                &self.configuration,
                &state,
                &request.task_name,
                request.robot_id,
            )
            .await?;
        executions.check_assignment(&request.task_name, request.robot_id)?;
        let resources = state.assignment_resources(&request)?;
        postgres::lock_resources(&transaction, &state, &resources).await?;
        let assignment = match state.assign(&request) {
            Ok(assignment) => assignment,
            Err(error @ (MissionError::StaleRevision | MissionError::ResourceBusy)) => {
                let mut denied = receipt(&state, &intent.idempotency_key, digest, vec![]);
                let code = if error == MissionError::StaleRevision {
                    demo::ErrorCode::StaleRevision
                } else {
                    demo::ErrorCode::ResourceBusy
                };
                denied.error = Some(demo::Error {
                    code: code as i32,
                    retryable: error == MissionError::ResourceBusy,
                    correlation_id: Uuid::now_v7().as_bytes().to_vec(),
                    reason: if error == MissionError::StaleRevision {
                        "STALE_REVISION"
                    } else {
                        "RESOURCE_BUSY"
                    }
                    .into(),
                });
                let cut = postgres::last_event(&transaction, &state).await?;
                postgres::record_operation(&transaction, &state, actor, &denied, cut).await?;
                transaction.commit().await.map_err(database)?;
                return Err(error);
            }
            Err(error) => return Err(error),
        };
        let change = Change::Assigned(demo::TaskAssigned {
            task_name: assignment.task_name.clone(),
            robot_id: assignment.robot_id.as_bytes().to_vec(),
            previous_task_revision: request.expected_task_revision,
            previous_robot_revision: request.expected_robot_revision,
            assignment_fence: assignment.assignment_fence,
            resources: assignment.resources.clone(),
        });
        let event = history(&state, actor, &intent.idempotency_key, digest, change);
        let previous = postgres::last_event(&transaction, &state).await?;
        let event_id = append(
            &transaction,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            wire::payload(&event),
            Some(previous),
        )
        .await?;
        postgres::write_assignment(&transaction, &state, &assignment, event_id).await?;
        postgres::update_head(&transaction, &state, event_id).await?;
        let revisions = vec![
            demo::AggregateRevision {
                aggregate: format!("task.{}", assignment.task_name),
                revision: assignment.task_revision,
            },
            demo::AggregateRevision {
                aggregate: format!("robot.{}", assignment.robot_id),
                revision: assignment.robot_revision,
            },
        ];
        let receipt = receipt(&state, &intent.idempotency_key, digest, revisions);
        postgres::record(&transaction, &state, actor, &receipt, event_id).await?;
        transaction.commit().await.map_err(database)?;
        Ok(receipt)
    }

    /// Operator-only session replacement, without declaring any task failed.
    ///
    /// # Errors
    /// Rejects old sessions, invalid replacement and failed Event admission.
    pub async fn replace_supervisor(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
        new_actor: Uuid,
        idempotency_key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.replace_supervisor_inner(actor, mission_id, new_actor, None, idempotency_key)
            .await
    }

    async fn replace_supervisor_inner(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
        new_actor: Uuid,
        expected_generation: Option<u64>,
        idempotency_key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        if !valid_name(idempotency_key)
            || expected_generation.is_some_and(|value| value == 0 || value == u64::MAX)
        {
            return Err(MissionError::InvalidArgument);
        }
        let digest = expected_generation.map_or_else(
            || wire::request_hash("replace-supervisor", &[new_actor.as_bytes()]),
            |expected| {
                wire::request_hash(
                    "replace-supervisor-at",
                    &[new_actor.as_bytes(), &expected.to_be_bytes()],
                )
            },
        );
        let transaction = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&transaction, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&transaction, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let mut state = postgres::load(&transaction, &self.configuration, mission_id, true)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        authorize(actor, &state, ProcessRole::Operator)?;
        if expected_generation.is_some_and(|expected| {
            state.coordinator_generation < expected || state.coordinator_generation > expected + 1
        }) {
            return Err(MissionError::StaleGeneration);
        }
        if let Some(receipt) = postgres::retained(
            &transaction,
            &self.configuration,
            actor,
            mission_id,
            idempotency_key,
            &digest,
        )
        .await?
        {
            return receipt_result(receipt);
        }
        if expected_generation.is_some_and(|expected| state.coordinator_generation != expected) {
            return Err(MissionError::StaleGeneration);
        }
        let previous_generation = state.coordinator_generation;
        state.replace_supervisor(previous_generation, new_actor)?;
        let event = history(
            &state,
            actor,
            idempotency_key,
            digest,
            Change::SupervisorReplaced(demo::SupervisorReplaced {
                supervisor_actor_id: new_actor.as_bytes().to_vec(),
                previous_generation,
            }),
        );
        let previous = postgres::last_event(&transaction, &state).await?;
        let event_id = append(
            &transaction,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            wire::payload(&event),
            Some(previous),
        )
        .await?;
        postgres::update_head(&transaction, &state, event_id).await?;
        let receipt = receipt(&state, idempotency_key, digest, vec![]);
        postgres::record(&transaction, &state, actor, &receipt, event_id).await?;
        transaction.commit().await.map_err(database)?;
        Ok(receipt)
    }

    /// Replace only the exact expected generation; retained retries never advance it twice.
    ///
    /// # Errors
    /// Stale generations or a changed replacement identity refuse.
    pub async fn replace_supervisor_at(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
        new_actor: Uuid,
        expected_generation: u64,
        idempotency_key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.replace_supervisor_inner(
            actor,
            mission_id,
            new_actor,
            Some(expected_generation),
            idempotency_key,
        )
        .await
    }

    /// Read one consistent current snapshot under current session authorization.
    ///
    /// # Errors
    /// Scope and revoked generations remain denied after a cold process start.
    pub async fn read(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
    ) -> Result<MissionSnapshot, MissionError> {
        Ok(self.read_snapshot(actor, mission_id, false).await?.0)
    }

    /// Read the current mission and at most 32 recent admitted history entries
    /// from one consistent transaction. This presentation grants no authority.
    ///
    /// # Errors
    /// Current scope, role, generation, source admission and signed history must
    /// agree. A missing or substituted entry in the selected window refuses.
    pub async fn read_presentation(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
    ) -> Result<MissionPresentation, MissionError> {
        let (state, events) = self.read_snapshot(actor, mission_id, true).await?;
        Ok(MissionPresentation { state, events })
    }

    async fn read_snapshot(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
        with_events: bool,
    ) -> Result<(MissionSnapshot, Vec<demo::PresentationEvent>), MissionError> {
        self.scope(actor)?;
        let transaction = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await
            .map_err(database)?;
        scope_transaction(&transaction, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&transaction, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let state = postgres::load(&transaction, &self.configuration, mission_id, false)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        authorize_reader(actor, &state)?;
        let events = if with_events {
            presentation::recent_events(
                &transaction,
                &state,
                &self.configuration,
                &self.ledger.schema_admission,
                &self.candidate,
            )
            .await?
        } else {
            Vec::new()
        };
        transaction.commit().await.map_err(database)?;
        Ok((state, events))
    }

    /// Revalidate signed admitted history, enforce contiguous mission order and
    /// rebuild current task/robot/resource projections without reseeding Events.
    ///
    /// # Errors
    /// A missing, substituted or noncontiguous Event refuses the whole rebuild.
    pub async fn rebuild(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
    ) -> Result<MissionSnapshot, MissionError> {
        self.scope(actor)?;
        let transaction = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&transaction, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&transaction, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let current = postgres::load_head(&transaction, &self.configuration, mission_id, true)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        authorize(actor, &current, ProcessRole::Operator)?;
        let rebuilt = postgres::history(
            &transaction,
            &current,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        if rebuilt.definition != current.definition
            || rebuilt.coordinator_generation != current.coordinator_generation
            || rebuilt.supervisor_actor_id != current.supervisor_actor_id
            || rebuilt.mission_sequence != current.mission_sequence
        {
            return Err(MissionError::InvalidStoredState);
        }
        let last = postgres::last_event(&transaction, &current).await?;
        postgres::replace_projections(&transaction, &rebuilt, last).await?;
        transaction.commit().await.map_err(database)?;
        Ok(rebuilt)
    }
}

fn receipt_result(receipt: demo::IntentReceipt) -> Result<demo::IntentReceipt, MissionError> {
    match receipt
        .error
        .as_ref()
        .map(|error| demo::ErrorCode::try_from(error.code))
    {
        None => Ok(receipt),
        Some(Ok(demo::ErrorCode::StaleRevision)) => Err(MissionError::StaleRevision),
        Some(Ok(demo::ErrorCode::ResourceBusy)) => Err(MissionError::ResourceBusy),
        _ => Err(MissionError::InvalidStoredState),
    }
}

fn database(_: tokio_postgres::Error) -> MissionError {
    MissionError::Database
}

fn authorize(
    actor: &AuthenticatedActor,
    state: &MissionSnapshot,
    role: ProcessRole,
) -> Result<(), MissionError> {
    if actor.role != role
        || actor.actor_id
            != match role {
                ProcessRole::Operator => state.definition.operator_actor_id,
                ProcessRole::Supervisor => state.supervisor_actor_id,
                _ => return Err(MissionError::ScopeDenied),
            }
    {
        return Err(MissionError::ScopeDenied);
    }
    if actor.generation != state.coordinator_generation {
        return Err(MissionError::StaleGeneration);
    }
    Ok(())
}
fn authorize_reader(
    actor: &AuthenticatedActor,
    state: &MissionSnapshot,
) -> Result<(), MissionError> {
    match actor.role {
        ProcessRole::Operator | ProcessRole::Supervisor => authorize(actor, state, actor.role),
        _ => Err(MissionError::ScopeDenied),
    }
}
fn history(
    state: &MissionSnapshot,
    actor: &AuthenticatedActor,
    key: &str,
    digest: [u8; 32],
    change: Change,
) -> demo::MissionHistoryEvent {
    demo::MissionHistoryEvent {
        schema_version: wire::VERSION.into(),
        scope: Some(wire::scope_proto(&state.definition.scope)),
        actor_id: actor.actor_id.as_bytes().to_vec(),
        coordinator_generation: state.coordinator_generation,
        idempotency_key: key.into(),
        request_sha256: digest.to_vec(),
        operation: Some(change),
        mission_sequence: state.mission_sequence,
    }
}
fn receipt(
    state: &MissionSnapshot,
    key: &str,
    digest: [u8; 32],
    revisions: Vec<demo::AggregateRevision>,
) -> demo::IntentReceipt {
    demo::IntentReceipt {
        idempotency_key: key.into(),
        intent_sha256: digest.to_vec(),
        mission_id: state.definition.scope.mission_id.as_bytes().to_vec(),
        revisions,
        event_cursor: state.mission_sequence,
        ..Default::default()
    }
}

struct EventPayload {
    event_type: &'static str,
    type_url: &'static str,
    schema_version: &'static str,
    bytes: Vec<u8>,
}

#[allow(
    clippy::too_many_arguments,
    reason = "transaction, admission and signer remain independently owned trusted inputs"
)]
async fn append(
    transaction: &Transaction<'_>,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    context: &SiteEventContext,
    configuration: &OwnerConfiguration,
    key: &SigningKey,
    validity: KeyValidity,
    payload: EventPayload,
    previous: Option<Uuid>,
) -> Result<Uuid, MissionError> {
    restore::check_append(
        transaction,
        admission,
        candidate,
        configuration,
        previous,
        payload.event_type,
    )
    .await?;
    let now = Utc::now();
    let timestamp = Timestamp {
        seconds: now.timestamp(),
        nanos: i32::try_from(now.timestamp_subsec_nanos())
            .map_err(|_| MissionError::InvalidArgument)?,
    };
    let event_id = Uuid::now_v7();
    let envelope = EventEnvelope {
        event_id: event_id.as_bytes().to_vec(),
        tenant_id: configuration.tenant_id.as_bytes().to_vec(),
        site_id: configuration.site_id.as_bytes().to_vec(),
        source_actor_id: configuration.source_actor_id.as_bytes().to_vec(),
        observed_at: Some(timestamp),
        recorded_at: Some(timestamp),
        clock_uncertainty_ms: 0,
        hlc: Some(HybridLogicalClock {
            physical_time_ms: now.timestamp_millis(),
            logical_counter: 0,
            node_id: configuration.source_actor_id.as_bytes().to_vec(),
            source_clock_uncertainty_ms: 0,
        }),
        event_type: payload.event_type.into(),
        schema_version: payload.schema_version.into(),
        payload: Some(Any {
            type_url: payload.type_url.into(),
            value: payload.bytes,
        }),
        causal_parent_ids: previous
            .map(|id| vec![id.as_bytes().to_vec()])
            .unwrap_or_default(),
        trace_id: Uuid::now_v7().as_bytes().to_vec(),
        privacy_class: PrivacyClass::SiteInternal as i32,
        retention_class: RetentionClass::AuditRequired as i32,
        ..Default::default()
    };
    let validated = admission
        .validate(envelope)
        .map_err(|_| MissionError::AdmissionDenied)?;
    let signed = signature::sign(&validated, &SigningKeyRecord::new(key, validity))
        .map_err(|_| MissionError::AdmissionDenied)?;
    let appended = append_local_candidate_event_in_transaction(
        transaction,
        admission,
        candidate,
        context,
        signed.wire(),
    )
    .await
    .map_err(|_| MissionError::Database)?;
    match appended.disposition {
        EventAppendDisposition::Accepted(durable) | EventAppendDisposition::Duplicate(durable)
            if durable.event_id == event_id =>
        {
            Ok(event_id)
        }
        _ => Err(MissionError::AdmissionDenied),
    }
}

/// Separate offline single-arm Cedar context; requires explicit profile v3.
pub const SIMULATION_CEDAR_MANIPULATION_SCHEMA: &str = execution_policy::MANIPULATION_SCHEMA;
