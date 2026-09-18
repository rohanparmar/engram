//! Private freeze consumption; no execution or restore authority.
use super::GatewayBinding;
use engram_core::demo::{self, gateway_reply::Result as Reply};
use engram_mission::{valid_id, MissionError};
use prost::Message;
use uuid::Uuid;

/// An authenticated native freeze reply validated against the trusted binding.
#[derive(Clone, Debug, PartialEq)]
pub struct FrozenCheckpoint(demo::GatewayFrozenCut);

impl FrozenCheckpoint {
    /// Validate an already-authenticated response, never arbitrary sensor input.
    /// This validates coherence, not source admission or execution authority.
    /// # Errors
    /// Inconsistent original identities, clocks or report sets refuse.
    pub fn from_reply(
        binding: &GatewayBinding,
        request: &demo::GatewayFreeze,
        reply: &demo::GatewayReply,
    ) -> Result<Self, MissionError> {
        let denied = MissionError::InvalidStoredState;
        if !valid_id(binding.boot_id)
            || !super::super::valid_scope(&binding.scope)
            || !valid_bytes(&request.checkpoint_id)
            || request.configuration_sha256 != binding.configuration_sha256
            || request.expected_generation == 0
            || binding.run_epoch == 0
            || binding.dt_numerator == 0
            || binding.dt_denominator == 0
            || reply.encoded_len() > 1_048_576
        {
            return Err(denied);
        }
        let Some(Reply::FrozenCut(cut)) = &reply.result else {
            return Err(denied);
        };
        let status = reply.status.as_ref().ok_or(denied)?;
        let time = cut.time.as_ref().ok_or(denied)?;
        if !status.dispatch_fault
            || cut.checkpoint_id != request.checkpoint_id
            || cut.configuration_sha256 != binding.configuration_sha256
            || status.configuration_sha256 != binding.configuration_sha256
            || cut.original_boot_id != binding.boot_id.as_bytes()
            || cut.cut_sha256.len() != 32
            || status.time.as_ref() != Some(time)
            || time.run_id != binding.scope.run_id
            || time.epoch != binding.run_epoch
            || time.dt_numerator != binding.dt_numerator
            || time.dt_denominator != binding.dt_denominator
            || cut.reports.len() > 4096
            || cut
                .reports
                .windows(2)
                .any(|pair| pair[0].execution_id >= pair[1].execution_id)
            || cut.reports.iter().any(|r| {
                !valid_bytes(&r.execution_id) || r.report_cursor == 0 || r.report_sha256.len() != 32
            })
            || cut
                .reports
                .iter()
                .map(|r| r.report_cursor)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != cut.reports.len()
            || cut
                .reports
                .iter()
                .map(|r| r.report_cursor)
                .max()
                .unwrap_or(0)
                != cut.report_cursor
        {
            return Err(denied);
        }
        Ok(Self(cut.clone()))
    }
    #[must_use]
    pub fn native(&self) -> &demo::GatewayFrozenCut {
        &self.0
    }
}

fn valid_bytes(value: &[u8]) -> bool {
    Uuid::from_slice(value).is_ok_and(valid_id)
}

use super::super::gateway::GatewayCredentials;
use super::{journal::EventJournal, GatewayClient, NativeMissionDriver};

/// Trusted replacement transport identity, distinct from the retained original cut.
pub struct FrozenCheckpointHost<'a> {
    pub credentials: &'a GatewayCredentials,
    pub transport_boot_id: Uuid,
}
use engram_core::demo::gateway_frame::Payload;
use engram_hub::mission::{AuthenticatedActor, MissionCheckpointWatermark, MissionStore};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Durable private agreement between a frozen native cut and admitted history.
/// This is not a restore grant, a database backup or new-boot authority.
#[derive(Debug)]
pub struct CheckpointSeal {
    frozen: FrozenCheckpoint,
    watermark: MissionCheckpointWatermark,
    sha256: [u8; 32],
}
impl CheckpointSeal {
    #[must_use]
    pub fn native(&self) -> &demo::GatewayFrozenCut {
        self.frozen.native()
    }
    #[must_use]
    pub fn watermark(&self) -> &MissionCheckpointWatermark {
        &self.watermark
    }
    #[must_use]
    pub fn sha256(&self) -> [u8; 32] {
        self.sha256
    }
}

impl NativeMissionDriver {
    /// Freeze the original host, admit its original reports, then persist an
    /// exact native/canonical seal in a dedicated owned mode-0700 directory.
    /// No command, sensor sample, verified Outcome or authority is created.
    /// # Errors
    /// Authority, binding, report, private-file or durability failures refuse.
    /// A failed freeze stays frozen; retries keep the original checkpoint ID.
    pub async fn seal_checkpoint(
        &mut self,
        owner: &mut MissionStore<'_>,
        operator: &AuthenticatedActor,
        checkpoint: Uuid,
        directory: &Path,
    ) -> Result<CheckpointSeal, MissionError> {
        let mission = self.checkpoint_mission(checkpoint)?;
        let before = owner.checkpoint_watermark(operator, mission, None).await?;
        if before.coordinator_generation != self.actor.generation() {
            return Err(MissionError::StaleGeneration);
        }
        let mut files = self.checkpoint_files(directory, true)?;
        let name = format!("{}.seal", checkpoint.simple());
        if let Some(bytes) = files.read(&name)? {
            return self
                .recheck_seal(
                    owner,
                    operator,
                    checkpoint,
                    &bytes,
                    self.original_checkpoint_host(),
                )
                .await;
        }
        // Validate the driver's current source/authority even for an empty native set.
        owner.read_driver_work(&self.actor, mission, 0, 1).await?;
        let request = demo::GatewayFreeze {
            checkpoint_id: checkpoint.as_bytes().to_vec(),
            configuration_sha256: self.binding.configuration_sha256.to_vec(),
            expected_generation: before.coordinator_generation,
        };
        let frozen = self.freeze_original(&request).await?;
        let already_admitted = match owner
            .checkpoint_watermark_for_native(
                operator,
                mission,
                self.binding.boot_id,
                &frozen.native().reports,
                None,
            )
            .await
        {
            Ok(_) => true,
            Err(MissionError::StaleRevision) => false,
            Err(error) => return Err(error),
        };
        for required in &frozen.native().reports {
            let reconciled = if already_admitted {
                self.read_original_execution(required).await?.0
            } else {
                self.reconcile_original_execution(owner, mission, required.clone())
                    .await?
            };
            if reconciled != *required {
                return Err(MissionError::StaleRevision);
            }
        }
        let watermark = owner
            .checkpoint_watermark_for_native(
                operator,
                mission,
                self.binding.boot_id,
                &frozen.native().reports,
                None,
            )
            .await?;
        if watermark.coordinator_generation != request.expected_generation {
            return Err(MissionError::StaleGeneration);
        }
        let record = SealRecord {
            version: "engram.swarm-demo/canonical-native-seal.v1".into(),
            scope: Some(self.binding.scope.clone()),
            request: Some(request),
            native: Some(frozen.native().clone()),
            mission_sequence: watermark.mission_sequence,
            canonical_sha256: watermark.sha256.to_vec(),
        };
        let bytes = record.encode_to_vec();
        files.write_atomic(&name, &bytes)?;
        // Another process can advance canonical history during filesystem sync.
        // Such a file remains a historical cut and cannot be accepted as current.
        owner
            .checkpoint_watermark_for_native(
                operator,
                mission,
                self.binding.boot_id,
                &frozen.native().reports,
                Some(&watermark),
            )
            .await?;
        Ok(CheckpointSeal {
            frozen,
            watermark,
            sha256: Sha256::digest(&bytes).into(),
        })
    }

    /// Recheck a retained seal on its original frozen host without admitting
    /// reports or writing files/history. Replacement-host authority is absent.
    /// # Errors
    /// Missing/corrupt seal, changed native cut, DB/history/source or authority refuse.
    pub async fn recheck_checkpoint(
        &self,
        owner: &mut MissionStore<'_>,
        operator: &AuthenticatedActor,
        checkpoint: Uuid,
        directory: &Path,
    ) -> Result<CheckpointSeal, MissionError> {
        self.checkpoint_mission(checkpoint)?;
        let files = self.checkpoint_files(directory, false)?;
        let bytes = files
            .read(&format!("{}.seal", checkpoint.simple()))?
            .ok_or(MissionError::InvalidStoredState)?;
        self.recheck_seal(
            owner,
            operator,
            checkpoint,
            &bytes,
            self.original_checkpoint_host(),
        )
        .await
    }

    /// Recheck an existing seal against a separately authenticated replacement host.
    /// No native or canonical authority is activated.
    /// # Errors
    /// Changed transport identity, original cut, canonical history or authority refuse.
    pub async fn recheck_checkpoint_on_frozen_host(
        &self,
        owner: &mut MissionStore<'_>,
        operator: &AuthenticatedActor,
        checkpoint: Uuid,
        directory: &Path,
        host: FrozenCheckpointHost<'_>,
    ) -> Result<CheckpointSeal, MissionError> {
        if !valid_id(host.transport_boot_id)
            || host.transport_boot_id == self.binding.boot_id
            || host.credentials.peer_uid != self.operator.peer_uid
        {
            return Err(MissionError::InvalidArgument);
        }
        self.checkpoint_mission(checkpoint)?;
        let files = self.checkpoint_files(directory, false)?;
        let bytes = files
            .read(&format!("{}.seal", checkpoint.simple()))?
            .ok_or(MissionError::InvalidStoredState)?;
        self.recheck_seal(owner, operator, checkpoint, &bytes, host)
            .await
    }

    fn original_checkpoint_host(&self) -> FrozenCheckpointHost<'_> {
        FrozenCheckpointHost {
            credentials: &self.operator,
            transport_boot_id: self.binding.boot_id,
        }
    }

    fn checkpoint_mission(&self, checkpoint: Uuid) -> Result<Uuid, MissionError> {
        if !valid_id(checkpoint) {
            return Err(MissionError::InvalidArgument);
        }
        Uuid::from_slice(&self.binding.scope.mission_id).map_err(|_| MissionError::InvalidArgument)
    }

    fn checkpoint_files(
        &self,
        directory: &Path,
        initialize: bool,
    ) -> Result<EventJournal, MissionError> {
        let mut digest = Sha256::new();
        digest.update(b"engram.swarm-demo/canonical-native-seal.v1\0");
        digest.update(self.binding.scope.encode_to_vec());
        digest.update(self.binding.boot_id.as_bytes());
        digest.update(self.binding.configuration_sha256);
        digest.update(self.binding.run_epoch.to_be_bytes());
        digest.update(self.binding.dt_numerator.to_be_bytes());
        digest.update(self.binding.dt_denominator.to_be_bytes());
        let binding = digest.finalize();
        if initialize {
            EventJournal::open(directory, self.operator.peer_uid, &binding)
        } else {
            EventJournal::open_existing(directory, self.operator.peer_uid, &binding)
        }
    }

    async fn freeze_original(
        &self,
        request: &demo::GatewayFreeze,
    ) -> Result<FrozenCheckpoint, MissionError> {
        self.freeze_on_host(request, self.original_checkpoint_host())
            .await
    }

    async fn freeze_on_host(
        &self,
        request: &demo::GatewayFreeze,
        host: FrozenCheckpointHost<'_>,
    ) -> Result<FrozenCheckpoint, MissionError> {
        let (mut native, hello) = GatewayClient::connect(host.credentials)
            .await
            .map_err(|_| MissionError::InvalidStoredState)?;
        if native.boot_id() != host.transport_boot_id.as_bytes()
            || !hello.initialized
            || hello.configuration_sha256 != self.binding.configuration_sha256
        {
            return Err(MissionError::InvalidStoredState);
        }
        let reply = native
            .request(Payload::Freeze(request.clone()))
            .await
            .map_err(|_| MissionError::InvalidStoredState)?;
        FrozenCheckpoint::from_reply(&self.binding, request, &reply)
    }

    async fn recheck_seal(
        &self,
        owner: &mut MissionStore<'_>,
        operator: &AuthenticatedActor,
        checkpoint: Uuid,
        bytes: &[u8],
        host: FrozenCheckpointHost<'_>,
    ) -> Result<CheckpointSeal, MissionError> {
        let record = SealRecord::decode(bytes).map_err(|_| MissionError::InvalidStoredState)?;
        if record.encode_to_vec() != bytes
            || record.version != "engram.swarm-demo/canonical-native-seal.v1"
            || record.scope.as_ref() != Some(&self.binding.scope)
        {
            return Err(MissionError::InvalidStoredState);
        }
        let request = record.request.ok_or(MissionError::InvalidStoredState)?;
        if request.checkpoint_id != checkpoint.as_bytes()
            || request.expected_generation != self.actor.generation()
        {
            return Err(MissionError::StaleGeneration);
        }
        let native = record.native.ok_or(MissionError::InvalidStoredState)?;
        let watermark = MissionCheckpointWatermark {
            mission_id: self.checkpoint_mission(checkpoint)?,
            run_id: Uuid::from_slice(&self.binding.scope.run_id)
                .map_err(|_| MissionError::InvalidStoredState)?,
            coordinator_generation: request.expected_generation,
            mission_sequence: record.mission_sequence,
            sha256: record
                .canonical_sha256
                .try_into()
                .map_err(|_| MissionError::InvalidStoredState)?,
        };
        owner
            .checkpoint_watermark_for_native(
                operator,
                watermark.mission_id,
                self.binding.boot_id,
                &native.reports,
                Some(&watermark),
            )
            .await?;
        let frozen = self.freeze_on_host(&request, host).await?;
        if frozen.native() != &native {
            return Err(MissionError::StaleRevision);
        }
        owner
            .checkpoint_watermark_for_native(
                operator,
                watermark.mission_id,
                self.binding.boot_id,
                &native.reports,
                Some(&watermark),
            )
            .await?;
        Ok(CheckpointSeal {
            frozen,
            watermark,
            sha256: Sha256::digest(bytes).into(),
        })
    }
}

// Private storage version, not a released transport/Event schema. The bounded
// protobuf envelope contains no credentials or private native state payload.
#[derive(Clone, PartialEq, Message)]
struct SealRecord {
    #[prost(string, tag = "1")]
    version: String,
    #[prost(message, optional, tag = "2")]
    scope: Option<demo::Scope>,
    #[prost(message, optional, tag = "3")]
    request: Option<demo::GatewayFreeze>,
    #[prost(message, optional, tag = "4")]
    native: Option<demo::GatewayFrozenCut>,
    #[prost(uint64, tag = "5")]
    mission_sequence: u64,
    #[prost(bytes = "vec", tag = "6")]
    canonical_sha256: Vec<u8>,
}
