//! Operator read/recheck of canonical history; no restore or execution authority.
use super::{
    authorize, database, demo, postgres, wire, AuthenticatedActor, EventEnvelope, Message,
    MissionError, MissionSnapshot, MissionStore, SourceAdmissionPolicySnapshot, Transaction, Uuid,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use sha2::{Digest, Sha256};
use tokio_postgres::IsolationLevel;

/// Identity of one read-only canonical mission cut, not a complete World cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MissionCheckpointWatermark {
    /// Original mission identity.
    pub mission_id: Uuid,
    /// Original simulated run identity.
    pub run_id: Uuid,
    /// Authority generation at the cut.
    pub coordinator_generation: u64,
    /// Last admitted original mission history sequence.
    pub mission_sequence: u64,
    /// Scoped digest of the complete admitted history and source-policy identity.
    pub sha256: [u8; 32],
}

impl MissionStore<'_> {
    /// Compare a trusted frozen native report set with admitted canonical history.
    /// This read grants no authority and does not authenticate or restore a World.
    ///
    /// # Errors
    /// Stale authority, boot or reports refuse a coordinated checkpoint.
    pub async fn checkpoint_watermark_for_native(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
        native_boot: Uuid,
        reports: &[demo::GatewayExecutionReconciliation],
        expected: Option<&MissionCheckpointWatermark>,
    ) -> Result<MissionCheckpointWatermark, MissionError> {
        self.read_checkpoint(actor, mission_id, expected, Some((native_boot, reports)))
            .await
    }

    /// Read a canonical watermark; an expected cut must still be exact.
    ///
    /// # Errors
    /// Refuses stale authority, changed history or invalid retained state.
    pub async fn checkpoint_watermark(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
        expected: Option<&MissionCheckpointWatermark>,
    ) -> Result<MissionCheckpointWatermark, MissionError> {
        self.read_checkpoint(actor, mission_id, expected, None)
            .await
    }

    async fn read_checkpoint(
        &mut self,
        actor: &AuthenticatedActor,
        mission_id: Uuid,
        expected: Option<&MissionCheckpointWatermark>,
        native: Option<(Uuid, &[demo::GatewayExecutionReconciliation])>,
    ) -> Result<MissionCheckpointWatermark, MissionError> {
        self.scope(actor)?;
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await
            .map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let state = postgres::load(&tx, &self.configuration, mission_id, false)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        authorize(actor, &state, demo::ProcessRole::Operator)?;
        let (replayed, _, execution) = postgres::history_with_execution(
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
        if native.is_some_and(|(boot, reports)| !execution.matches_checkpoint(boot, reports)) {
            return Err(MissionError::StaleRevision);
        }
        let sha256 = history_digest(
            &tx,
            &state,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let watermark = MissionCheckpointWatermark {
            mission_id,
            run_id: state.definition.scope.run_id,
            coordinator_generation: state.coordinator_generation,
            mission_sequence: state.mission_sequence,
            sha256,
        };
        if expected.is_some_and(|cut| cut != &watermark) {
            return Err(MissionError::StaleRevision);
        }
        tx.commit().await.map_err(database)?;
        Ok(watermark)
    }
}

pub(super) async fn history_digest(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    candidate: &SourceAdmissionPolicySnapshot,
    source: Uuid,
) -> Result<[u8; 32], MissionError> {
    let mut digest = Sha256::new();
    digest.update(b"engram.swarm-demo/canonical-mission-watermark.v1\0");
    digest.update(candidate.sha256());
    digest.update(candidate.policy_epoch().to_be_bytes());
    digest.update(source.as_bytes());
    let s = &state.definition.scope;
    let scope = wire::scope_proto(s).encode_to_vec();
    digest.update(
        u64::try_from(scope.len())
            .map_err(|_| MissionError::InvalidStoredState)?
            .to_be_bytes(),
    );
    digest.update(scope);
    let mut cursor = 0_u64;
    while cursor < state.mission_sequence {
        let rows = tx.query("SELECT h.mission_sequence::text,h.event_id,a.protobuf FROM engram.swarm_mission_history h JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE h.tenant_id=$1 AND h.site_id=$2 AND h.purpose=$3 AND h.mission_id=$4 AND h.mission_sequence > $5::text::numeric AND h.mission_sequence <= $6::text::numeric ORDER BY h.mission_sequence LIMIT 64", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&cursor.to_string(),&state.mission_sequence.to_string()]).await.map_err(database)?;
        if rows.is_empty() {
            return Err(MissionError::InvalidStoredState);
        }
        for row in rows {
            let sequence = row
                .get::<_, String>(0)
                .parse::<u64>()
                .map_err(|_| MissionError::InvalidStoredState)?;
            if cursor.checked_add(1) != Some(sequence) {
                return Err(MissionError::InvalidStoredState);
            }
            let id: Uuid = row.get(1);
            let bytes: Vec<u8> = row.get(2);
            let envelope = EventEnvelope::decode(bytes.as_slice())
                .map_err(|_| MissionError::InvalidStoredState)?;
            if envelope.event_id != id.as_bytes() {
                return Err(MissionError::InvalidStoredState);
            }
            digest.update(sequence.to_be_bytes());
            digest.update(id.as_bytes());
            digest.update(
                u64::try_from(bytes.len())
                    .map_err(|_| MissionError::InvalidStoredState)?
                    .to_be_bytes(),
            );
            digest.update(bytes);
            cursor = sequence;
        }
    }
    Ok(digest.finalize().into())
}
