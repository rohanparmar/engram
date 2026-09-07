//! Public source/enrollment/import composition; synthetic data, real owners.

use engram_core::homewalk_native_material::{verify_native_material, NativeMaterialInputs};
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt};
use engram_hub::homewalk::admission::{HomewalkAdmissionError, NativeImportOwner};
use engram_hub::homewalk::consent::InstalledConsentAuthority;
use prost::Message;

#[path = "homewalk/native_import_fixture.rs"]
mod fixture;
#[path = "homewalk/current_consent_setup.rs"]
mod setup;

#[test]
fn joined_package_retains_actual_consent_and_installation_bytes() {
    let all = fixture::fixture();
    let documents: Vec<_> = all["material"]["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| fixture::bytes(&v["base64"]))
        .collect();
    let assertion = setup::unhex(all["assertion_hex"].as_str().unwrap());
    let selected = fixture::bytes(&all["selected_member_base64"]);
    let result = verify_native_material(
        NativeMaterialInputs {
            assertion_wire: &assertion,
            documents: std::array::from_fn(|i| documents[i].as_slice()),
            selected_members: &[selected.as_slice()],
            consent_corpus: all["material"]["consent_corpus_utf8"]
                .as_str()
                .unwrap()
                .as_bytes(),
            authentication: NativeSealAuthenticationInput::NotConfigured,
        },
        fixture::limits(),
    )
    .unwrap();
    assert_eq!(
        result.manifest().raw_sha256_hex(),
        all["consent"]["manifest_sha256"].as_str().unwrap()
    );
    InstalledConsentAuthority::decode(all["authority_profile_utf8"].as_str().unwrap().as_bytes())
        .unwrap();
    fixture::installation(&all);
    let (request, payloads) = fixture::request_and_payloads(&all);
    let command = request.encode_to_vec();
    let decoded = engram_core::homewalk_ingest::decode_verified_import_request(&command).unwrap();
    engram_core::homewalk_review::correlate_reviews(&decoded, &payloads, &fixture::profile())
        .unwrap();
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_retains_verified_stage_across_retry_and_reopen() {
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
    let wire = request.encode_to_vec();
    store
        .resolve_reviews(grants[2].secret(), &wire, &fixture::profile())
        .await
        .unwrap();
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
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
            "native-public-tracer",
            &wire,
            &fixture::profile(),
            &mut owner,
        )
        .await
        .expect("actual enrolled original bytes must reach reviewed staging");
    let receipt = HomewalkImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert!(
        receipt.entity_mappings.is_empty()
            && receipt.claim_ids.is_empty()
            && receipt.projection_receipt_ids.is_empty(),
        "native verification is not mapping, Claim or projection acceptance"
    );
    assert_eq!(
        store
            .reconcile_native_import(
                grants[2].secret(),
                "native-public-tracer",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await
            .unwrap(),
        exact
    );
    drop(store);
    let mut reopened = fixture::reopen(&all).await;
    assert_eq!(
        reopened
            .get_verified_import(
                grants[2].secret(),
                uuid::Uuid::from_slice(&receipt.import_id).unwrap()
            )
            .await
            .unwrap(),
        Some(exact.clone())
    );
    assert_eq!(
        reopened
            .reconcile_native_import(
                grants[2].secret(),
                "native-public-tracer",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await
            .unwrap(),
        exact
    );
    let mut changed = request;
    changed.import_request.as_mut().unwrap().imported_revision += 1;
    assert_eq!(
        reopened
            .reconcile_native_import(
                grants[2].secret(),
                "native-public-tracer",
                &changed.encode_to_vec(),
                &fixture::profile(),
                &mut owner
            )
            .await,
        Err(HomewalkAdmissionError::Conflict)
    );
}
