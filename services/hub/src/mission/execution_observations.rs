use super::{
    database, execution, execution_artifacts, execution_postgres, execution_wire, postgres, wire,
    AuthenticatedActor, MissionStore,
};
use crate::events::{
    append_local_candidate_robot_event_in_transaction, require_current_local_candidate,
    scope_transaction, EventAppendDisposition,
};
use crate::{append::TrustedEventScope, robots::load_active_for_update};
use engram_core::demo::{self, ProcessRole};
use engram_mission::MissionError;
use prost::Message;
use serde_json::json;
use std::path::Path;
use uuid::Uuid;

impl MissionStore<'_> {
    /// Admit one authenticated public sensor Event and its reopened CAS bytes.
    /// This records evidence, never a successful effect or task closure.
    ///
    /// # Errors
    /// Wrong role/source/robot/run, changed policy, missing or changed evidence,
    /// path links and changed observation identity leave the transaction empty.
    #[allow(
        clippy::too_many_lines,
        reason = "source admission and all evidence indexes must share this transaction"
    )]
    pub async fn admit_observation(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
        signed_event: &[u8],
        artifact_root: &Path,
    ) -> Result<Uuid, MissionError> {
        self.scope(actor)?;
        if actor.role != ProcessRole::Driver {
            return Err(MissionError::ScopeDenied);
        }
        let validated = self
            .ledger
            .schema_admission
            .decode(signed_event)
            .map_err(|_| MissionError::AdmissionDenied)?;
        let envelope = validated.event();
        if envelope.event_type != execution_wire::OBSERVATION_EVENT_TYPE
            || envelope.source_actor_id != actor.actor_id.as_bytes()
        {
            return Err(MissionError::ScopeDenied);
        }
        let observed = demo::RobotObservation::decode(
            envelope
                .payload
                .as_ref()
                .ok_or(MissionError::AdmissionDenied)?
                .value
                .as_slice(),
        )
        .map_err(|_| MissionError::AdmissionDenied)?;
        let event = wire::id(&envelope.event_id)?;
        let robot = wire::id(&observed.robot_id)?;
        let source = wire::id(&envelope.source_actor_id)?;
        let recorded_at = execution_postgres::utc(envelope.recorded_at.as_ref())?;
        let observation = wire::id(&observed.observation_id)?;
        let boot = wire::id(&envelope.robot_boot_id)?;
        let tx = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let state = postgres::load(&tx, &self.configuration, mission, true)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        if actor.generation != state.coordinator_generation {
            return Err(MissionError::StaleGeneration);
        }
        let s = &state.definition.scope;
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
        let time = observed
            .sample_time
            .as_ref()
            .ok_or(MissionError::AdmissionDenied)?;
        if envelope.tenant_id != s.tenant_id.as_bytes()
            || envelope.site_id != s.site_id.as_bytes()
            || envelope.robot_id != observed.robot_id
            || observed.scope.as_ref() != Some(&wire::scope_proto(s))
            || !super::execution_lift::source_matches(&profile, &observed)
            || time.epoch != profile.run_epoch
            || !profile.workers.iter().any(|worker| {
                worker.robot_id == observed.robot_id
                    && worker.sensor_actor_id == actor.actor_id.as_bytes()
            })
        {
            return Err(MissionError::ScopeDenied);
        }
        self.candidate
            .evaluate(validated)
            .map_err(|_| MissionError::AdmissionDenied)?;
        let scope = TrustedEventScope::new(
            s.tenant_id,
            s.site_id,
            self.configuration.source_actor_id,
            robot,
            &s.purpose,
        )
        .map_err(|_| MissionError::ScopeDenied)?;
        let active = load_active_for_update(&tx, &scope)
            .await
            .map_err(|_| MissionError::InvalidStoredState)?
            .ok_or(MissionError::ScopeDenied)?;
        if profile
            .skills
            .iter()
            .filter(|binding| binding.robot_id == observed.robot_id)
            .any(|binding| {
                binding.manifest_version != active.token.manifest_version
                    || binding.manifest_activation_generation != active.token.activation_generation
                    || binding.manifest_sha256 != active.token.manifest_storage_sha256
            })
        {
            return Err(MissionError::ScopeDenied);
        }
        if profile
            .skills
            .iter()
            .filter_map(|b| b.carrier.as_ref())
            .any(|q| {
                q.carrier_robot_id == observed.robot_id
                    && (q.carrier_manifest_version != active.token.manifest_version
                        || q.carrier_manifest_activation_generation
                            != active.token.activation_generation
                        || q.carrier_manifest_sha256 != active.token.manifest_storage_sha256)
            })
        {
            return Err(MissionError::ScopeDenied);
        }
        check_sensor(active.manifest.as_proto(), &observed)?;
        let execution = if observed.execution_id.is_empty() {
            None
        } else {
            let id = wire::id(&observed.execution_id)?;
            let (request, _) = execution_postgres::execution_request(
                &tx,
                &state,
                id,
                &self.ledger.schema_admission,
                &self.candidate,
                self.configuration.source_actor_id,
            )
            .await?;
            if request.command.as_ref().is_none_or(|command| {
                command
                    .lease
                    .as_ref()
                    .is_none_or(|lease| lease.gateway_boot_id != boot.as_bytes())
                    || (command.robot_id != observed.robot_id
                        && !command
                            .participants
                            .iter()
                            .any(|p| p.robot_id == observed.robot_id))
            }) || request
                .input
                .as_ref()
                .is_none_or(|input| time.tick < input.run_tick)
            {
                return Err(MissionError::ScopeDenied);
            }
            Some(id)
        };
        let byte_size = execution_artifacts::observation(artifact_root, &observed)?;
        if let Some(row)=tx.query_opt("SELECT o.event_id,a.protobuf FROM engram.swarm_observations o JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE o.tenant_id=$1 AND o.site_id=$2 AND o.purpose=$3 AND o.mission_id=$4 AND o.observation_id=$5",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&observation]).await.map_err(database)? {if row.get::<_,Uuid>(0)!=event || row.get::<_,Vec<u8>>(1)!=signed_event {return Err(MissionError::IdempotencyConflict);}return Ok(event);}
        let previous = postgres::last_event(&tx, &state).await?;
        super::restore::check_append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.configuration,
            Some(previous),
            execution_wire::OBSERVATION_EVENT_TYPE,
        )
        .await?;
        if execution.is_none() {
            let (_, _, executions) = postgres::history_with_execution(
                &tx,
                &state,
                &self.ledger.schema_admission,
                &self.candidate,
                self.configuration.source_actor_id,
            )
            .await?;
            if executions.restore.boot(&profile) != boot.as_bytes() {
                return Err(MissionError::ScopeDenied);
            }
        }
        let admitted = append_local_candidate_robot_event_in_transaction(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            signed_event,
            robot,
            boot,
        )
        .await
        .map_err(|_| MissionError::Database)?;
        if !matches!(admitted.disposition,EventAppendDisposition::Accepted(ref durable)|EventAppendDisposition::Duplicate(ref durable) if durable.event_id==event)
        {
            return Err(MissionError::AdmissionDenied);
        }
        let evidence = Uuid::now_v7();
        let segment = Uuid::now_v7();
        tx.execute("INSERT INTO engram.evidence_objects(evidence_id,tenant_id,site_id,kind,uri,mime_type,byte_size,sha256,created_at,encrypted,retention_class,privacy_class,source_actor_id,purpose_scope) VALUES($1,$2,$3,'TELEMETRY',$4,'application/vnd.engram.swarm-observation+protobuf',$5::text::numeric,$6,$7,false,'AUDIT_REQUIRED','SITE_INTERNAL',$8,ARRAY[$9])",&[&evidence,&s.tenant_id,&s.site_id,&format!("engram-cas:sha256:{}",execution_wire::hex(&observed.evidence_sha256)),&byte_size.to_string(),&observed.evidence_sha256,&recorded_at,&source,&s.purpose]).await.map_err(database)?;
        let metadata = json!({"evidence_class":"SIMULATED","run_id":s.run_id.to_string(),"epoch":time.epoch.to_string(),"tick":time.tick.to_string(),"source_profile_sha256":execution_wire::hex(&observed.source_profile_sha256)});
        tx.execute("INSERT INTO engram.evidence_segments(evidence_segment_id,tenant_id,site_id,evidence_id,frame_start,frame_end,channel_or_topic,purpose_scope,metadata) VALUES($1,$2,$3,$4,$5::text::numeric,$5::text::numeric,$6,ARRAY[$7],$8)",&[&segment,&s.tenant_id,&s.site_id,&evidence,&time.tick.to_string(),&observed.sensor_name,&s.purpose,&metadata]).await.map_err(database)?;
        tx.execute("INSERT INTO engram.event_evidence_segments(tenant_id,site_id,event_id,evidence_segment_id,purpose_scope) VALUES($1,$2,$3,$4,ARRAY[$5])",&[&s.tenant_id,&s.site_id,&event,&segment,&s.purpose]).await.map_err(database)?;
        tx.execute("INSERT INTO engram.swarm_observations(tenant_id,site_id,purpose,purpose_scope,mission_id,observation_id,execution_id,robot_id,tick,event_id,evidence_segment_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6,$7,$8::text::numeric,$9,$10)",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&observation,&execution,&robot,&time.tick.to_string(),&event,&segment]).await.map_err(database)?;
        tx.commit().await.map_err(database)?;
        Ok(event)
    }
}

pub(super) fn check_sensor(
    manifest: &engram_core::proto::RobotManifest,
    observed: &demo::RobotObservation,
) -> Result<(), MissionError> {
    let sensor = manifest
        .sensor_capabilities
        .iter()
        .find(|sensor| {
            sensor.capability_id == observed.sensor_name
                && sensor.status == engram_core::proto::CapabilityStatus::Available as i32
        })
        .ok_or(MissionError::ScopeDenied)?;
    match observed.reading.as_ref() {
        Some(demo::robot_observation::Reading::Odometry(_)) if sensor.modality == "odometry" => {
            Ok(())
        }
        Some(demo::robot_observation::Reading::Proximity(_)) if sensor.modality == "proximity" => {
            Ok(())
        }
        Some(demo::robot_observation::Reading::Joints(_)) if sensor.modality == "joints" => Ok(()),
        Some(demo::robot_observation::Reading::Manipulation(_))
            if sensor.modality == "manipulation" =>
        {
            Ok(())
        }
        Some(demo::robot_observation::Reading::BatteryService(_))
            if sensor.modality == "battery-service" =>
        {
            Ok(())
        }
        Some(demo::robot_observation::Reading::Carrier(_)) if sensor.modality == "carrier" => {
            Ok(())
        }
        Some(demo::robot_observation::Reading::ConstructionInspection(_))
            if sensor.modality == "construction-inspection" =>
        {
            Ok(())
        }
        None if !observed.available => Ok(()),
        _ => Err(MissionError::ScopeDenied),
    }
}
