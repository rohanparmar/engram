//! Synthetic complete sources through real owners; no semantic assertion admitted.

use super::{fixture, setup};
use ed25519_dalek::{Signer, SigningKey};
use engram_core::homewalk_source_import::{
    decode_source_import_receipt, decode_source_import_request,
};
use engram_core::proto::{
    HomewalkSourceImportPhase as Phase, HomewalkSourceImportRequest, HomewalkSourceVerification,
};
use engram_hub::homewalk::admission::{HomewalkAdmissionError as Error, NativeImportOwner};
use prost::Message;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use uuid::Uuid;

#[path = "source_import/policy.rs"]
mod policy;

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
            write!(text, "{byte:02x}").unwrap();
            text
        })
}

pub fn inputs() -> Value {
    let mut all = fixture::fixture();
    let mut assertion = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    assertion.contract_version = "engram.homewalk-source-verification/v2".into();
    assertion.native_profile = "homewalk-aa9aad6-native-verification/v1".into();
    all["assertion_hex"] = hex(&assertion.encode_to_vec()).into();
    let mut descriptor: Value =
        serde_json::from_str(all["installation"]["descriptor_utf8"].as_str().unwrap()).unwrap();
    descriptor["contract_version"] = "engram.homewalk-native-installation/v2".into();
    descriptor["homewalk_revision"] = "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f".into();
    descriptor["native_profile"] = "homewalk-aa9aad6-native-verification/v1".into();
    let descriptor_wire = serde_json::to_string(&descriptor).unwrap();
    all["installation"]["descriptor_reference"]["content_sha256"] =
        hex(&Sha256::digest(descriptor_wire.as_bytes())).into();
    all["installation"]["descriptor_utf8"] = descriptor_wire.into();
    let mut authority: Value =
        serde_json::from_str(all["authority_profile_utf8"].as_str().unwrap()).unwrap();
    authority["contract_version"] = "engram.current-consent-authority/v2".into();
    authority["native_revision"] = "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f".into();
    let authority_wire = serde_json::to_string(&authority).unwrap();
    resign_consent(&mut all, authority_wire.as_bytes());
    all["authority_profile_utf8"] = authority_wire.into();
    all
}

pub fn app_inputs() -> Value {
    let mut all = fixture::fixture();
    let mut assertion = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    assertion.contract_version = "engram.homewalk-source-verification/v3".into();
    assertion.native_profile = "homewalk-8f16d1b-app-verification/v1".into();
    all["assertion_hex"] = hex(&assertion.encode_to_vec()).into();
    let mut descriptor: Value =
        serde_json::from_str(all["installation"]["descriptor_utf8"].as_str().unwrap()).unwrap();
    descriptor["contract_version"] = "engram.homewalk-native-installation/v3".into();
    descriptor["homewalk_revision"] = "8f16d1ba6fe126491ec7607e3101cafb6a4f423d".into();
    descriptor["native_profile"] = "homewalk-8f16d1b-app-verification/v1".into();
    let descriptor_wire = serde_json::to_string(&descriptor).unwrap();
    all["installation"]["descriptor_reference"]["content_sha256"] =
        hex(&Sha256::digest(descriptor_wire.as_bytes())).into();
    all["installation"]["descriptor_utf8"] = descriptor_wire.into();
    let mut authority: Value =
        serde_json::from_str(all["authority_profile_utf8"].as_str().unwrap()).unwrap();
    authority["contract_version"] = "engram.current-consent-authority/v3".into();
    authority["native_revision"] = "8f16d1ba6fe126491ec7607e3101cafb6a4f423d".into();
    let authority_wire = serde_json::to_string(&authority).unwrap();
    resign_consent(&mut all, authority_wire.as_bytes());
    all["authority_profile_utf8"] = authority_wire.into();
    all
}

/// Synthetic original-profile material with explicit current pairing; used only
/// to exercise startup and missing-I/O boundaries, not producer material success.
pub fn app_2271d48_inputs() -> Value {
    let mut all = app_inputs();
    let mut assertion = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    assertion.contract_version = "engram.homewalk-source-verification/v4".into();
    assertion.native_profile = "homewalk-2271d48-app-verification/v1".into();
    all["assertion_hex"] = hex(&assertion.encode_to_vec()).into();
    let mut descriptor: Value =
        serde_json::from_str(all["installation"]["descriptor_utf8"].as_str().unwrap()).unwrap();
    descriptor["contract_version"] = "engram.homewalk-native-installation/v4".into();
    descriptor["homewalk_revision"] = "2271d4846bd3dd2ddcad544d68ef7118fefadfe2".into();
    descriptor["native_profile"] = "homewalk-2271d48-app-verification/v1".into();
    let descriptor_wire = serde_json::to_string(&descriptor).unwrap();
    all["installation"]["descriptor_reference"]["content_sha256"] =
        hex(&Sha256::digest(descriptor_wire.as_bytes())).into();
    all["installation"]["descriptor_utf8"] = descriptor_wire.into();
    let mut authority: Value =
        serde_json::from_str(all["authority_profile_utf8"].as_str().unwrap()).unwrap();
    authority["contract_version"] = "engram.current-consent-authority/v4".into();
    authority["native_revision"] = "2271d4846bd3dd2ddcad544d68ef7118fefadfe2".into();
    let authority_wire = serde_json::to_string(&authority).unwrap();
    resign_consent(&mut all, authority_wire.as_bytes());
    all["authority_profile_utf8"] = authority_wire.into();
    all
}

fn resign_consent(all: &mut Value, authority_wire: &[u8]) {
    for (command, signer) in [("enrollment", "enrollment"), ("append", "participant")] {
        if command == "append" {
            // The new synthetic authority and enrollment signature change the
            // first head. Derive the withdrawal's predecessor independently
            // from exact signed bytes; do not modify the original fixture.
            let wire = all["consent"]["enrollment_utf8"].as_str().unwrap();
            let enrollment: Value = serde_json::from_str(wire).unwrap();
            let mut head = Sha256::new();
            head.update(b"ENGRAM\0CURRENT_CONSENT_HEAD\0V1\0");
            head.update(Sha256::digest(authority_wire));
            head.update(
                Uuid::parse_str(enrollment["enrollment_id"].as_str().unwrap())
                    .unwrap()
                    .as_bytes(),
            );
            head.update(1_u64.to_be_bytes());
            head.update([0; 32]);
            head.update((wire.len() as u64).to_be_bytes());
            head.update(wire.as_bytes());
            head.update(setup::unhex(
                all["consent"]["enrollment_signature_hex"].as_str().unwrap(),
            ));
            let mut append: Value =
                serde_json::from_str(all["consent"]["append_utf8"].as_str().unwrap()).unwrap();
            append["expected_head_sha256"] = hex(&head.finalize()).into();
            all["consent"]["append_utf8"] = serde_json::to_string(&append).unwrap().into();
        }
        let body = all["consent"][format!("{command}_utf8")]
            .as_str()
            .unwrap()
            .as_bytes();
        let seed = setup::unhex(
            all["consent"]["public_test_seeds_hex"][signer]
                .as_str()
                .unwrap(),
        );
        let mut signed = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0".to_vec();
        signed.extend(Sha256::digest(authority_wire));
        signed.extend((body.len() as u64).to_be_bytes());
        signed.extend(body);
        all["consent"][format!("{command}_signature_hex")] =
            hex(&SigningKey::from_bytes(&seed.try_into().unwrap())
                .sign(&signed)
                .to_bytes())
            .into();
    }
}

pub fn request(all: &Value, assertion_id: Vec<u8>) -> HomewalkSourceImportRequest {
    let assertion = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    let mut ids: Vec<_> = assertion
        .documents
        .iter()
        .map(|item| item.source.as_ref().unwrap())
        .chain(
            assertion
                .members
                .iter()
                .map(|item| item.source.as_ref().unwrap()),
        )
        .map(|item| item.event_id.clone())
        .collect();
    ids.push(assertion_id.clone());
    ids.sort();
    ids.dedup();
    HomewalkSourceImportRequest {
        contract_version: "engram.homewalk-source-import/v1".into(),
        source_session_id: assertion.source_session_id,
        source_package_sha256: assertion.archive_sha256,
        source_manifest_sha256: assertion.documents[1].exact_sha256.clone(),
        source_event_ids: ids,
        source_evidence: assertion
            .members
            .into_iter()
            .map(|item| item.source.unwrap())
            .collect(),
        imported_revision: assertion.imported_revision,
        source_verification_event_id: assertion_id,
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn personal_command_cannot_select_an_exemption_on_a_participant_owner() {
    let all = inputs();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request: old,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_source_inputs(&all).await;
    let mut command = request(&all, old.source_verification_event_id);
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::aa9_installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    command.contract_version = "engram.homewalk-source-import/v2".into();
    assert_eq!(
        store
            .reconcile_personal_source_import(
                grants[2].secret(),
                "explicit-applicability",
                &command.encode_to_vec(),
                &mut owner
            )
            .await,
        Err(Error::AccessDenied)
    );
    command.contract_version = "engram.homewalk-source-import/v1".into();
    let wire = store
        .reconcile_source_import(
            grants[2].secret(),
            "explicit-applicability",
            &command.encode_to_vec(),
            &mut owner,
        )
        .await
        .unwrap();
    let receipt = engram_core::proto::HomewalkSourceImportReceipt::decode(wire.as_slice()).unwrap();
    assert_eq!(receipt.phase, Phase::SourceVerified as i32);
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    assert_eq!(
        store
            .get_personal_source_import(grants[2].secret(), import)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .get_source_import(grants[2].secret(), import)
            .await
            .unwrap(),
        Some(wire)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_import_verifies_without_model_and_survives_retry_reopen_and_revocation() {
    let all = inputs();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request: old,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_source_inputs(&all).await;
    let command = request(&all, old.source_verification_event_id.clone());
    let wire = command.encode_to_vec();
    let validated = decode_source_import_request(&wire).unwrap();
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::aa9_installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let exact = store
        .reconcile_source_import(grants[2].secret(), "source-only-retry", &wire, &mut owner)
        .await
        .unwrap();
    let raw = engram_core::proto::HomewalkSourceImportReceipt::decode(exact.as_slice()).unwrap();
    let receipt =
        decode_source_import_receipt(&exact, &validated, raw.scope.as_ref().unwrap()).unwrap();
    assert_eq!(receipt.phase, Phase::SourceVerified as i32);
    assert_eq!(receipt.accepted_event_ids, command.source_event_ids);
    assert!(!receipt.verified_evidence_ids.is_empty());
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    assert_eq!(admin.query_one("SELECT count(*) FROM engram.events WHERE event_type IN ('engram.homewalk.candidates.proposed','engram.homewalk.review.recorded','engram.homewalk.candidate.assessed')", &[]).await.unwrap().get::<_, i64>(0), 0);
    assert_eq!(
        admin
            .query_one("SELECT count(*) FROM engram.claims", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    drop(store);
    let mut store = fixture::reopen(&all).await;
    let id = Uuid::from_slice(&receipt.import_id).unwrap();
    assert_eq!(
        store
            .get_source_import(grants[2].secret(), id)
            .await
            .unwrap(),
        Some(exact.clone())
    );
    assert_eq!(
        store
            .get_verified_import(grants[2].secret(), id)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .reconcile_source_import(grants[2].secret(), "source-only-retry", &wire, &mut owner)
            .await
            .unwrap(),
        exact
    );
    assert_eq!(
        store
            .reconcile_verified_import(
                grants[2].secret(),
                "source-only-retry",
                &old.encode_to_vec()
            )
            .await,
        Err(Error::Conflict)
    );
    store.revoke(grants[2].grant_id()).await.unwrap();
    assert_eq!(
        store.get_source_import(grants[2].secret(), id).await,
        Err(Error::AccessDenied)
    );
    assert_eq!(
        store
            .reconcile_source_import(grants[2].secret(), "source-only-retry", &wire, &mut owner)
            .await,
        Err(Error::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered retained-material lifecycle including every original, terminal quarantine and later consent withdrawal"
)]
async fn source_only_import_reopens_missing_and_corrupt_material_and_denies_withdrawal() {
    use engram_core::proto::{HomewalkFailureReason as Reason, HomewalkSourceImportReceipt};
    let all = inputs();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request: old,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_source_inputs(&all).await;
    let command = request(&all, old.source_verification_event_id).encode_to_vec();
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::aa9_installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let first = store
        .reconcile_source_import(
            grants[2].secret(),
            "changed-source-material",
            &command,
            &mut owner,
        )
        .await
        .unwrap();
    let initial = HomewalkSourceImportReceipt::decode(first.as_slice()).unwrap();
    assert_eq!(initial.phase, Phase::SourceVerified as i32);
    // All ten original documents and the selected member must be reopened.
    for index in 0..11 {
        let path = directory.0.join(format!("document-{index}.bin"));
        let retained = directory.0.join(format!("retained-{index}.bin"));
        std::fs::rename(&path, &retained).unwrap();
        let pending = store
            .reconcile_source_import(
                grants[2].secret(),
                "changed-source-material",
                &command,
                &mut owner,
            )
            .await
            .unwrap();
        let pending = HomewalkSourceImportReceipt::decode(pending.as_slice()).unwrap();
        assert_eq!(pending.import_id, initial.import_id);
        assert_eq!(pending.phase, Phase::EvidencePending as i32);
        assert!(pending.verified_evidence_ids.is_empty());
        assert_eq!(
            pending.failure.as_ref().unwrap().reason,
            Reason::RuntimeUnavailable as i32
        );
        assert!(pending.failure.unwrap().retryable);
        std::fs::rename(&retained, &path).unwrap();
        let restored = store
            .reconcile_source_import(
                grants[2].secret(),
                "changed-source-material",
                &command,
                &mut owner,
            )
            .await
            .unwrap();
        let restored = HomewalkSourceImportReceipt::decode(restored.as_slice()).unwrap();
        assert_eq!(restored.phase, Phase::SourceVerified as i32);
        assert_eq!(restored.import_id, initial.import_id);
        assert!(restored.receipt_revision > pending.receipt_revision);
    }
    let member = directory.0.join("document-10.bin");
    let original = std::fs::read(&member).unwrap();
    let mut corrupt = original.clone();
    corrupt[0] ^= 1;
    std::fs::write(&member, corrupt).unwrap();
    let exact = store
        .reconcile_source_import(
            grants[2].secret(),
            "changed-source-material",
            &command,
            &mut owner,
        )
        .await
        .unwrap();
    let quarantined = HomewalkSourceImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(quarantined.phase, Phase::Quarantined as i32);
    assert_eq!(
        quarantined.failure.as_ref().unwrap().reason,
        Reason::DigestConflict as i32
    );
    assert!(!quarantined.failure.unwrap().retryable);
    std::fs::write(member, original).unwrap();
    assert_eq!(
        store
            .reconcile_source_import(
                grants[2].secret(),
                "changed-source-material",
                &command,
                &mut owner
            )
            .await
            .unwrap(),
        exact
    );
    let mut receiver = fixture::aa9_withdrawal_receiver(&all).await;
    receiver
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .reconcile_source_import(
                grants[2].secret(),
                "changed-source-material",
                &command,
                &mut owner
            )
            .await,
        Err(Error::AccessDenied)
    );
    assert_eq!(
        store
            .reconcile_source_import(
                grants[2].secret(),
                "withdrawn-new-command",
                &command,
                &mut owner
            )
            .await,
        Err(Error::AccessDenied)
    );
}
