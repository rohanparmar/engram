#![forbid(unsafe_code)]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(unix)]
use std::os::unix::net::UnixListener;

use engram_identity::{
    read_bounded_pem_file, validate_certificate_pem_lifetime, CertificateWorkloadAuthorizer,
    RobotWorkloadScope, WorkloadIdentityError, WorkloadRegistration, WorkloadRevocations,
    MAXIMUM_PEM_FILE_BYTES,
};
use rcgen::{
    date_time_ymd, BasicConstraints, CertificateParams, CustomExtension, DistinguishedName,
    ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose, SanType,
};

const TENANT: [u8; 16] = [
    0x01, 0x98, 0x9a, 0xbc, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02,
];
const SITE: [u8; 16] = [
    0x01, 0x98, 0x9a, 0xbc, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03,
];
const OTHER_SITE: [u8; 16] = [
    0x01, 0x98, 0x9a, 0xbc, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04,
];
const OTHER_TENANT: [u8; 16] = [
    0x01, 0x98, 0x9a, 0xbc, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06,
];
const OTHER_ROBOT: [u8; 16] = [
    0x01, 0x98, 0x9a, 0xbc, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x07,
];
const ROBOT: [u8; 16] = [
    0x01, 0x98, 0x9a, 0xbc, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05,
];
const SPIFFE_ID: &str = "spiffe://engram.example/robot/fixture";
const NOW: u64 = 1_767_268_800;

#[test]
fn exact_spiffe_registration_authorizes_only_its_tenant_site_and_robot() {
    let expected = scope(SITE);
    let authorizer = authorizer(expected, WorkloadRevocations::default());
    let leaf = leaf(SPIFFE_ID, 2026, 1, 1, 2026, 1, 2);

    assert_eq!(
        authorizer
            .authorize_leaf_der(&leaf, expected, at(NOW))
            .map(|_| ()),
        Ok(())
    );
    assert_eq!(
        authorizer.authorize_leaf_der(&leaf, scope(OTHER_SITE), at(NOW)),
        Err(WorkloadIdentityError::ScopeMismatch)
    );
    assert_eq!(
        authorizer.authorize_leaf_der(
            &leaf,
            RobotWorkloadScope::try_new(OTHER_TENANT, SITE, ROBOT).unwrap(),
            at(NOW)
        ),
        Err(WorkloadIdentityError::ScopeMismatch)
    );
    assert_eq!(
        authorizer.authorize_leaf_der(
            &leaf,
            RobotWorkloadScope::try_new(TENANT, SITE, OTHER_ROBOT).unwrap(),
            at(NOW)
        ),
        Err(WorkloadIdentityError::ScopeMismatch)
    );
}

#[test]
fn unknown_and_revoked_spiffe_identities_fail_closed() {
    let expected = scope(SITE);
    let unknown = leaf(
        "spiffe://engram.example/robot/unknown",
        2026,
        1,
        1,
        2026,
        1,
        2,
    );
    assert_eq!(
        authorizer(expected, WorkloadRevocations::default()).authorize_leaf_der(
            &unknown,
            expected,
            at(NOW)
        ),
        Err(WorkloadIdentityError::UnknownIdentity)
    );

    let revoked = WorkloadRevocations::default().revoke_spiffe_id(SPIFFE_ID);
    assert_eq!(
        authorizer(expected, revoked).authorize_leaf_der(
            &leaf(SPIFFE_ID, 2026, 1, 1, 2026, 1, 2),
            expected,
            at(NOW)
        ),
        Err(WorkloadIdentityError::RevokedIdentity)
    );

    let leaf = leaf(SPIFFE_ID, 2026, 1, 1, 2026, 1, 2);
    let revoked = WorkloadRevocations::default()
        .revoke_certificate_sha256(engram_identity::certificate_sha256(&leaf));
    assert_eq!(
        authorizer(expected, revoked).authorize_leaf_der(&leaf, expected, at(NOW)),
        Err(WorkloadIdentityError::RevokedIdentity)
    );
}

#[test]
fn expired_or_excessively_long_lived_leaf_is_rejected() {
    let expected = scope(SITE);
    let authorizer = authorizer(expected, WorkloadRevocations::default());

    assert_eq!(
        authorizer.authorize_leaf_der(
            &leaf(SPIFFE_ID, 2025, 12, 30, 2025, 12, 31),
            expected,
            at(NOW)
        ),
        Err(WorkloadIdentityError::CertificateExpired)
    );
    assert_eq!(
        authorizer.authorize_leaf_der(&leaf(SPIFFE_ID, 2026, 1, 1, 2026, 1, 4), expected, at(NOW)),
        Err(WorkloadIdentityError::CertificateLifetimeExceeded)
    );
}

#[test]
fn malformed_or_ambiguous_spiffe_san_is_rejected() {
    let expected = scope(SITE);
    let authorizer = authorizer(expected, WorkloadRevocations::default());
    assert_eq!(
        authorizer.authorize_leaf_der(b"not a certificate", expected, at(NOW)),
        Err(WorkloadIdentityError::MalformedCertificate)
    );

    let key = KeyPair::generate().unwrap();
    let mut params = CertificateParams::default();
    configure_x509_svid_profile(&mut params);
    params.not_before = date_time_ymd(2026, 1, 1);
    params.not_after = date_time_ymd(2026, 1, 2);
    params.subject_alt_names = vec![
        SanType::URI(SPIFFE_ID.try_into().unwrap()),
        SanType::URI("spiffe://engram.example/robot/second".try_into().unwrap()),
    ];
    let ambiguous = params.self_signed(&key).unwrap();
    assert_eq!(
        authorizer.authorize_leaf_der(ambiguous.der(), expected, at(NOW)),
        Err(WorkloadIdentityError::AmbiguousSpiffeId)
    );
}

#[test]
fn official_x509_svid_leaf_profile_is_required() {
    let expected = scope(SITE);
    let authorizer = authorizer(expected, WorkloadRevocations::default());

    let mut missing_basic_constraints = conforming_params(SPIFFE_ID);
    missing_basic_constraints.is_ca = IsCa::NoCa;
    assert_eq!(
        authorizer.authorize_leaf_der(
            &certificate_der(&missing_basic_constraints),
            expected,
            at(NOW)
        ),
        Err(WorkloadIdentityError::InvalidX509SvidProfile)
    );

    let mut incomplete_eku = conforming_params(SPIFFE_ID);
    incomplete_eku.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
    assert_eq!(
        authorizer.authorize_leaf_der(&certificate_der(&incomplete_eku), expected, at(NOW)),
        Err(WorkloadIdentityError::InvalidX509SvidProfile)
    );

    let trust_domain_only = conforming_params("spiffe://engram.example");
    assert_eq!(
        authorizer.authorize_leaf_der(&certificate_der(&trust_domain_only), expected, at(NOW)),
        Err(WorkloadIdentityError::InvalidX509SvidProfile)
    );

    let mut ca_leaf = conforming_params(SPIFFE_ID);
    ca_leaf.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_leaf.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
    ];
    assert_eq!(
        authorizer.authorize_leaf_der(&certificate_der(&ca_leaf), expected, at(NOW)),
        Err(WorkloadIdentityError::InvalidX509SvidProfile)
    );

    let mut noncritical_san_with_empty_subject = conforming_params(SPIFFE_ID);
    noncritical_san_with_empty_subject.distinguished_name = DistinguishedName::new();
    noncritical_san_with_empty_subject.subject_alt_names.clear();
    let uri = SPIFFE_ID.as_bytes();
    let mut san_content = vec![0x30, u8::try_from(uri.len() + 2).unwrap(), 0x86];
    san_content.push(u8::try_from(uri.len()).unwrap());
    san_content.extend_from_slice(uri);
    noncritical_san_with_empty_subject
        .custom_extensions
        .push(CustomExtension::from_oid_content(
            &[2, 5, 29, 17],
            san_content,
        ));
    assert_eq!(
        authorizer.authorize_leaf_der(
            &certificate_der(&noncritical_san_with_empty_subject),
            expected,
            at(NOW)
        ),
        Err(WorkloadIdentityError::InvalidX509SvidProfile)
    );
}

#[test]
fn generic_service_certificate_lifetime_policy_is_enforced() {
    let current = conforming_params(SPIFFE_ID);
    let current = certificate_pem(&current);
    assert_eq!(
        validate_certificate_pem_lifetime(&current, Duration::from_hours(24), at(NOW)),
        Ok(())
    );

    let mut overlong = conforming_params(SPIFFE_ID);
    overlong.not_after = date_time_ymd(2026, 1, 4);
    let overlong = certificate_pem(&overlong);
    assert_eq!(
        validate_certificate_pem_lifetime(&overlong, Duration::from_hours(24), at(NOW)),
        Err(WorkloadIdentityError::CertificateLifetimeExceeded)
    );
}

#[test]
fn pem_reader_accepts_only_bounded_regular_files() {
    assert_eq!(
        read_bounded_pem_file(&std::env::temp_dir()),
        Err(WorkloadIdentityError::InvalidCredentialFile)
    );

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("engram-m3-006-pem-{}-{unique}", std::process::id()));
    std::fs::write(&path, b"bounded fixture").unwrap();
    assert_eq!(read_bounded_pem_file(&path).unwrap(), b"bounded fixture");

    #[cfg(unix)]
    {
        let symlink_path = path.with_extension("symlink");
        symlink(&path, &symlink_path).unwrap();
        assert_eq!(
            read_bounded_pem_file(&symlink_path),
            Err(WorkloadIdentityError::InvalidCredentialFile)
        );
        std::fs::remove_file(symlink_path).unwrap();

        let socket_path = path.with_extension("socket");
        let socket = UnixListener::bind(&socket_path).unwrap();
        assert_eq!(
            read_bounded_pem_file(&socket_path),
            Err(WorkloadIdentityError::InvalidCredentialFile)
        );
        drop(socket);
        std::fs::remove_file(socket_path).unwrap();
    }

    std::fs::write(
        &path,
        vec![0_u8; usize::try_from(MAXIMUM_PEM_FILE_BYTES).unwrap() + 1],
    )
    .unwrap();
    assert_eq!(
        read_bounded_pem_file(&path),
        Err(WorkloadIdentityError::InvalidCredentialFile)
    );
    std::fs::remove_file(path).unwrap();
}

fn authorizer(
    expected: RobotWorkloadScope,
    revocations: WorkloadRevocations,
) -> CertificateWorkloadAuthorizer {
    CertificateWorkloadAuthorizer::try_new(
        Duration::from_hours(24),
        vec![WorkloadRegistration::try_new(SPIFFE_ID, expected).unwrap()],
        revocations,
    )
    .unwrap()
}

fn scope(site: [u8; 16]) -> RobotWorkloadScope {
    RobotWorkloadScope::try_new(TENANT, site, ROBOT).unwrap()
}

fn leaf(
    spiffe_id: &str,
    before_year: i32,
    before_month: u8,
    before_day: u8,
    after_year: i32,
    after_month: u8,
    after_day: u8,
) -> Vec<u8> {
    let mut params = conforming_params(spiffe_id);
    params.not_before = date_time_ymd(before_year, before_month, before_day);
    params.not_after = date_time_ymd(after_year, after_month, after_day);
    certificate_der(&params)
}

fn conforming_params(spiffe_id: &str) -> CertificateParams {
    let mut params = CertificateParams::default();
    params.not_before = date_time_ymd(2026, 1, 1);
    params.not_after = date_time_ymd(2026, 1, 2);
    params.subject_alt_names = vec![SanType::URI(spiffe_id.try_into().unwrap())];
    configure_x509_svid_profile(&mut params);
    params
}

fn configure_x509_svid_profile(params: &mut CertificateParams) {
    params.is_ca = IsCa::ExplicitNoCa;
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![
        ExtendedKeyUsagePurpose::ServerAuth,
        ExtendedKeyUsagePurpose::ClientAuth,
    ];
}

fn certificate_der(params: &CertificateParams) -> Vec<u8> {
    let key = KeyPair::generate().unwrap();
    params.self_signed(&key).unwrap().der().to_vec()
}

fn certificate_pem(params: &CertificateParams) -> Vec<u8> {
    let key = KeyPair::generate().unwrap();
    params.self_signed(&key).unwrap().pem().into_bytes()
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}
