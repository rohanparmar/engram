//! Private authenticated connection to the one native simulation host.

#[path = "gateway_encoding.rs"]
mod encoding;

use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use engram_core::demo::{self, gateway_frame::Payload, gateway_reply::Result as Reply};
use engram_hub::mission::GatewaySession;
use engram_mission::MissionError;
use prost::Message;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use uuid::Uuid;

use super::mission::{GatewayClockFuture, GatewayClockSample, GatewayClockSource};

const VERSION: &str = "engram.swarm-demo/gateway.v1";
const DOMAIN: &[u8] = b"engram.swarm-demo/gateway.v1\0";
const MAX_FRAME: usize = 1_048_576;
const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Trusted launcher-only credentials. Never serialize these into model context.
pub struct GatewayCredentials {
    pub socket_path: PathBuf,
    pub credential_name: String,
    pub secret: [u8; 32],
    pub peer_uid: u32,
}

/// Exact initialized host identity frozen by trusted local setup.
pub struct GatewayBinding {
    pub boot_id: Uuid,
    pub scope: demo::Scope,
    pub run_epoch: u64,
    pub configuration_sha256: [u8; 32],
    pub dt_numerator: u32,
    pub dt_denominator: u32,
}

/// Fresh native status for HTTP admission, with launcher-frozen identity.
/// Each sample owns its connection so timeout/cancellation cannot leave a
/// half-read reply available to a later request.
pub struct NativeGatewayClockSource {
    credentials: GatewayCredentials,
    binding: GatewayBinding,
    robot_id: Uuid,
}

impl NativeGatewayClockSource {
    #[must_use]
    pub fn new(credentials: GatewayCredentials, binding: GatewayBinding, robot_id: Uuid) -> Self {
        Self {
            credentials,
            binding,
            robot_id,
        }
    }
}

impl GatewayClockSource for NativeGatewayClockSource {
    fn sample(&self) -> GatewayClockFuture<'_> {
        Box::pin(async {
            // Age includes the handshake and observation, never just receipt.
            let sampled_at = Instant::now();
            let (mut client, _) = GatewayClient::connect(&self.credentials)
                .await
                .map_err(|_| MissionError::InvalidStoredState)?;
            let session = client
                .sample_session(&self.binding, self.robot_id)
                .await
                .map_err(|_| MissionError::InvalidStoredState)?;
            Ok(GatewayClockSample {
                session,
                sampled_at,
            })
        })
    }
}

/// Stable sanitized transport failure, with no peer bytes or credential material.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GatewayError {
    Unavailable,
    InvalidArgument,
    Authentication,
    InvalidReply,
    ScopeDenied,
    Timeout,
}

/// One ordered authenticated connection. A transport failure poisons this
/// instance; recovery requires a fresh handshake and current authority checks.
pub struct GatewayClient {
    stream: UnixStream,
    name: String,
    key: hmac::Key,
    sequence: u64,
    boot_id: Vec<u8>,
    nonce: Vec<u8>,
    monotonic_ns: u64,
    failed: bool,
}

impl GatewayClient {
    /// Connect to an operator-provisioned socket and authenticate both peer and
    /// original Hello reply. Hello alone does not establish safe dispatch.
    ///
    /// # Errors
    /// Rejects invalid socket ownership/mode, peer, authentication or response.
    pub async fn connect(
        credentials: &GatewayCredentials,
    ) -> Result<(Self, demo::GatewayHelloReply), GatewayError> {
        if !credentials.socket_path.is_absolute()
            || credentials.credential_name.is_empty()
            || credentials.credential_name.len() > 128
            || !credentials.credential_name.as_bytes()[0].is_ascii_alphanumeric()
            || !credentials
                .credential_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
        {
            return Err(GatewayError::InvalidArgument);
        }
        let metadata = std::fs::symlink_metadata(&credentials.socket_path)
            .map_err(|_| GatewayError::Unavailable)?;
        if !metadata.file_type().is_socket()
            || metadata.uid() != credentials.peer_uid
            || metadata.mode() & 0o777 != 0o600
        {
            return Err(GatewayError::Authentication);
        }
        let stream =
            tokio::time::timeout(IO_TIMEOUT, UnixStream::connect(&credentials.socket_path))
                .await
                .map_err(|_| GatewayError::Timeout)?
                .map_err(|_| GatewayError::Unavailable)?;
        if stream
            .peer_cred()
            .map_err(|_| GatewayError::Authentication)?
            .uid()
            != credentials.peer_uid
        {
            return Err(GatewayError::Authentication);
        }
        let mut client = Self {
            stream,
            name: credentials.credential_name.clone(),
            key: hmac::Key::new(hmac::HMAC_SHA256, &credentials.secret),
            sequence: 0,
            boot_id: Vec::new(),
            nonce: Vec::new(),
            monotonic_ns: 0,
            failed: false,
        };
        let mut challenge = [0_u8; 32];
        SystemRandom::new()
            .fill(&mut challenge)
            .map_err(|_| GatewayError::Unavailable)?;
        let reply = client
            .exchange(Payload::Hello(demo::GatewayHello {
                client_nonce: challenge.to_vec(),
            }))
            .await?;
        let Some(Reply::Hello(hello)) = reply.result else {
            return Err(GatewayError::InvalidReply);
        };
        if hello.client_nonce != challenge
            || hello.adapter_id != "engram-sim/mujoco-swarm-v1"
            || (hello.initialized && hello.configuration_sha256.len() != 32)
            || (!hello.initialized && !hello.configuration_sha256.is_empty())
            || reply.status.is_some()
        {
            return Err(GatewayError::InvalidReply);
        }
        Ok((client, hello))
    }

    #[must_use]
    pub fn boot_id(&self) -> &[u8] {
        &self.boot_id
    }

    /// Submit one already-authorized native operation. This transport creates
    /// no grants, Decisions, verified Outcomes or permission to execute.
    ///
    /// # Errors
    /// Refuses handshake reuse and closes the logical session on any transport
    /// or authentication failure. A typed gateway error remains a reply.
    pub async fn request(&mut self, payload: Payload) -> Result<demo::GatewayReply, GatewayError> {
        if matches!(payload, Payload::Hello(_) | Payload::Reply(_)) {
            return Err(GatewayError::InvalidArgument);
        }
        self.exchange(payload).await
    }

    /// Obtain a fresh authenticated native cut for current owner authorization.
    /// The complete initialized identity is compared before constructing it.
    ///
    /// # Errors
    /// Missing/unrestored status, wrong identity, unavailable observation or
    /// inconsistent native time refuses. A real dispatch fault is retained.
    pub async fn sample_session(
        &mut self,
        binding: &GatewayBinding,
        robot_id: Uuid,
    ) -> Result<GatewaySession, GatewayError> {
        self.sample_observations(binding, robot_id)
            .await
            .map(|(session, _)| session)
    }

    /// Read an authenticated native clock cut without creating sensor samples.
    /// The original execution is only reconciled; no dispatch authority is added.
    pub(crate) async fn report_tick(
        &mut self,
        binding: &GatewayBinding,
        execution: Uuid,
    ) -> Result<u64, GatewayError> {
        if self.boot_id != binding.boot_id.as_bytes() {
            return Err(GatewayError::ScopeDenied);
        }
        let reply = self
            .request(Payload::Reconcile(demo::GatewayReconcile {
                execution_ids: vec![execution.as_bytes().to_vec()],
            }))
            .await?;
        let Some(Reply::Reports(reports)) = reply.result else {
            return Err(GatewayError::Unavailable);
        };
        let status = reply.status.ok_or(GatewayError::Unavailable)?;
        let time = status.time.ok_or(GatewayError::InvalidReply)?;
        if reports
            .reports
            .iter()
            .any(|r| r.execution_id != execution.as_bytes())
            || time.run_id != binding.scope.run_id
            || time.epoch != binding.run_epoch
            || time.dt_numerator != binding.dt_numerator
            || time.dt_denominator != binding.dt_denominator
            || status.configuration_sha256 != binding.configuration_sha256
        {
            return Err(GatewayError::ScopeDenied);
        }
        Ok(time.tick)
    }

    /// Return the current native session and public samples from one Observe
    /// reply, preserving their original sensor, evidence and clock fields.
    /// Delivery grants no source admission or verified Outcome.
    ///
    /// # Errors
    /// Applies the same initialized identity, status and observation checks as
    /// `sample_session`. A real dispatch fault is retained in the session.
    pub async fn sample_observations(
        &mut self,
        binding: &GatewayBinding,
        robot_id: Uuid,
    ) -> Result<(GatewaySession, Vec<demo::RobotObservation>), GatewayError> {
        if self.boot_id != binding.boot_id.as_bytes()
            || binding.run_epoch == 0
            || binding.dt_numerator == 0
            || binding.dt_denominator == 0
            || robot_id.get_version_num() != 7
            || robot_id.get_variant() != uuid::Variant::RFC4122
        {
            return Err(GatewayError::ScopeDenied);
        }
        let reply = self
            .request(Payload::Observe(demo::GatewayObserve {
                robot_ids: vec![robot_id.as_bytes().to_vec()],
            }))
            .await?;
        let Some(Reply::Observations(observations)) = reply.result else {
            return Err(GatewayError::Unavailable);
        };
        let status = reply.status.as_ref().ok_or(GatewayError::Unavailable)?;
        let time = status.time.as_ref().ok_or(GatewayError::InvalidReply)?;
        if time.run_id != binding.scope.run_id
            || time.epoch != binding.run_epoch
            || time.dt_numerator != binding.dt_numerator
            || time.dt_denominator != binding.dt_denominator
            || status.configuration_sha256 != binding.configuration_sha256
            || observations.observations.is_empty()
            || observations.observations.len() > 64
            || observations.observations.iter().any(|observation| {
                observation.scope.as_ref() != Some(&binding.scope)
                    || observation.robot_id != robot_id.as_bytes()
                    || observation.sample_time.as_ref() != Some(time)
                    || observation.evidence_class != "SIMULATED"
            })
        {
            return Err(GatewayError::ScopeDenied);
        }
        let session = GatewaySession::from_authenticated_driver(
            binding.boot_id,
            time.epoch,
            reply.gateway_monotonic_ns,
            time.tick,
            status.dispatch_fault,
        )
        .map_err(|_| GatewayError::InvalidReply)?;
        Ok((session, observations.observations))
    }

    async fn exchange(&mut self, payload: Payload) -> Result<demo::GatewayReply, GatewayError> {
        if self.failed {
            return Err(GatewayError::Unavailable);
        }
        // A caller may cancel at any await after partial I/O. Keep the
        // connection poisoned unless the complete authenticated reply arrives.
        self.failed = true;
        // World construction may compile commissioned CAD; execution I/O stays bounded at five seconds.
        let deadline = if matches!(&payload, Payload::Initialize(_)) {
            Duration::from_secs(30)
        } else {
            IO_TIMEOUT
        };
        let result = match tokio::time::timeout(deadline, self.exchange_inner(payload)).await {
            Ok(result) => result,
            Err(_) => Err(GatewayError::Timeout),
        };
        if result.is_err() {
            let _ = self.stream.shutdown().await;
        } else {
            self.failed = false;
        }
        result
    }

    async fn exchange_inner(
        &mut self,
        payload: Payload,
    ) -> Result<demo::GatewayReply, GatewayError> {
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or(GatewayError::InvalidArgument)?;
        let mut frame = demo::GatewayFrame {
            schema_version: VERSION.into(),
            credential_name: self.name.clone(),
            sequence: self.sequence,
            request_id: Uuid::now_v7().as_bytes().to_vec(),
            gateway_boot_id: self.boot_id.clone(),
            session_nonce: self.nonce.clone(),
            authentication_tag: Vec::new(),
            payload: Some(payload),
        };
        let mut signed = DOMAIN.to_vec();
        signed.extend(frame.encode_to_vec());
        frame.authentication_tag = hmac::sign(&self.key, &signed).as_ref().to_vec();
        let encoded = frame.encode_to_vec();
        if encoded.is_empty() || encoded.len() > MAX_FRAME {
            return Err(GatewayError::InvalidArgument);
        }
        let length = u32::try_from(encoded.len()).map_err(|_| GatewayError::InvalidArgument)?;
        self.stream
            .write_all(&length.to_be_bytes())
            .await
            .map_err(|_| GatewayError::Unavailable)?;
        self.stream
            .write_all(&encoded)
            .await
            .map_err(|_| GatewayError::Unavailable)?;
        let size = self
            .stream
            .read_u32()
            .await
            .map_err(|_| GatewayError::Unavailable)? as usize;
        if size == 0 || size > MAX_FRAME {
            return Err(GatewayError::InvalidReply);
        }
        let mut response = vec![0_u8; size];
        self.stream
            .read_exact(&mut response)
            .await
            .map_err(|_| GatewayError::Unavailable)?;
        let mut decoded = demo::GatewayFrame::decode(response.as_slice())
            .map_err(|_| GatewayError::InvalidReply)?;
        if encoding::canonical(&decoded) != response {
            return Err(GatewayError::InvalidReply);
        }
        let tag = std::mem::take(&mut decoded.authentication_tag);
        let mut authenticated = DOMAIN.to_vec();
        authenticated.extend(encoding::canonical(&decoded));
        hmac::verify(&self.key, &authenticated, &tag).map_err(|_| GatewayError::Authentication)?;
        let boot =
            Uuid::from_slice(&decoded.gateway_boot_id).map_err(|_| GatewayError::InvalidReply)?;
        if decoded.schema_version != VERSION
            || decoded.credential_name != self.name
            || decoded.sequence != self.sequence
            || decoded.request_id != frame.request_id
            || boot.get_version_num() != 7
            || boot.get_variant() != uuid::Variant::RFC4122
            || decoded.session_nonce.len() != 32
            || (!self.boot_id.is_empty() && decoded.gateway_boot_id != self.boot_id)
            || (!self.nonce.is_empty() && decoded.session_nonce != self.nonce)
        {
            return Err(GatewayError::InvalidReply);
        }
        let Some(Payload::Reply(reply)) = decoded.payload else {
            return Err(GatewayError::InvalidReply);
        };
        if reply.result.is_none() || reply.gateway_monotonic_ns <= self.monotonic_ns {
            return Err(GatewayError::InvalidReply);
        }
        self.boot_id = decoded.gateway_boot_id;
        self.nonce = decoded.session_nonce;
        self.monotonic_ns = reply.gateway_monotonic_ns;
        Ok(reply)
    }
}

#[cfg(test)]
mod deadline_tests {
    use super::*;

    // Exercise framed, authenticated replies over a real socket. Only the
    // commissioning operation may exceed ordinary request I/O time.
    #[tokio::test]
    async fn initialization_deadline_does_not_extend_execution_io() {
        fn delayed_client() -> (GatewayClient, tokio::task::JoinHandle<()>) {
            let (stream, mut peer) = UnixStream::pair().unwrap();
            let key = hmac::Key::new(hmac::HMAC_SHA256, &[71; 32]);
            let server = tokio::spawn(async move {
                let size = peer.read_u32().await.unwrap() as usize;
                let mut bytes = vec![0; size];
                peer.read_exact(&mut bytes).await.unwrap();
                let mut frame = demo::GatewayFrame::decode(bytes.as_slice()).unwrap();
                tokio::time::sleep(Duration::from_millis(5_200)).await;
                frame.gateway_boot_id = Uuid::now_v7().as_bytes().to_vec();
                frame.session_nonce = vec![72; 32];
                frame.payload = Some(Payload::Reply(demo::GatewayReply {
                    gateway_monotonic_ns: 1,
                    result: Some(Reply::Ready(demo::GatewayReady {
                        configuration_sha256: vec![73; 32],
                    })),
                    status: None,
                }));
                frame.authentication_tag.clear();
                let mut signed = DOMAIN.to_vec();
                signed.extend(frame.encode_to_vec());
                frame.authentication_tag = hmac::sign(&key, &signed).as_ref().to_vec();
                let response = frame.encode_to_vec();
                if peer
                    .write_u32(u32::try_from(response.len()).unwrap())
                    .await
                    .is_ok()
                {
                    let _ = peer.write_all(&response).await;
                }
            });
            (
                GatewayClient {
                    stream,
                    name: "operator".into(),
                    key: hmac::Key::new(hmac::HMAC_SHA256, &[71; 32]),
                    sequence: 0,
                    boot_id: vec![],
                    nonce: vec![],
                    monotonic_ns: 0,
                    failed: false,
                },
                server,
            )
        }
        let (mut initialization, initialization_server) = delayed_client();
        let (mut execution, execution_server) = delayed_client();
        let (startup, ordinary) = tokio::join!(
            initialization.request(Payload::Initialize(demo::GatewayInitialize::default())),
            execution.request(Payload::Observe(demo::GatewayObserve::default())),
        );
        assert!(
            startup.is_ok(),
            "authenticated initialization reply after five seconds"
        );
        assert!(matches!(ordinary, Err(GatewayError::Timeout)));
        assert!(matches!(
            execution
                .request(Payload::Observe(demo::GatewayObserve::default()))
                .await,
            Err(GatewayError::Unavailable)
        ));
        initialization_server.await.unwrap();
        execution_server.await.unwrap();
    }
}
