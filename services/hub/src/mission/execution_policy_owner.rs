//! Operator-only candidate policy admission and current immutable epoch lookup.
use super::{
    append, authorize, database, execution, execution_policy, execution_postgres, execution_wire,
    postgres, receipt, wire, AuthenticatedActor, MissionStore,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use engram_core::demo::{self, mission_execution_event::Operation, ProcessRole};
use engram_core::event::SchemaAdmission;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_mission::{MissionError, MissionSnapshot};
use prost::Message;
use tokio_postgres::Transaction;
use uuid::Uuid;

impl MissionStore<'_> {
    /// Admit an exact candidate Cedar bundle from the authenticated operator.
    /// This server-only operation conveys no human policy approval. Callers
    /// must obtain the required approval before any nonfixture activation.
    /// No default policy or worker-facing policy management surface exists.
    ///
    /// # Errors
    /// Invalid schema/policy, stale epochs, changed retries, or any released
    /// execution whose effect remains unresolved refuse the entire transaction.
    #[allow(
        clippy::too_many_lines,
        reason = "epoch admission and command-release barrier share one locked transaction"
    )]
    pub async fn configure_execution_policy(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
        bundle: &demo::SimulationCedarPolicy,
        expected_epoch: u64,
        key: &str,
    ) -> Result<demo::IntentReceipt, MissionError> {
        self.scope(actor)?;
        if !engram_mission::valid_name(key) {
            return Err(MissionError::InvalidArgument);
        }
        execution_policy::validate(bundle)?;
        let hash = request_hash(bundle, expected_epoch);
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
        authorize(actor, &state, ProcessRole::Operator)?;
        let profile = execution_postgres::profile(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?
        .ok_or(MissionError::ScopeDenied)?;
        execution::check_sources(&self.candidate, &self.configuration, &profile)?;
        for binding in &profile.skills {
            execution::check_manifest(&tx, &self.configuration, binding).await?;
        }
        if bundle.execution_profile_sha256 != execution_wire::digest(&profile)
            || bundle.context_mapping_version
                != match profile.schema_version.as_str() {
                    super::execution_service::PROFILE => execution_policy::SERVICE_MAPPING,
                    super::execution_carrier::PROFILE => execution_policy::CARRIER_MAPPING,
                    super::execution_construction::PROFILE => {
                        execution_policy::CONSTRUCTION_MAPPING
                    }
                    super::execution_wire::MIXED_PROFILE => execution_policy::MIXED_MAPPING,
                    super::execution_manipulation::PROFILE => {
                        execution_policy::MANIPULATION_MAPPING
                    }
                    super::execution_lift::PROFILE => execution_policy::LIFT_MAPPING,
                    _ => execution_policy::MAPPING,
                }
        {
            return Err(MissionError::ScopeDenied);
        }
        let current = current(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        if let Some(retained) =
            postgres::retained(&tx, &self.configuration, actor, mission, key, &hash).await?
        {
            if current.as_ref() != Some(bundle) {
                return Err(MissionError::ScopeDenied);
            }
            return Ok(retained);
        }
        if current.as_ref().map_or(0, |p| p.policy_epoch) != expected_epoch
            || expected_epoch.checked_add(1) != Some(bundle.policy_epoch)
        {
            return Err(MissionError::StaleRevision);
        }
        let s = &state.definition.scope;
        // A lost release response is still a release. UNKNOWN retains the
        // barrier until an admitted VERIFIED result closes that task.
        let released: bool = tx.query_one("SELECT EXISTS(SELECT 1 FROM engram.swarm_command_outbox o JOIN engram.swarm_execution_requests r USING(tenant_id,site_id,purpose,mission_id,execution_id) JOIN engram.swarm_tasks t USING(tenant_id,site_id,purpose,mission_id,task_name) WHERE o.tenant_id=$1 AND o.site_id=$2 AND o.purpose=$3 AND o.mission_id=$4 AND o.state IN ('DISPATCHED','ACKNOWLEDGED','UNKNOWN') AND t.state<>'VERIFIED')", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id]).await.map_err(database)?.get(0);
        if released {
            return Err(MissionError::ResourceBusy);
        }
        state.mission_sequence = state
            .mission_sequence
            .checked_add(1)
            .ok_or(MissionError::InvalidStoredState)?;
        let history = execution::history(
            &state,
            actor,
            key,
            hash,
            Operation::PolicyConfigured(bundle.clone()),
        );
        let previous = postgres::last_event(&tx, &state).await?;
        let event = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            execution_wire::payload(&history),
            Some(previous),
        )
        .await?;
        tx.execute("INSERT INTO engram.swarm_execution_policies(tenant_id,site_id,purpose,purpose_scope,mission_id,policy_epoch,bundle_sha256,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5::text::numeric,$6,$7)", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&bundle.policy_epoch.to_string(),&execution_wire::digest(bundle).as_slice(),&event]).await.map_err(database)?;
        postgres::update_head(&tx, &state, event).await?;
        let result = receipt(&state, key, hash, vec![]);
        postgres::record(&tx, &state, actor, &result, event).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}

pub(super) fn request_hash(bundle: &demo::SimulationCedarPolicy, expected_epoch: u64) -> [u8; 32] {
    wire::request_hash(
        "execution-policy",
        &[&bundle.encode_to_vec(), &expected_epoch.to_be_bytes()],
    )
}

pub(super) async fn current(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<Option<demo::SimulationCedarPolicy>, MissionError> {
    let s = &state.definition.scope;
    let Some(row) = tx.query_opt("SELECT p.policy_epoch::text,p.bundle_sha256,a.protobuf FROM engram.swarm_execution_policies p JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE p.tenant_id=$1 AND p.site_id=$2 AND p.purpose=$3 AND p.mission_id=$4 ORDER BY policy_epoch DESC LIMIT 1", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id]).await.map_err(database)? else { return Ok(None); };
    let bytes = row.get::<_, Vec<u8>>(2);
    let valid = admission
        .decode(&bytes)
        .map_err(|_| MissionError::InvalidStoredState)?;
    let bundle = if valid.event().event_type == super::restore_wire::EVENT_TYPE {
        let envelope = valid.event();
        let history = demo::MissionRestoreEvent::decode(
            envelope
                .payload
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?
                .value
                .as_slice(),
        )
        .map_err(|_| MissionError::InvalidStoredState)?;
        if envelope.source_actor_id != source.as_bytes()
            || envelope.tenant_id != s.tenant_id.as_bytes()
            || envelope.site_id != s.site_id.as_bytes()
            || history.scope.as_ref() != Some(&wire::scope_proto(s))
            || history.actor_id != state.definition.operator_actor_id.as_bytes()
        {
            return Err(MissionError::InvalidStoredState);
        }
        candidate
            .evaluate(valid)
            .map_err(|_| MissionError::AdmissionDenied)?;
        let Some(demo::mission_restore_event::Operation::Committed(committed)) = history.operation
        else {
            return Err(MissionError::InvalidStoredState);
        };
        committed
            .replacement_policy
            .ok_or(MissionError::InvalidStoredState)?
    } else {
        let history = admitted(&bytes, state, admission, candidate, source)?;
        if history.actor_id != state.definition.operator_actor_id.as_bytes() {
            return Err(MissionError::InvalidStoredState);
        }
        let Some(Operation::PolicyConfigured(bundle)) = history.operation else {
            return Err(MissionError::InvalidStoredState);
        };
        bundle
    };
    if bundle.policy_epoch.to_string() != row.get::<_, String>(0)
        || execution_wire::digest(&bundle).as_slice() != row.get::<_, Vec<u8>>(1)
    {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(Some(bundle))
}

pub(super) async fn retained_bundle(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    decision: Uuid,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<Vec<u8>, MissionError> {
    let s = &state.definition.scope;
    let row = tx.query_opt("SELECT a.protobuf FROM engram.swarm_execution_requests r JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE r.tenant_id=$1 AND r.site_id=$2 AND r.purpose=$3 AND r.mission_id=$4 AND r.decision_id=$5", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&decision]).await.map_err(database)?.ok_or(MissionError::InvalidStoredState)?;
    let history = admitted(
        &row.get::<_, Vec<u8>>(0),
        state,
        admission,
        candidate,
        source,
    )?;
    let Some(Operation::Requested(requested)) = history.operation else {
        return Err(MissionError::InvalidStoredState);
    };
    Ok(requested
        .input
        .ok_or(MissionError::InvalidStoredState)?
        .policy_evaluation
        .ok_or(MissionError::InvalidStoredState)?
        .policy_bundle_sha256)
}

fn admitted(
    bytes: &[u8],
    state: &MissionSnapshot,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<demo::MissionExecutionEvent, MissionError> {
    let valid = admission
        .decode(bytes)
        .map_err(|_| MissionError::InvalidStoredState)?;
    let event = valid.event();
    let s = &state.definition.scope;
    if event.source_actor_id != source.as_bytes()
        || event.tenant_id != s.tenant_id.as_bytes()
        || event.site_id != s.site_id.as_bytes()
        || event.event_type != execution_wire::EVENT_TYPE
    {
        return Err(MissionError::InvalidStoredState);
    }
    let history = demo::MissionExecutionEvent::decode(
        event
            .payload
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .value
            .as_slice(),
    )
    .map_err(|_| MissionError::InvalidStoredState)?;
    if history.scope.as_ref() != Some(&wire::scope_proto(s)) {
        return Err(MissionError::InvalidStoredState);
    }
    candidate
        .evaluate(valid)
        .map_err(|_| MissionError::AdmissionDenied)?;
    Ok(history)
}
