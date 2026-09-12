//! Private operator input refusals must precede referenced command or DB access.
use engram_hub::homewalk::startup::operator::{
    admit_consent_source, change_consent, ConsentOperation, OperatorError,
};
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt as _;
use uuid::Uuid;

#[tokio::test]
async fn consent_operator_requires_private_exact_closed_commands() {
    let directory =
        std::env::temp_dir().join(format!("engram-consent-contract-{}", Uuid::now_v7()));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("command.private.json");
    let wire = br#"{"contract_version":"engram.local-homewalk-consent-command/v1","operation":"ENROLL","unexpected":true}"#;
    std::fs::write(&path, wire).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let hash = format!("{:x}", Sha256::digest(wire));
    for operation in [
        ConsentOperation::Enroll,
        ConsentOperation::Append,
        ConsentOperation::BindManifest,
        ConsentOperation::Suspend,
    ] {
        assert!(matches!(
            change_consent(&path, &hash, operation).await,
            Err(OperatorError::InvalidConfiguration)
        ));
    }
    assert!(matches!(
        admit_consent_source(&path, &hash).await,
        Err(OperatorError::InvalidConfiguration)
    ));
    assert!(matches!(
        change_consent(&path, &"0".repeat(64), ConsentOperation::Enroll).await,
        Err(OperatorError::InvalidConfiguration)
    ));
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(
        change_consent(&path, &hash, ConsentOperation::Enroll).await,
        Err(OperatorError::InvalidConfiguration)
    ));
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&directory).unwrap();
}
