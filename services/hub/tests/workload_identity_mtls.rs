#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{sync_message, SyncHeartbeat, SyncMessage};
use engram_hub::append::{AppendEvents, AppendFuture, EventBatchSink, TrustedEventScope};
use engram_hub::grpc::events::GrpcAppendEvents;
use engram_hub::grpc::sync::{
    CompositeEngramMemoryService, ExactSyncMessage, RawSyncHandler, RawSyncHandlerFuture,
    RawSyncOutcome, RawSyncStreamContext, RawSyncStreamHandler,
};
use engram_hub::sync::workload_identity::AuthenticatedSyncHandler;
use engram_identity::{
    CertificateWorkloadAuthorizer, RobotWorkloadScope, WorkloadRegistration, WorkloadRevocations,
};
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    KeyUsagePurpose, SanType,
};
use time::{Duration as TimeDuration, OffsetDateTime};
use tokio::sync::{mpsc, oneshot};
use tokio_stream::wrappers::{ReceiverStream, TcpListenerStream};
use tonic::transport::{
    Certificate, Channel, ClientTlsConfig, Endpoint, Identity, Server, ServerTlsConfig,
};
use tonic::Code;
use uuid::Uuid;

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const OTHER_SITE_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000006";
const SPIFFE_ID: &str = "spiffe://engram.example/robot/fixture";

#[tokio::test]
async fn trusted_identity_and_rotated_leaf_both_reach_the_sync_handler() {
    let material = TlsMaterial::new();
    let scope = workload_scope(SITE_ID);
    let authorizer = authorizer(scope, WorkloadRevocations::default());
    let (endpoint, stop, server, opens) = start_server(&material, authorizer, scope).await;

    assert_eq!(
        attempt(&endpoint, &material.ca_pem, Some(&material.client)).await,
        Attempt::Success
    );
    let rotated = material.issue_client(SPIFFE_ID, Validity::Current);
    assert_ne!(material.client.cert_pem, rotated.cert_pem);
    assert_eq!(
        attempt(&endpoint, &material.ca_pem, Some(&rotated)).await,
        Attempt::Success
    );
    assert_eq!(opens.load(Ordering::SeqCst), 2);

    stop.send(()).unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn unknown_revoked_and_wrong_site_identities_cannot_sync() {
    let material = TlsMaterial::new();
    let scope = workload_scope(SITE_ID);
    let unknown = material.issue_client(
        "spiffe://engram.example/robot/not-registered",
        Validity::Current,
    );
    let (endpoint, stop, server, opens) = start_server(
        &material,
        authorizer(scope, WorkloadRevocations::default()),
        scope,
    )
    .await;
    assert_eq!(
        attempt(&endpoint, &material.ca_pem, Some(&unknown)).await,
        Attempt::Rpc(Code::PermissionDenied)
    );
    assert_eq!(opens.load(Ordering::SeqCst), 0);
    stop.send(()).unwrap();
    server.await.unwrap();

    let revoked = WorkloadRevocations::default().revoke_spiffe_id(SPIFFE_ID);
    let (endpoint, stop, server, opens) =
        start_server(&material, authorizer(scope, revoked), scope).await;
    assert_eq!(
        attempt(&endpoint, &material.ca_pem, Some(&material.client)).await,
        Attempt::Rpc(Code::PermissionDenied)
    );
    assert_eq!(opens.load(Ordering::SeqCst), 0);
    stop.send(()).unwrap();
    server.await.unwrap();

    let (endpoint, stop, server, opens) = start_server(
        &material,
        authorizer(scope, WorkloadRevocations::default()),
        workload_scope(OTHER_SITE_ID),
    )
    .await;
    assert_eq!(
        attempt(&endpoint, &material.ca_pem, Some(&material.client)).await,
        Attempt::Rpc(Code::PermissionDenied)
    );
    assert_eq!(opens.load(Ordering::SeqCst), 0);
    stop.send(()).unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn mtls_rejects_missing_or_expired_client_certificate() {
    let material = TlsMaterial::new();
    let scope = workload_scope(SITE_ID);
    let (endpoint, stop, server, opens) = start_server(
        &material,
        authorizer(scope, WorkloadRevocations::default()),
        scope,
    )
    .await;

    assert_eq!(
        attempt(&endpoint, &material.ca_pem, None).await,
        Attempt::TransportRejected
    );
    let expired = material.issue_client(SPIFFE_ID, Validity::Expired);
    assert_eq!(
        attempt(&endpoint, &material.ca_pem, Some(&expired)).await,
        Attempt::TransportRejected
    );
    assert_eq!(opens.load(Ordering::SeqCst), 0);

    stop.send(()).unwrap();
    server.await.unwrap();
}

#[derive(Clone)]
struct EchoHandler {
    opens: Arc<AtomicUsize>,
}

struct EchoStream;

impl RawSyncHandler for EchoHandler {
    type StreamHandler = EchoStream;

    fn open_stream(&self, _context: RawSyncStreamContext) -> Self::StreamHandler {
        self.opens.fetch_add(1, Ordering::SeqCst);
        EchoStream
    }
}

impl RawSyncStreamHandler for EchoStream {
    fn handle(&mut self, _message: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        Box::pin(std::future::ready(Ok(RawSyncOutcome::Close(Some(
            SyncMessage::default(),
        )))))
    }
}

#[derive(Clone, Copy)]
struct UnusedSink;

impl EventBatchSink for UnusedSink {
    fn append<'a>(
        &'a self,
        _scope: &'a TrustedEventScope,
        _robot_boot_id: Uuid,
        _event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a> {
        Box::pin(async { Err(engram_hub::append::AppendError::SinkUnavailable) })
    }
}

async fn start_server(
    material: &TlsMaterial,
    authorizer: CertificateWorkloadAuthorizer,
    expected_scope: RobotWorkloadScope,
) -> (
    String,
    oneshot::Sender<()>,
    tokio::task::JoinHandle<()>,
    Arc<AtomicUsize>,
) {
    let fallback = GrpcAppendEvents::new(
        Arc::new(AppendEvents::new(UnusedSink)),
        TrustedEventScope::new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(ACTOR_ID),
            uuid(ROBOT_ID),
            "fixture",
        )
        .unwrap(),
    )
    .into_server();
    let opens = Arc::new(AtomicUsize::new(0));
    let authenticated = AuthenticatedSyncHandler::new(
        EchoHandler {
            opens: Arc::clone(&opens),
        },
        authorizer,
        expected_scope,
    );
    let service = CompositeEngramMemoryService::new(fallback, authenticated);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    let tls = ServerTlsConfig::new()
        .identity(Identity::from_pem(
            &material.server.cert_pem,
            &material.server.key_pem,
        ))
        .client_ca_root(Certificate::from_pem(&material.ca_pem));
    let (stop_tx, stop_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        Server::builder()
            .tls_config(tls)
            .unwrap()
            .add_service(service)
            .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                let _ = stop_rx.await;
            })
            .await
            .unwrap();
    });
    (format!("https://{address}"), stop_tx, server, opens)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Attempt {
    Success,
    Rpc(Code),
    TransportRejected,
}

async fn attempt(endpoint: &str, ca_pem: &str, identity: Option<&IssuedIdentity>) -> Attempt {
    let mut tls = ClientTlsConfig::new()
        .ca_certificate(Certificate::from_pem(ca_pem))
        .domain_name("localhost");
    if let Some(identity) = identity {
        tls = tls.identity(Identity::from_pem(&identity.cert_pem, &identity.key_pem));
    }
    let Ok(channel) = Endpoint::from_shared(endpoint.to_owned())
        .unwrap()
        .tls_config(tls)
        .unwrap()
        .connect()
        .await
    else {
        return Attempt::TransportRejected;
    };
    attempt_stream(channel).await
}

async fn attempt_stream(channel: Channel) -> Attempt {
    let mut client = EngramMemoryServiceClient::new(channel);
    let (sender, receiver) = mpsc::channel(1);
    let body = SyncHeartbeat::default();
    sender
        .send(SyncMessage {
            body: Some(sync_message::Body::Heartbeat(body)),
            ..SyncMessage::default()
        })
        .await
        .unwrap();
    drop(sender);
    let response = match client.synchronize(ReceiverStream::new(receiver)).await {
        Ok(response) => response,
        Err(status) if status.code() == Code::Unknown => return Attempt::TransportRejected,
        Err(status) => return Attempt::Rpc(status.code()),
    };
    match response.into_inner().message().await {
        Ok(Some(_) | None) => Attempt::Success,
        Err(status) if status.code() == Code::Unknown => Attempt::TransportRejected,
        Err(status) => Attempt::Rpc(status.code()),
    }
}

fn authorizer(
    scope: RobotWorkloadScope,
    revocations: WorkloadRevocations,
) -> CertificateWorkloadAuthorizer {
    CertificateWorkloadAuthorizer::try_new(
        Duration::from_mins(5),
        vec![WorkloadRegistration::try_new(SPIFFE_ID, scope).unwrap()],
        revocations,
    )
    .unwrap()
}

fn workload_scope(site: &str) -> RobotWorkloadScope {
    RobotWorkloadScope::try_new(
        uuid(TENANT_ID).into_bytes(),
        uuid(site).into_bytes(),
        uuid(ROBOT_ID).into_bytes(),
    )
    .unwrap()
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

struct TlsMaterial {
    ca: CertifiedIssuer<'static, KeyPair>,
    ca_pem: String,
    server: IssuedIdentity,
    client: IssuedIdentity,
}

impl TlsMaterial {
    fn new() -> Self {
        let now = OffsetDateTime::now_utc();
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![
            KeyUsagePurpose::DigitalSignature,
            KeyUsagePurpose::KeyCertSign,
            KeyUsagePurpose::CrlSign,
        ];
        params.not_before = now - TimeDuration::days(1);
        params.not_after = now + TimeDuration::days(365);
        let ca = CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap();
        let ca_pem = ca.pem();
        let server = issue_server(&ca);
        let client = issue_client(&ca, SPIFFE_ID, Validity::Current);
        Self {
            ca,
            ca_pem,
            server,
            client,
        }
    }

    fn issue_client(&self, spiffe_id: &str, validity: Validity) -> IssuedIdentity {
        issue_client(&self.ca, spiffe_id, validity)
    }
}

struct IssuedIdentity {
    cert_pem: String,
    key_pem: String,
}

#[derive(Clone, Copy)]
enum Validity {
    Current,
    Expired,
}

fn issue_server(ca: &CertifiedIssuer<'_, KeyPair>) -> IssuedIdentity {
    let now = OffsetDateTime::now_utc();
    let mut params = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
    params.not_before = now - TimeDuration::minutes(1);
    params.not_after = now + TimeDuration::minutes(2);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    issue(&params, ca)
}

fn issue_client(
    ca: &CertifiedIssuer<'_, KeyPair>,
    spiffe_id: &str,
    validity: Validity,
) -> IssuedIdentity {
    let now = OffsetDateTime::now_utc();
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::ExplicitNoCa;
    params.subject_alt_names = vec![SanType::URI(spiffe_id.try_into().unwrap())];
    (params.not_before, params.not_after) = match validity {
        Validity::Current => (
            now - TimeDuration::minutes(1),
            now + TimeDuration::minutes(2),
        ),
        Validity::Expired => (
            now - TimeDuration::minutes(5),
            now - TimeDuration::minutes(2),
        ),
    };
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![
        ExtendedKeyUsagePurpose::ServerAuth,
        ExtendedKeyUsagePurpose::ClientAuth,
    ];
    issue(&params, ca)
}

fn issue(params: &CertificateParams, ca: &CertifiedIssuer<'_, KeyPair>) -> IssuedIdentity {
    let key = KeyPair::generate().unwrap();
    let certificate = params.signed_by(&key, ca).unwrap();
    IssuedIdentity {
        cert_pem: certificate.pem(),
        key_pem: key.serialize_pem(),
    }
}
