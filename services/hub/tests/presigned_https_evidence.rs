#![forbid(unsafe_code)]

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engram_evidence::{ContentSha256, S3CompatibleLocator, StableLocator};
use engram_hub::evidence::{
    EvidenceCatalogError, ExpectedMcapObject, McapIndexSource, PresignedGetSource,
    PresignedReadCapability, ReadCapability,
};
use engram_mcap_adapter::IndexLimits;
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    KeyUsagePurpose,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{RootCertStore, ServerConfig};
use sha2::{Digest, Sha256};
use time::{Duration as TimeDuration, OffsetDateTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;

#[tokio::test]
async fn presigned_https_get_streams_and_verifies_an_exact_mcap_object() {
    let body = fixture_bytes();
    let server = HttpsFixture::start(ResponseSpec::ok(body.clone())).await;
    let source = source_trusting(&server, Duration::from_secs(2));
    let (locator, capability) = request_for(&server, "synthetic-two-channel.mcap");

    let raw = source
        .index(
            &locator,
            &ReadCapability::Presigned(capability),
            ExpectedMcapObject::new(digest(&body), Some(body.len() as u64)),
        )
        .await
        .unwrap();

    assert_eq!(raw.file_bytes, body.len() as u64);
    assert_eq!(raw.channels.len(), 2);
    assert_eq!(raw.messages.len(), 4);
    let observation = server.finish().await;
    assert_eq!(observation.requests, 1);
    assert!(observation.request.contains(
        "GET /robot-evidence/synthetic-two-channel.mcap?signature=sentinel-secret HTTP/1.1\r\n"
    ));
    assert!(observation
        .request
        .to_ascii_lowercase()
        .contains("accept-encoding: identity\r\n"));
}

#[tokio::test]
async fn presigned_https_get_rejects_changed_content_and_path_escape_before_publication() {
    let body = fixture_bytes();
    let changed_server = HttpsFixture::start(ResponseSpec::ok(body.clone())).await;
    let source = source_trusting(&changed_server, Duration::from_secs(2));
    let (locator, capability) = request_for(&changed_server, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(ContentSha256::from_bytes([0x44; 32]), None),
            )
            .await,
        Err(EvidenceCatalogError::ContentChanged)
    );
    assert_eq!(changed_server.finish().await.requests, 1);

    let path_server = HttpsFixture::start(ResponseSpec::ok(body.clone())).await;
    let source = source_trusting(&path_server, Duration::from_secs(2));
    let (locator, _) = request_for(&path_server, "synthetic-two-channel.mcap");
    let escaped = PresignedReadCapability::new(
        &format!(
            "{}/robot-evidence/different.mcap?signature=sentinel-secret",
            path_server.endpoint
        ),
        1_900_000_000,
    )
    .unwrap();
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(escaped),
                ExpectedMcapObject::new(digest(&body), Some(body.len() as u64)),
            )
            .await,
        Err(EvidenceCatalogError::InvalidCapability)
    );
    assert_eq!(path_server.finish().await.requests, 0);
}

#[tokio::test]
async fn presigned_https_get_does_not_follow_redirects_or_trust_unknown_cas() {
    let redirect_server = HttpsFixture::start(ResponseSpec::redirect()).await;
    let source = source_trusting(&redirect_server, Duration::from_secs(2));
    let (locator, capability) = request_for(&redirect_server, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(ContentSha256::from_bytes([0x11; 32]), None),
            )
            .await,
        Err(EvidenceCatalogError::InvalidSource)
    );
    assert_eq!(redirect_server.finish().await.requests, 1);

    let untrusted_server = HttpsFixture::start(ResponseSpec::ok(fixture_bytes())).await;
    let unrelated_ca = HttpsFixture::start(ResponseSpec::ok(fixture_bytes())).await;
    let source = source_trusting(&unrelated_ca, Duration::from_secs(2));
    let (locator, capability) = request_for(&untrusted_server, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(digest(&fixture_bytes()), None),
            )
            .await,
        Err(EvidenceCatalogError::StorageUnavailable)
    );
    assert_eq!(untrusted_server.finish().await.requests, 0);
    assert_eq!(unrelated_ca.finish().await.requests, 0);

    let empty_roots = RootCertStore::empty();
    assert!(matches!(
        PresignedGetSource::new(empty_roots, fixture_limits(), Duration::from_secs(2)),
        Err(EvidenceCatalogError::InvalidSource)
    ));
}

#[tokio::test]
async fn presigned_https_get_applies_one_deadline_to_the_response() {
    let body = fixture_bytes();
    let server = HttpsFixture::start(ResponseSpec {
        status: "200 OK",
        headers: Vec::new(),
        body: body.clone(),
        content_length: ContentLength::Automatic,
        header_delay: Duration::from_millis(250),
        body_delay: Duration::ZERO,
    })
    .await;
    let source = source_trusting(&server, Duration::from_millis(30));
    let (locator, capability) = request_for(&server, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(digest(&body), Some(body.len() as u64)),
            )
            .await,
        Err(EvidenceCatalogError::StorageUnavailable)
    );
    assert_eq!(server.finish().await.requests, 1);
}

#[tokio::test]
async fn presigned_https_get_rejects_partial_encoded_and_size_conflicting_responses() {
    let body = fixture_bytes();
    for (response, expected_error) in [
        (
            ResponseSpec::status("206 Partial Content"),
            EvidenceCatalogError::InvalidSource,
        ),
        (
            ResponseSpec::status("416 Range Not Satisfiable"),
            EvidenceCatalogError::InvalidSource,
        ),
        (
            ResponseSpec {
                status: "200 OK",
                headers: vec!["Content-Encoding: gzip"],
                body: body.clone(),
                content_length: ContentLength::Automatic,
                header_delay: Duration::ZERO,
                body_delay: Duration::ZERO,
            },
            EvidenceCatalogError::InvalidSource,
        ),
        (
            ResponseSpec {
                status: "200 OK",
                headers: Vec::new(),
                body: body.clone(),
                content_length: ContentLength::Exact(1),
                header_delay: Duration::ZERO,
                body_delay: Duration::ZERO,
            },
            EvidenceCatalogError::ContentChanged,
        ),
    ] {
        let server = HttpsFixture::start(response).await;
        let source = source_trusting(&server, Duration::from_secs(2));
        let (locator, capability) = request_for(&server, "synthetic-two-channel.mcap");
        assert_eq!(
            source
                .index(
                    &locator,
                    &ReadCapability::Presigned(capability),
                    ExpectedMcapObject::new(digest(&body), Some(body.len() as u64)),
                )
                .await,
            Err(expected_error)
        );
        assert_eq!(server.finish().await.requests, 1);
    }
}

#[tokio::test]
async fn presigned_https_get_bounds_missing_truncated_and_long_bodies() {
    let body = fixture_bytes();

    let missing_length = HttpsFixture::start(ResponseSpec {
        status: "200 OK",
        headers: Vec::new(),
        body: body.clone(),
        content_length: ContentLength::Omit,
        header_delay: Duration::ZERO,
        body_delay: Duration::ZERO,
    })
    .await;
    let source = source_trusting(&missing_length, Duration::from_secs(2));
    let (locator, capability) = request_for(&missing_length, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(digest(&body), Some(body.len() as u64)),
            )
            .await
            .unwrap()
            .file_bytes,
        body.len() as u64
    );
    assert_eq!(missing_length.finish().await.requests, 1);

    let oversized = HttpsFixture::start(ResponseSpec {
        status: "200 OK",
        headers: Vec::new(),
        body: body.clone(),
        content_length: ContentLength::Omit,
        header_delay: Duration::ZERO,
        body_delay: Duration::ZERO,
    })
    .await;
    let mut small_limits = fixture_limits();
    small_limits.max_file_bytes = 128;
    let source =
        source_trusting_all_with_limits([&oversized], Duration::from_secs(2), small_limits);
    let (locator, capability) = request_for(&oversized, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(digest(&body), None),
            )
            .await,
        Err(EvidenceCatalogError::LimitExceeded)
    );
    assert_eq!(oversized.finish().await.requests, 1);

    let truncated_bytes = body[..body.len() / 2].to_vec();
    let truncated = HttpsFixture::start(ResponseSpec {
        status: "200 OK",
        headers: Vec::new(),
        body: truncated_bytes,
        content_length: ContentLength::Exact(body.len() as u64),
        header_delay: Duration::ZERO,
        body_delay: Duration::ZERO,
    })
    .await;
    let source = source_trusting(&truncated, Duration::from_secs(2));
    let (locator, capability) = request_for(&truncated, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(digest(&body), Some(body.len() as u64)),
            )
            .await,
        Err(EvidenceCatalogError::StorageUnavailable)
    );
    assert_eq!(truncated.finish().await.requests, 1);

    let long = HttpsFixture::start(ResponseSpec {
        status: "200 OK",
        headers: Vec::new(),
        body: body.clone(),
        content_length: ContentLength::Omit,
        header_delay: Duration::ZERO,
        body_delay: Duration::ZERO,
    })
    .await;
    let source = source_trusting(&long, Duration::from_secs(2));
    let (locator, capability) = request_for(&long, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(digest(&body), Some(body.len() as u64 - 1)),
            )
            .await,
        Err(EvidenceCatalogError::ContentChanged)
    );
    assert_eq!(long.finish().await.requests, 1);
}

#[tokio::test]
async fn presigned_https_get_applies_the_same_deadline_to_a_stalled_body() {
    let body = fixture_bytes();
    let server = HttpsFixture::start(ResponseSpec {
        status: "200 OK",
        headers: Vec::new(),
        body: body.clone(),
        content_length: ContentLength::Automatic,
        header_delay: Duration::ZERO,
        body_delay: Duration::from_millis(250),
    })
    .await;
    let source = source_trusting(&server, Duration::from_millis(30));
    let (locator, capability) = request_for(&server, "synthetic-two-channel.mcap");
    assert_eq!(
        source
            .index(
                &locator,
                &ReadCapability::Presigned(capability),
                ExpectedMcapObject::new(digest(&body), Some(body.len() as u64)),
            )
            .await,
        Err(EvidenceCatalogError::StorageUnavailable)
    );
    assert_eq!(server.finish().await.requests, 1);
}

#[tokio::test]
async fn cloned_sources_admit_only_one_whole_object_read_at_a_time() {
    let body = fixture_bytes();
    let first_server = HttpsFixture::start(ResponseSpec {
        status: "200 OK",
        headers: Vec::new(),
        body: body.clone(),
        content_length: ContentLength::Automatic,
        header_delay: Duration::from_millis(150),
        body_delay: Duration::ZERO,
    })
    .await;
    let second_server = HttpsFixture::start(ResponseSpec::ok(body.clone())).await;
    let source = source_trusting_all([&first_server, &second_server], Duration::from_secs(2));

    let (first_locator, first_capability) =
        request_for(&first_server, "synthetic-two-channel.mcap");
    let first_expected = ExpectedMcapObject::new(digest(&body), Some(body.len() as u64));
    let first_source = source.clone();
    let first = tokio::spawn(async move {
        first_source
            .index(
                &first_locator,
                &ReadCapability::Presigned(first_capability),
                first_expected,
            )
            .await
    });
    timeout(Duration::from_secs(1), async {
        while first_server.requests() == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();

    let (second_locator, second_capability) =
        request_for(&second_server, "synthetic-two-channel.mcap");
    let second_expected = ExpectedMcapObject::new(digest(&body), Some(body.len() as u64));
    let second = tokio::spawn(async move {
        source
            .index(
                &second_locator,
                &ReadCapability::Presigned(second_capability),
                second_expected,
            )
            .await
    });
    tokio::time::sleep(Duration::from_millis(40)).await;
    assert_eq!(second_server.requests(), 0);

    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
    assert_eq!(first_server.finish().await.requests, 1);
    assert_eq!(second_server.finish().await.requests, 1);
}

fn source_trusting(server: &HttpsFixture, deadline: Duration) -> PresignedGetSource {
    source_trusting_all([server], deadline)
}

fn source_trusting_all<'a>(
    servers: impl IntoIterator<Item = &'a HttpsFixture>,
    deadline: Duration,
) -> PresignedGetSource {
    source_trusting_all_with_limits(servers, deadline, fixture_limits())
}

fn source_trusting_all_with_limits<'a>(
    servers: impl IntoIterator<Item = &'a HttpsFixture>,
    deadline: Duration,
    limits: IndexLimits,
) -> PresignedGetSource {
    let mut roots = RootCertStore::empty();
    for server in servers {
        roots
            .add(CertificateDer::from(server.ca_der.clone()))
            .unwrap();
    }
    PresignedGetSource::new(roots, limits, deadline).unwrap()
}

fn request_for(
    server: &HttpsFixture,
    object_key: &str,
) -> (StableLocator, PresignedReadCapability) {
    let locator = StableLocator::S3Compatible(
        S3CompatibleLocator::new(&server.endpoint, "robot-evidence", object_key).unwrap(),
    );
    let capability = PresignedReadCapability::new(
        &format!(
            "{}/robot-evidence/{object_key}?signature=sentinel-secret",
            server.endpoint
        ),
        1_900_000_000,
    )
    .unwrap();
    (locator, capability)
}

fn fixture_bytes() -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../adapters/mcap/fixtures/synthetic-two-channel.mcap"),
    )
    .unwrap()
}

fn digest(bytes: &[u8]) -> ContentSha256 {
    ContentSha256::from_bytes(Sha256::digest(bytes).into())
}

fn fixture_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 1_048_576,
        max_record_bytes: 262_144,
        max_chunks: 16,
        max_decoded_chunk_bytes: 262_144,
        max_total_decoded_chunk_bytes: 1_048_576,
        max_schema_records: 16,
        max_schema_bytes: 262_144,
        max_channel_records: 16,
        max_message_records: 32,
        max_message_bytes: 262_144,
        max_metadata_records: 16,
        max_metadata_bytes: 262_144,
        max_string_bytes: 4_096,
        max_attachment_records: 0,
    }
}

struct HttpsFixture {
    endpoint: String,
    ca_der: Vec<u8>,
    observation: Arc<ObservationState>,
    task: JoinHandle<()>,
}

impl HttpsFixture {
    async fn start(response: ResponseSpec) -> Self {
        let (ca_der, server_config) = tls_material();
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let observation = Arc::new(ObservationState::default());
        let task_observation = observation.clone();
        let task = tokio::spawn(async move {
            let acceptor = TlsAcceptor::from(Arc::new(server_config));
            for _ in 0..2 {
                let accepted = timeout(Duration::from_millis(350), listener.accept()).await;
                let Ok(Ok((stream, _))) = accepted else {
                    break;
                };
                let Ok(mut stream) = acceptor.accept(stream).await else {
                    continue;
                };
                let mut request = Vec::new();
                loop {
                    let mut chunk = [0_u8; 1_024];
                    let read = stream.read(&mut chunk).await.unwrap();
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&chunk[..read]);
                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                    assert!(request.len() <= 16_384);
                }
                task_observation.requests.fetch_add(1, Ordering::SeqCst);
                *task_observation.request.lock().unwrap() = String::from_utf8(request).unwrap();
                tokio::time::sleep(response.header_delay).await;
                let mut wire =
                    format!("HTTP/1.1 {}\r\nConnection: close\r\n", response.status).into_bytes();
                match response.content_length {
                    ContentLength::Automatic => wire.extend_from_slice(
                        format!("Content-Length: {}\r\n", response.body.len()).as_bytes(),
                    ),
                    ContentLength::Exact(value) => {
                        wire.extend_from_slice(format!("Content-Length: {value}\r\n").as_bytes());
                    }
                    ContentLength::Omit => {}
                }
                for header in &response.headers {
                    wire.extend_from_slice(header.as_bytes());
                    wire.extend_from_slice(b"\r\n");
                }
                wire.extend_from_slice(b"\r\n");
                let _ = stream.write_all(&wire).await;
                tokio::time::sleep(response.body_delay).await;
                let _ = stream.write_all(&response.body).await;
                let _ = stream.shutdown().await;
            }
        });
        Self {
            endpoint: format!("https://localhost:{}", address.port()),
            ca_der,
            observation,
            task,
        }
    }

    async fn finish(self) -> Observation {
        self.task.await.unwrap();
        Observation {
            requests: self.observation.requests.load(Ordering::SeqCst),
            request: self.observation.request.lock().unwrap().clone(),
        }
    }

    fn requests(&self) -> usize {
        self.observation.requests.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
struct ObservationState {
    requests: AtomicUsize,
    request: Mutex<String>,
}

struct Observation {
    requests: usize,
    request: String,
}

struct ResponseSpec {
    status: &'static str,
    headers: Vec<&'static str>,
    body: Vec<u8>,
    content_length: ContentLength,
    header_delay: Duration,
    body_delay: Duration,
}

enum ContentLength {
    Automatic,
    Exact(u64),
    Omit,
}

impl ResponseSpec {
    fn ok(body: Vec<u8>) -> Self {
        Self {
            status: "200 OK",
            headers: Vec::new(),
            body,
            content_length: ContentLength::Automatic,
            header_delay: Duration::ZERO,
            body_delay: Duration::ZERO,
        }
    }

    fn redirect() -> Self {
        Self {
            status: "307 Temporary Redirect",
            headers: vec!["Location: /followed?signature=must-not-follow"],
            body: Vec::new(),
            content_length: ContentLength::Automatic,
            header_delay: Duration::ZERO,
            body_delay: Duration::ZERO,
        }
    }

    fn status(status: &'static str) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
            content_length: ContentLength::Omit,
            header_delay: Duration::ZERO,
            body_delay: Duration::ZERO,
        }
    }
}

fn tls_material() -> (Vec<u8>, ServerConfig) {
    let now = OffsetDateTime::now_utc();
    let mut ca_params = CertificateParams::default();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
    ];
    ca_params.not_before = now - TimeDuration::days(1);
    ca_params.not_after = now + TimeDuration::days(1);
    let ca = CertifiedIssuer::self_signed(ca_params, KeyPair::generate().unwrap()).unwrap();

    let key = KeyPair::generate().unwrap();
    let mut server_params = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
    server_params.not_before = now - TimeDuration::minutes(1);
    server_params.not_after = now + TimeDuration::minutes(30);
    server_params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    server_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let certificate = server_params.signed_by(&key, &ca).unwrap();

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let server_config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![certificate.der().clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )
        .unwrap();
    (ca.der().to_vec(), server_config)
}
