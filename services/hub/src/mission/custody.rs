//! Custody is a projection of admitted execution history, never a second writer.
use super::{execution_manipulation, wire};
use engram_core::demo;
use engram_mission::MissionError;
use std::collections::BTreeMap;
use uuid::Uuid;

/// A requested or UNKNOWN physical transition never restores a prior certainty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustodyStatus {
    Unresolved,
    Held,
    Placed,
    CarrierSupported,
}

/// Exact provenance of the latest physical transition for one named part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartCustody {
    pub part_name: String,
    pub grasp_name: String,
    pub status: CustodyStatus,
    /// Last verified holder, retained through unresolved placement.
    pub holder_robot_id: Option<Uuid>,
    pub acting_robot_id: Uuid,
    /// Ordered participants and original grasp roles; one entry for legacy custody.
    pub holder_robot_ids: Vec<Uuid>,
    pub acting_robot_ids: Vec<Uuid>,
    pub grasp_names: Vec<String>,
    pub destination_name: String,
    /// Exact frozen carrier support qualification, absent for legacy arm custody.
    pub carrier_qualification_sha256: Vec<u8>,
    pub execution_id: Uuid,
    pub verification_id: Option<Uuid>,
    pub outcome_event_id: Option<Uuid>,
    pub mission_sequence: u64,
}

#[derive(Default)]
pub(super) struct CustodyReplay {
    pub parts: BTreeMap<String, PartCustody>,
}
impl CustodyReplay {
    pub fn check_binding(
        &self,
        robot: Uuid,
        request: &demo::SkillRequest,
        binding: &demo::SimulationSkillBinding,
    ) -> Result<(), MissionError> {
        let Some(q) = &binding.carrier else {
            return self.check(robot, request);
        };
        let (part, grasp, _) =
            execution_manipulation::names(request).ok_or(MissionError::InvalidArgument)?;
        let carrier = wire::id(&q.carrier_robot_id)?;
        let participants = [robot, carrier];
        if self.parts.values().any(|c| {
            c.part_name != part
                && (c.holder_robot_ids.iter().any(|r| participants.contains(r))
                    || (c.status == CustodyStatus::Unresolved
                        && c.acting_robot_ids.iter().any(|r| participants.contains(r))))
        }) {
            return Err(MissionError::ResourceBusy);
        }
        let c = self.parts.get(part).ok_or(MissionError::ResourceBusy)?;
        let placed = matches!(
            request.operation,
            Some(demo::skill_request::Operation::Place(_))
        );
        if c.grasp_names != [grasp]
            || if placed {
                c.status != CustodyStatus::Held || c.holder_robot_ids != [robot]
            } else {
                c.status != CustodyStatus::CarrierSupported
                    || c.holder_robot_ids != [carrier]
                    || c.destination_name != q.support_target_name
                    || c.carrier_qualification_sha256 != super::execution_wire::digest(q)
            }
        {
            return Err(MissionError::ResourceBusy);
        }
        Ok(())
    }

    pub fn check(&self, robot: Uuid, request: &demo::SkillRequest) -> Result<(), MissionError> {
        let names = execution_manipulation::names(request);
        let mut participants = vec![robot];
        let mut grasps = names.map_or_else(Vec::new, |(_, grasp, _)| vec![grasp.to_owned()]);
        if let Some((peer, grasp)) = execution_manipulation::partner(request) {
            participants.push(wire::id(peer)?);
            grasps.push(grasp.into());
        }
        if participants.len() == 2 && participants[0] == participants[1] {
            return Err(MissionError::InvalidArgument);
        }
        let continues = execution_manipulation::is_transport(request)
            || names.is_some_and(|(_, _, destination)| !destination.is_empty());
        for custody in self.parts.values().filter(|c| {
            c.holder_robot_ids.iter().any(|r| participants.contains(r))
                || (c.status == CustodyStatus::Unresolved
                    && c.acting_robot_ids.iter().any(|r| participants.contains(r)))
        }) {
            if custody.status != CustodyStatus::Held
                || !continues
                || names.is_none_or(|(part, _, _)| part != custody.part_name)
                || custody.holder_robot_ids != participants
                || custody.grasp_names != grasps
            {
                return Err(MissionError::ResourceBusy);
            }
        }
        if let Some((part, _, _)) = names {
            if !continues {
                if self.parts.contains_key(part) {
                    return Err(MissionError::ResourceBusy);
                }
            } else if self.parts.get(part).is_none_or(|c| {
                c.status != CustodyStatus::Held
                    || c.holder_robot_ids != participants
                    || c.grasp_names != grasps
            }) {
                return Err(MissionError::ResourceBusy);
            }
        }
        Ok(())
    }
    pub fn requested(
        &mut self,
        command: &demo::SkillCommand,
        binding: &demo::SimulationSkillBinding,
        sequence: u64,
    ) -> Result<(), MissionError> {
        let robot = wire::id(&command.robot_id)?;
        let request = command
            .request
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        self.check_binding(robot, request, binding)?;
        if let Some((part, grasp, destination)) = execution_manipulation::names(request) {
            let holder = self.parts.get(part).and_then(|c| c.holder_robot_id);
            let holders = self
                .parts
                .get(part)
                .map_or_else(Vec::new, |c| c.holder_robot_ids.clone());
            let mut actors = vec![robot];
            let mut grasps = vec![grasp.to_string()];
            if let Some((peer, name)) = execution_manipulation::partner(request) {
                actors.push(wire::id(peer)?);
                grasps.push(name.into());
            }
            if let Some(q) = &binding.carrier {
                actors.push(wire::id(&q.carrier_robot_id)?);
            }
            self.parts.insert(
                part.into(),
                PartCustody {
                    part_name: part.into(),
                    grasp_name: grasp.into(),
                    status: CustodyStatus::Unresolved,
                    holder_robot_id: holder,
                    acting_robot_id: robot,
                    holder_robot_ids: holders,
                    acting_robot_ids: actors,
                    grasp_names: grasps,
                    destination_name: binding
                        .carrier
                        .as_ref()
                        .map_or_else(|| destination.into(), |q| q.support_target_name.clone()),
                    carrier_qualification_sha256: binding
                        .carrier
                        .as_ref()
                        .map_or_else(Vec::new, |q| super::execution_wire::digest(q).to_vec()),
                    execution_id: wire::id(&command.execution_id)?,
                    verification_id: None,
                    outcome_event_id: None,
                    mission_sequence: sequence,
                },
            );
        }
        Ok(())
    }
    pub fn verified(
        &mut self,
        command: &demo::SkillCommand,
        record: &demo::SimulationExecutionVerified,
        binding: &demo::SimulationSkillBinding,
        sequence: u64,
    ) -> Result<(), MissionError> {
        let request = command
            .request
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let Some((part, _, destination)) = execution_manipulation::names(request) else {
            return Ok(());
        };
        let c = self
            .parts
            .get_mut(part)
            .ok_or(MissionError::InvalidStoredState)?;
        let result = record
            .verification
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        if c.execution_id != wire::id(&command.execution_id)?
            || c.status != CustodyStatus::Unresolved
        {
            return Err(MissionError::InvalidStoredState);
        }
        c.verification_id = Some(wire::id(&result.verification_id)?);
        c.outcome_event_id = Some(wire::id(&record.outcome_event_id)?);
        c.mission_sequence = sequence;
        if result.verdict == demo::EffectVerdict::Verified as i32 {
            if let Some(q) = &binding.carrier {
                if matches!(
                    request.operation,
                    Some(demo::skill_request::Operation::Pickup(_))
                ) {
                    c.status = CustodyStatus::Held;
                    c.holder_robot_ids = vec![wire::id(&binding.robot_id)?];
                    c.destination_name.clear();
                    c.carrier_qualification_sha256.clear();
                } else {
                    c.status = CustodyStatus::CarrierSupported;
                    c.holder_robot_ids = vec![wire::id(&q.carrier_robot_id)?];
                    c.destination_name.clone_from(&q.support_target_name);
                }
                c.holder_robot_id = Some(c.holder_robot_ids[0]);
                return Ok(());
            }
            c.status = if destination.is_empty() {
                CustodyStatus::Held
            } else {
                CustodyStatus::Placed
            };
            c.holder_robot_ids = if destination.is_empty() {
                c.acting_robot_ids.clone()
            } else {
                vec![]
            };
            c.holder_robot_id = if c.holder_robot_ids.len() == 1 {
                Some(c.holder_robot_ids[0])
            } else {
                None
            };
        }
        Ok(())
    }
}

impl super::MissionStore<'_> {
    /// Read admitted custody and original Outcome provenance at one mission cut.
    /// This observation does not grant control or a physical transfer permission.
    /// # Errors
    /// Current scope/source authorization and complete history replay are required.
    pub async fn read_custody(
        &mut self,
        actor: &super::AuthenticatedActor,
        mission: Uuid,
    ) -> Result<(u64, Vec<PartCustody>), MissionError> {
        use crate::events::{require_current_local_candidate, scope_transaction};
        self.scope(actor)?;
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .start()
            .await
            .map_err(super::database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let state = super::postgres::load(&tx, &self.configuration, mission, false)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        super::authorize_reader(actor, &state)?;
        let (_, _, executions) = super::postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let result = (
            state.mission_sequence,
            executions.custody.parts.into_values().collect(),
        );
        tx.commit().await.map_err(super::database)?;
        Ok(result)
    }
}
