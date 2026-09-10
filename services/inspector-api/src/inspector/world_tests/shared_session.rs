//! Two retained revisions of one native session through actual admission and consent owners.
use super::*;
use ed25519_dalek::{Signer as _, SigningKey};
use engram_core::proto::{
    HomewalkCandidateAssessment, HomewalkSourceVerification, HomewalkVerifiedImportRequest,
};
use engram_hub::homewalk::consent::{
    ConsentJournalHead, CurrentConsentJournal, InstalledConsentAuthority,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut output, byte| {
        write!(output, "{byte:02x}").unwrap();
        output
    })
}

fn second_inputs(
    all: &serde_json::Value,
) -> (HomewalkVerifiedImportRequest, BTreeMap<Vec<u8>, Vec<u8>>) {
    let mut second = all.clone();
    let mut verification = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    verification.imported_revision = 2;
    second["assertion_hex"] = hex(&verification.encode_to_vec()).into();
    // The canonical fixture regenerates batch/review/assessment digests from revision 2.
    let (mut request, mut payloads) = fixture::request_and_payloads(&second);
    let inner = request.import_request.as_mut().unwrap();
    let replacements = [
        (
            request.candidate_batch_event_id.clone(),
            id(0xa1).as_bytes().to_vec(),
        ),
        (
            request.candidate_assessment_event_ids[0].clone(),
            id(0xa2).as_bytes().to_vec(),
        ),
        (
            inner.review_receipt_event_ids[0].clone(),
            id(0xa3).as_bytes().to_vec(),
        ),
        (
            request.source_verification_event_id.clone(),
            id(0xa4).as_bytes().to_vec(),
        ),
    ];
    for (old, new) in &replacements {
        let payload = payloads.remove(old).unwrap();
        assert!(payloads.insert(new.clone(), payload).is_none());
        for source in &mut inner.source_event_ids {
            if source == old {
                source.clone_from(new);
            }
        }
    }
    request
        .candidate_batch_event_id
        .clone_from(&replacements[0].1);
    request.candidate_assessment_event_ids = vec![replacements[1].1.clone()];
    inner.review_receipt_event_ids = vec![replacements[2].1.clone()];
    request
        .source_verification_event_id
        .clone_from(&replacements[3].1);
    inner.source_event_ids.sort();
    inner.source_event_ids.dedup();
    let raw = payloads.get_mut(&replacements[1].1).unwrap();
    let mut assessment = HomewalkCandidateAssessment::decode(raw.as_slice()).unwrap();
    assessment
        .candidate_batch_event_id
        .clone_from(&request.candidate_batch_event_id);
    *raw = assessment.encode_to_vec();
    (request, payloads)
}

fn signed_command(
    all: &serde_json::Value,
    command: &serde_json::Value,
    actor: &str,
) -> (Vec<u8>, [u8; 64]) {
    let raw = serde_json::to_vec(command).unwrap();
    let seed = setup::unhex(
        all["consent"]["public_test_seeds_hex"][actor]
            .as_str()
            .unwrap(),
    );
    let signer = SigningKey::from_bytes(seed.as_slice().try_into().unwrap());
    let mut preimage = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0".to_vec();
    preimage.extend(Sha256::digest(
        all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
    ));
    preimage.extend((raw.len() as u64).to_be_bytes());
    preimage.extend(&raw);
    (raw, signer.sign(&preimage).to_bytes())
}

async fn bind_second_revision(
    all: &serde_json::Value,
    request: &HomewalkVerifiedImportRequest,
) -> ConsentJournalHead {
    let mut command: serde_json::Value =
        serde_json::from_str(all["consent"]["binding_utf8"].as_str().unwrap()).unwrap();
    let manifest = fixture::bytes(&all["material"]["documents"][1]["base64"]);
    let digest = Sha256::digest(&manifest);
    assert_eq!(
        digest.as_slice(),
        request
            .import_request
            .as_ref()
            .unwrap()
            .source_manifest_sha256
    );
    command["manifest_sha256"] = hex(&digest).into();
    let (raw, signature) = signed_command(all, &command, "enrollment");
    let mut receiver = CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode(
            all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let head = receiver.bind_manifest(&raw, &signature).await.unwrap();
    assert_eq!(head.revision(), 2);
    head
}

#[allow(
    clippy::too_many_lines,
    reason = "keep both real imports, current read, withdrawal, and no-write assertions in visible order"
)]
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with the canonical consent roles"]
async fn inspector_world_shared_session_imports_preflight_before_consent_locks() {
    let all = fixture::fixture();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare(&all).await;
    let context = fixture::context(&all);
    let installed: serde_json::Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let tenant = fixture::id(&installed["tenant_id"]);
    let site = fixture::id(&installed["site_id"]);
    let operator = fixture::id(&installed["operator_actor_id"]);
    let purpose = installed["purpose"].as_str().unwrap();
    let mut native = NativeImportOwner::from_local_sources(
        &context,
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let exact = store
        .reconcile_native_import(
            grants[2].secret(),
            "inspector-native-read-tracer",
            &request.encode_to_vec(),
            &fixture::profile(),
            &mut native,
        )
        .await
        .unwrap();
    let receipt = HomewalkImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert!(receipt.claim_ids.is_empty());
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    let (second_request, payloads) = second_inputs(&all);
    assert_eq!(
        request.import_request.as_ref().unwrap().source_session_id,
        second_request
            .import_request
            .as_ref()
            .unwrap()
            .source_session_id
    );
    assert_eq!(
        request.import_request.as_ref().unwrap().imported_revision,
        1
    );
    assert_eq!(
        second_request
            .import_request
            .as_ref()
            .unwrap()
            .imported_revision,
        2
    );
    fixture::admit_payloads(&all, &mut store, &grants, &second_request, &payloads).await;
    let binding_head = bind_second_revision(&all, &second_request).await;
    let exact_second = store
        .reconcile_native_import(
            grants[2].secret(),
            "inspector-native-read-second-revision",
            &second_request.encode_to_vec(),
            &fixture::profile(),
            &mut native,
        )
        .await
        .unwrap();
    let second_receipt = HomewalkImportReceipt::decode(exact_second.as_slice()).unwrap();
    assert_eq!(
        second_receipt.phase,
        HomewalkImportPhase::ReviewPending as i32
    );
    assert!(second_receipt.claim_ids.is_empty());
    let second_import = Uuid::from_slice(&second_receipt.import_id).unwrap();
    assert_ne!(import, second_import);
    let subject = fixture::id(&all["source_actors"]["model"]);
    let grant = store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let secret = CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap();
    let url = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap();
    let ownership = Arc::new(OwnershipStore::test_candidate(
        &url, tenant, site, operator, purpose,
    ));
    let scope = ClaimScope::new(
        SiteId::from_bytes(site.into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(tenant.into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new(purpose).unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap();
    let owner =
        InstalledWorldReadOwner::new(store, secret, subject, fixture::profile(), Some(native));
    let inspector = PostgresInspectorData::with_world_owner(ownership, scope, owner).unwrap();
    let request = || {
        InspectorWorldRequest::new(
            vec![InspectorWorldKey::new(
                EntityId::from_bytes(id(77).into_bytes()).unwrap(),
                StarterProfile::TraversableV1,
            )],
            ExactTimestamp::new(1_700_000_005, 1).unwrap(),
            InspectorWorldMode::Current,
            32,
            1_048_576,
            vec![import, second_import],
        )
        .unwrap()
    };
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let before_success = canonical_and_import_rows(&admin).await;
    let view = inspector.read_world(request()).await
        .expect("actual native candidate current-use check permits only the genuinely missing canonical result");
    assert_eq!(view.entries().len(), 1);
    assert!(view.entries()[0].revision().is_none());
    assert_eq!(
        view.observation_status(),
        WorldObservationStatus::OwnerUnavailable
    );
    assert_eq!(canonical_and_import_rows(&admin).await, before_success);
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    let mut command: serde_json::Value =
        serde_json::from_str(all["consent"]["append_utf8"].as_str().unwrap()).unwrap();
    command["expected_revision"] = binding_head.revision().into();
    command["expected_head_sha256"] = hex(binding_head.sha256()).into();
    let (raw, signature) = signed_command(&all, &command, "participant");
    assert_eq!(
        withdrawal
            .append(&raw, &signature)
            .await
            .unwrap()
            .revision(),
        3
    );
    let before_denied = canonical_and_import_rows(&admin).await;
    assert!(matches!(
        inspector.read_world(request()).await,
        Err(InspectorWorldError::AccessDenied)
    ));
    assert_eq!(canonical_and_import_rows(&admin).await, before_denied);
    drop(directory);
}
