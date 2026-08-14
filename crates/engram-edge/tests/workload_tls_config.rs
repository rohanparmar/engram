#![forbid(unsafe_code)]

use std::path::PathBuf;

use engram_edge::sync::protocol::LocalSyncScope;
use engram_edge::sync::{LocalSyncConfig, WorkloadTlsClientConfig};
use uuid::Uuid;

const UUIDS: [&str; 5] = [
    "01989abc-0000-7000-8000-000000000002",
    "01989abc-0000-7000-8000-000000000003",
    "01989abc-0000-7000-8000-000000000004",
    "01989abc-0000-7000-8000-000000000005",
    "01989abc-0000-7000-8000-000000000006",
];

#[test]
fn mtls_configuration_requires_https_and_explicit_credential_files() {
    let tls = WorkloadTlsClientConfig::try_new(
        PathBuf::from("/run/engram/svid.pem"),
        PathBuf::from("/run/engram/svid-key.pem"),
        PathBuf::from("/run/engram/bundle.pem"),
        "hub.engram.internal".to_owned(),
    )
    .expect("absolute credential files and a DNS identity are valid");
    LocalSyncConfig::try_new_mtls(
        "https://hub.engram.internal:443".to_owned(),
        id(UUIDS[4]),
        scope(),
        tls.clone(),
    )
    .expect("production mTLS endpoint is accepted");

    assert!(LocalSyncConfig::try_new_mtls(
        "http://hub.engram.internal:443".to_owned(),
        id(UUIDS[4]),
        scope(),
        tls,
    )
    .is_err());
    assert!(WorkloadTlsClientConfig::try_new(
        PathBuf::from("relative-svid.pem"),
        PathBuf::from("/run/engram/svid-key.pem"),
        PathBuf::from("/run/engram/bundle.pem"),
        "hub.engram.internal".to_owned(),
    )
    .is_err());
}

#[test]
fn plaintext_candidate_remains_explicit_loopback_only() {
    LocalSyncConfig::try_new("http://127.0.0.1:50051".to_owned(), id(UUIDS[4]), scope())
        .expect("existing local candidate remains available");
    assert!(LocalSyncConfig::try_new(
        "http://hub.engram.internal:50051".to_owned(),
        id(UUIDS[4]),
        scope(),
    )
    .is_err());
}

fn scope() -> LocalSyncScope {
    LocalSyncScope::try_new(id(UUIDS[0]), id(UUIDS[1]), id(UUIDS[2]), id(UUIDS[3])).unwrap()
}

fn id(value: &str) -> [u8; 16] {
    Uuid::parse_str(value).unwrap().into_bytes()
}
