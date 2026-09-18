//! Resting restore authority is derived from admitted mission history.
use super::{
    append, authorize, checkpoint, database, demo, execution, execution_wire, postgres, receipt,
    restore_wire, wire, AuthenticatedActor, MissionError, MissionSnapshot, MissionStore,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use engram_mission::valid_name;
use sha2::Digest;

/// Current phase of one admitted resting restore; native activation is separate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestingRestorePhase {
    Begun,
    Committed,
    Activated,
}

/// Trusted owner projection, not a native grant or a rewritten original profile.
#[derive(Clone, Debug)]
pub struct RestingRestoreStatus {
    pub binding: demo::SimulationRestoreBinding,
    pub phase: RestingRestorePhase,
    pub commit_event_id: Option<super::Uuid>,
    pub commit_event_sha256: Option<[u8; 32]>,
}

#[derive(Default)]
pub(super) struct RestoreReplay {
    transitions: std::collections::BTreeMap<super::Uuid, RestingRestoreStatus>,
    latest: Option<super::Uuid>,
    phase_sequence: u64,
}
impl RestoreReplay {
    pub(super) fn current(&self) -> Option<&RestingRestoreStatus> {
        self.latest.and_then(|id| self.transitions.get(&id))
    }
    pub(super) fn blocked(&self) -> bool {
        self.current()
            .is_some_and(|s| s.phase != RestingRestorePhase::Activated)
    }
    pub(super) fn boot<'a>(&'a self, profile: &'a demo::SimulationExecutionProfile) -> &'a [u8] {
        self.current()
            .map_or(profile.gateway_boot_id.as_slice(), |s| {
                if s.phase == RestingRestorePhase::Begun {
                    s.binding
                        .frozen_cut
                        .as_ref()
                        .map_or(&[], |c| c.original_boot_id.as_slice())
                } else {
                    s.binding.replacement_boot_id.as_slice()
                }
            })
    }
}

pub(super) fn replay(
    current: &mut MissionSnapshot,
    execution: &mut execution_wire::ExecutionReplay,
    event: &demo::MissionRestoreEvent,
    identity: Option<(super::Uuid, [u8; 32])>,
) -> Result<(), MissionError> {
    use demo::mission_restore_event::Operation;
    let invalid = MissionError::InvalidStoredState;
    let operation = event.operation.as_ref().ok_or(invalid)?;
    if event.actor_id != current.definition.operator_actor_id.as_bytes()
        || event.scope.as_ref() != Some(&wire::scope_proto(&current.definition.scope))
        || event.request_sha256 != restore_wire::operation_hash(operation)
        || current.mission_sequence.checked_add(1) != Some(event.mission_sequence)
    {
        return Err(invalid);
    }
    if let Operation::Begun(binding) = operation {
        check_begin(current, execution, binding)?;
        if event.coordinator_generation != binding.next_generation {
            return Err(invalid);
        }
        current.replace_supervisor(binding.expected_generation, current.supervisor_actor_id)?;
        let id = wire::id(&binding.transition_id)?;
        execution.restore.transitions.insert(
            id,
            RestingRestoreStatus {
                binding: binding.clone(),
                phase: RestingRestorePhase::Begun,
                commit_event_id: None,
                commit_event_sha256: None,
            },
        );
        execution.restore.latest = Some(id);
    } else {
        if event.coordinator_generation != current.coordinator_generation
            || execution.restore.phase_sequence != current.mission_sequence
        {
            return Err(invalid);
        }
        let id = execution.restore.latest.ok_or(invalid)?;
        let status = execution.restore.transitions.get_mut(&id).ok_or(invalid)?;
        match operation {
            Operation::Committed(committed) => {
                if status.phase != RestingRestorePhase::Begun
                    || committed.binding.as_ref() != Some(&status.binding)
                {
                    return Err(invalid);
                }
                let policy = committed.replacement_policy.as_ref().ok_or(invalid)?;
                super::execution_policy::validate(policy)?;
                if policy.policy_epoch != status.binding.next_policy_epoch
                    || execution_wire::digest(policy)
                        != status.binding.replacement_policy_sha256.as_slice()
                    || policy.execution_profile_sha256 != status.binding.execution_profile_sha256
                    || execution.policy.as_ref().is_none_or(|old| {
                        old.context_mapping_version != policy.context_mapping_version
                            || old.policy_epoch != status.binding.expected_policy_epoch
                    })
                {
                    return Err(invalid);
                }
                restore_wire::validate_state(
                    &status.binding,
                    committed.prepared.as_ref().ok_or(invalid)?,
                    false,
                )?;
                let (event_id, sha256) = identity.ok_or(invalid)?;
                status.commit_event_id = Some(event_id);
                status.commit_event_sha256 = Some(sha256);
                status.phase = RestingRestorePhase::Committed;
                execution.policy = Some(policy.clone());
            }
            Operation::Activated(activated) => {
                let native = activated.activated.as_ref().ok_or(invalid)?;
                if status.phase != RestingRestorePhase::Committed
                    || activated.transition_id != status.binding.transition_id
                    || Some(wire::id(&native.canonical_commit_event_id)?) != status.commit_event_id
                    || native.canonical_commit_event_sha256.as_slice()
                        != status.commit_event_sha256.ok_or(invalid)?
                {
                    return Err(invalid);
                }
                restore_wire::validate_state(&status.binding, native, true)?;
                status.phase = RestingRestorePhase::Activated;
            }
            Operation::Begun(_) => return Err(invalid),
        }
        current.mission_sequence = event.mission_sequence;
    }
    execution.restore.phase_sequence = event.mission_sequence;
    Ok(())
}

fn check_begin(
    current: &MissionSnapshot,
    execution: &execution_wire::ExecutionReplay,
    binding: &demo::SimulationRestoreBinding,
) -> Result<(), MissionError> {
    restore_wire::validate_binding(binding)?;
    let profile = execution
        .profile
        .as_ref()
        .ok_or(MissionError::ScopeDenied)?;
    let policy = execution.policy.as_ref().ok_or(MissionError::ScopeDenied)?;
    let cut = binding
        .frozen_cut
        .as_ref()
        .ok_or(MissionError::InvalidArgument)?;
    if execution.restore.blocked()
        || execution
            .restore
            .transitions
            .contains_key(&wire::id(&binding.transition_id)?)
        || !execution.resting(current)
    {
        return Err(MissionError::ResourceBusy);
    }
    if binding.scope.as_ref() != Some(&wire::scope_proto(&current.definition.scope))
        || binding.expected_generation != current.coordinator_generation
        || binding.canonical_mission_sequence != current.mission_sequence
        || binding.execution_profile_sha256 != execution_wire::digest(profile)
        || binding.authority_epoch != profile.authority_epoch
        || binding.expected_policy_epoch != policy.policy_epoch
        || cut
            .time
            .as_ref()
            .is_none_or(|time| time.epoch != profile.run_epoch)
        || !execution.matches_checkpoint(wire::id(&cut.original_boot_id)?, &cut.reports)
    {
        return Err(MissionError::StaleRevision);
    }
    Ok(())
}

impl MissionStore<'_> {
    /// Commit the exact prepared transition without opening dispatch.
    /// # Errors
    /// Stale authority, changed binding/policy or a nonprepared native receipt refuses.
    pub async fn commit_resting_restore(
        &mut self,
        actor: &AuthenticatedActor,
        committed: &demo::SimulationRestoreCommitted,
        key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        let mission = binding_mission(
            committed
                .binding
                .as_ref()
                .ok_or(MissionError::InvalidArgument)?,
        )?;
        self.restore_operation(
            actor,
            mission,
            demo::mission_restore_event::Operation::Committed(committed.clone()),
            key,
        )
        .await
    }

    /// Admit the authenticated activation receipt; this is a trusted operator-only seam.
    /// # Errors
    /// Missing exact committed identity or changed current authority refuses.
    pub async fn acknowledge_resting_restore(
        &mut self,
        actor: &AuthenticatedActor,
        mission: super::Uuid,
        activated: &demo::SimulationRestoreActivated,
        key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.restore_operation(
            actor,
            mission,
            demo::mission_restore_event::Operation::Activated(activated.clone()),
            key,
        )
        .await
    }

    /// Read the exact retained transition under current operator authority.
    /// # Errors
    /// Missing transition, stale actor or inadmissible history refuses.
    pub async fn resting_restore_status(
        &mut self,
        actor: &AuthenticatedActor,
        mission: super::Uuid,
    ) -> Result<RestingRestoreStatus, MissionError> {
        self.scope(actor)?;
        let tx = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let state = postgres::load(&tx, &self.configuration, mission, false)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        authorize(actor, &state, demo::ProcessRole::Operator)?;
        let (_, _, executions) = postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        executions
            .restore
            .current()
            .cloned()
            .ok_or(MissionError::ScopeDenied)
    }

    /// Begin a trusted coherent resting-cut transition, preserving reservations.
    /// # Errors
    /// A nonresting cut, stale watermark or current authority mismatch refuses.
    pub async fn begin_resting_restore(
        &mut self,
        actor: &AuthenticatedActor,
        binding: &demo::SimulationRestoreBinding,
        key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        restore_wire::validate_binding(binding)?;
        self.restore_operation(
            actor,
            binding_mission(binding)?,
            demo::mission_restore_event::Operation::Begun(binding.clone()),
            key,
        )
        .await
    }

    #[allow(
        clippy::too_many_lines,
        reason = "restore Event, phase barrier and policy projection commit in one locked transaction"
    )]
    async fn restore_operation(
        &mut self,
        actor: &AuthenticatedActor,
        mission: super::Uuid,
        operation: demo::mission_restore_event::Operation,
        key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        use demo::mission_restore_event::Operation;
        self.scope(actor)?;
        if !valid_name(key) {
            return Err(MissionError::InvalidArgument);
        }
        let hash = restore_wire::operation_hash(&operation);
        let tx = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let mut state = postgres::load(&tx, &self.configuration, mission, true)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        authorize(actor, &state, demo::ProcessRole::Operator)?;
        let (replayed, _, mut executions) = postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        if replayed != state {
            return Err(MissionError::InvalidStoredState);
        }
        let profile = executions
            .profile
            .as_ref()
            .ok_or(MissionError::ScopeDenied)?;
        execution::check_sources(&self.candidate, &self.configuration, profile)?;
        for skill in &profile.skills {
            execution::check_manifest(&tx, &self.configuration, skill).await?;
            if super::execution_cooperative::partner(skill)?.is_some() {
                execution::check_manifest(
                    &tx,
                    &self.configuration,
                    &super::execution_cooperative::partner_binding(skill)?,
                )
                .await?;
            }
        }
        if let Some(retained) =
            postgres::retained(&tx, &self.configuration, actor, mission, key, &hash).await?
        {
            return Ok(retained);
        }
        let generation = if let Operation::Begun(binding) = &operation {
            if binding.source_policy_sha256 != self.candidate.sha256() {
                return Err(MissionError::AdmissionDenied);
            }
            check_begin(&state, &executions, binding)?;
            if binding.canonical_watermark_sha256
                != checkpoint::history_digest(
                    &tx,
                    &state,
                    &self.candidate,
                    self.configuration.source_actor_id,
                )
                .await?
            {
                return Err(MissionError::StaleRevision);
            }
            binding.next_generation
        } else {
            state.coordinator_generation
        };
        let change = demo::MissionRestoreEvent {
            schema_version: restore_wire::VERSION.into(),
            scope: Some(wire::scope_proto(&state.definition.scope)),
            actor_id: actor.actor_id.as_bytes().to_vec(),
            coordinator_generation: generation,
            idempotency_key: key.into(),
            request_sha256: hash.to_vec(),
            mission_sequence: state
                .mission_sequence
                .checked_add(1)
                .ok_or(MissionError::InvalidStoredState)?,
            operation: Some(operation),
        };
        let previous = postgres::last_event(&tx, &state).await?;
        let event = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            restore_wire::payload(&change),
            Some(previous),
        )
        .await?;
        let scope = &state.definition.scope;
        let row = tx.query_one("SELECT protobuf FROM engram.event_admission_records WHERE tenant_id=$1 AND site_id=$2 AND event_id=$3", &[&scope.tenant_id,&scope.site_id,&event]).await.map_err(database)?;
        let bytes: Vec<u8> = row.get(0);
        replay(
            &mut state,
            &mut executions,
            &change,
            Some((event, sha2::Sha256::digest(&bytes).into())),
        )?;
        if let Some(Operation::Committed(committed)) = &change.operation {
            let policy = committed
                .replacement_policy
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?;
            let s = &state.definition.scope;
            tx.execute("INSERT INTO engram.swarm_execution_policies(tenant_id,site_id,purpose,purpose_scope,mission_id,policy_epoch,bundle_sha256,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5::text::numeric,$6,$7)", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&policy.policy_epoch.to_string(),&execution_wire::digest(policy).as_slice(),&event]).await.map_err(database)?;
        }
        postgres::update_head(&tx, &state, event).await?;
        let result = receipt(&state, key, hash, vec![]);
        postgres::record(&tx, &state, actor, &result, event).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}

fn binding_mission(binding: &demo::SimulationRestoreBinding) -> Result<super::Uuid, MissionError> {
    wire::id(
        &binding
            .scope
            .as_ref()
            .ok_or(MissionError::InvalidArgument)?
            .mission_id,
    )
}

// Every mission mutation already appends through this boundary under its owner row lock.
// Exact retained retries append nothing and remain readable while a transition is blocked.
pub(super) async fn check_append(
    tx: &super::Transaction<'_>,
    admission: &super::SchemaAdmission<'_>,
    candidate: &super::SourceAdmissionPolicySnapshot,
    config: &super::OwnerConfiguration,
    previous: Option<super::Uuid>,
    next_type: &str,
) -> Result<(), MissionError> {
    use prost::Message;
    let Some(previous) = previous else {
        return Ok(());
    };
    if next_type == restore_wire::EVENT_TYPE {
        return Ok(());
    }
    let row = tx.query_one("SELECT protobuf FROM engram.event_admission_records WHERE tenant_id=$1 AND site_id=$2 AND event_id=$3", &[&config.tenant_id,&config.site_id,&previous]).await.map_err(database)?;
    let bytes: Vec<u8> = row.get(0);
    let envelope = super::EventEnvelope::decode(bytes.as_slice())
        .map_err(|_| MissionError::InvalidStoredState)?;
    if envelope.event_type != restore_wire::EVENT_TYPE {
        return Ok(());
    }
    let valid = admission
        .decode(&bytes)
        .map_err(|_| MissionError::InvalidStoredState)?;
    if envelope.event_id != previous.as_bytes()
        || envelope.source_actor_id != config.source_actor_id.as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    let history = demo::MissionRestoreEvent::decode(
        envelope
            .payload
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .value
            .as_slice(),
    )
    .map_err(|_| MissionError::InvalidStoredState)?;
    candidate
        .evaluate(valid)
        .map_err(|_| MissionError::AdmissionDenied)?;
    if !matches!(
        history.operation,
        Some(demo::mission_restore_event::Operation::Activated(_))
    ) {
        return Err(MissionError::ResourceBusy);
    }
    Ok(())
}
