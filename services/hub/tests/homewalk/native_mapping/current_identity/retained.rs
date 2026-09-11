//! Cold owner reconstruction and fail-closed retained report contracts.
use super::*;

async fn cold(run: Run, all: &Value, identity_owner: bool) -> Run {
    let Run {
        store,
        owner,
        grants,
        request,
        control,
        directory,
        document_manifest,
    } = run;
    drop((store, owner, control));
    let assertion = engram_core::proto::HomewalkSourceVerification::decode(
        super::super::super::setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let entries = assertion.documents.iter().map(|d| d.source.as_ref().unwrap())
        .chain(assertion.members.iter().map(|m| m.source.as_ref().unwrap())).enumerate()
        .map(|(i,s)| json!({"evidence_id":Uuid::from_slice(&s.event_id).unwrap(),"relative_path":format!("document-{i}.bin")})).collect::<Vec<_>>();
    let raw = serde_json::to_vec(&json!({"profile":"engram.local-native-documents/v1","root_id":"native-import-fixture",
        "tenant_id":p["tenant_id"],"site_id":p["site_id"],"actor_id":p["operator_actor_id"],"purpose":"fixture","maximum_document_bytes":1_048_576,"entries":entries})).unwrap();
    let (manifest, context) = mapping_manifest(&raw);
    let control = Arc::new(Control::default());
    let policy = Policy {
        base: fixture::DocumentPolicy::from_retained_manifest(&raw),
        context: context.clone(),
        parents: request
            .import_request
            .as_ref()
            .unwrap()
            .source_evidence
            .iter()
            .map(|s| EvidenceId::new(Uuid::from_slice(&s.event_id).unwrap().into_bytes()))
            .collect(),
        control: control.clone(),
    };
    let catalog = SiteMcapCatalog::with_source(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        context,
        LocalMcapSource::new(
            "native-import-fixture",
            directory.0.clone(),
            mcap_index_limits(),
        )
        .unwrap(),
        ReadCapability::CatalogLocator,
        policy.clone(),
    )
    .unwrap();
    let journal = engram_hub::homewalk::consent::CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        engram_hub::homewalk::consent::InstalledConsentAuthority::decode(
            all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let bridge = fixture::id(&all["source_actors"]["bridge"]);
    let mapping = NativeIdentityMappingOwner::from_trusted_local(
        &fixture::context(all),
        bridge,
        fixture::key(bridge),
        KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        model_context(all),
        receiving_policy(),
    )
    .unwrap();
    let owner = NativeImportOwner::from_local_sources(
        &fixture::context(all),
        &serde_json::to_vec(&manifest).unwrap(),
        &directory.0,
        policy,
        fixture::installation(all),
        journal,
        mapping_limits(all),
    )
    .unwrap();
    let owner = if identity_owner {
        owner.with_reviewed_mappings(mapping)
    } else {
        owner
    };
    let store = fixture::reopen(all)
        .await
        .with_mcap_catalog(Arc::new(catalog))
        .unwrap();
    Run {
        store,
        owner,
        grants,
        request,
        control,
        directory,
        document_manifest,
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_cold_owners_reopen_without_repair_or_v1_permission() {
    let (all, mut run, receipt) = ready().await;
    let before = inventory().await;
    let first = report(&mut run, &receipt).await.unwrap();
    let mut run = cold(run, &all, true).await;
    assert_eq!(inventory().await, before);
    let second = report(&mut run, &receipt).await.unwrap();
    assert_eq!(first.identities(), second.identities());
    assert_eq!(inventory().await, before);
    let legacy = run
        .store
        .qualify_reviews(
            run.grants[2].secret(),
            &run.request.encode_to_vec(),
            &fixture::profile(),
            ExactTimestamp::new(1_700_000_000, 101).unwrap(),
        )
        .await
        .unwrap();
    assert!(legacy.candidates()[0]
        .reasons()
        .contains(&Reason::IdentityOwnerUnavailable));
    assert!(legacy.candidates()[0]
        .reasons()
        .contains(&Reason::NativeQualificationUnavailable));
    assert!(legacy.candidates()[0]
        .reasons()
        .contains(&Reason::ModelQualificationUnavailable));
    assert_eq!(inventory().await, before);
}

async fn decision_report(decision: i32, state: IdentityCheckState, reason: Reason) {
    let mut all = fixture_data();
    all["review_decision"] = json!(decision);
    let mut run = prepare_with(all).await;
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    let before = inventory().await;
    let result = report(&mut run, &receipt).await.unwrap();
    assert_eq!(result.identities()[0].state(), state);
    assert!(result.identities()[0].current().is_none());
    assert!(result.qualification().candidates()[0]
        .reasons()
        .contains(&reason));
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_rejected_never_supplies_canonical_identity() {
    Box::pin(decision_report(
        3,
        IdentityCheckState::Rejected,
        Reason::IdentityRejected,
    ))
    .await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_unresolved_never_supplies_canonical_identity() {
    Box::pin(decision_report(
        4,
        IdentityCheckState::Unresolved,
        Reason::IdentityUnresolved,
    ))
    .await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_value_endpoint_is_not_qualified_by_subject_mapping() {
    let (_, mut run, receipt) = ready_same().await;
    let before = inventory().await;
    let result = report(&mut run, &receipt).await.unwrap();
    assert_eq!(result.identities()[0].state(), IdentityCheckState::Current);
    assert!(result.qualification().candidates()[0]
        .reasons()
        .contains(&Reason::IdentityOwnerUnavailable));
    assert_ne!(
        result.qualification().candidates()[0].verdict(),
        Verdict::Support
    );
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_missing_owner_keeps_unknown_and_never_repairs() {
    let (all, run, receipt) = ready().await;
    let mut run = cold(run, &all, false).await;
    let before = inventory().await;
    let result = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        result.identities()[0].state(),
        IdentityCheckState::Unavailable
    );
    assert!(result.identities()[0].current().is_none());
    for reason in [
        Reason::IdentityOwnerUnavailable,
        Reason::NativeQualificationUnavailable,
        Reason::ModelQualificationUnavailable,
    ] {
        assert!(result.qualification().candidates()[0]
            .reasons()
            .contains(&reason));
    }
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_same_report_does_not_expand_legacy_human_claim_permission() {
    let mut all = proposed_claims::with_proposal(second_view::two_anchor_fixture());
    all["extra_human_event_types"] = json!([
        engram_core::homewalk_human_teaching::human_teaching_schema_registrations()[0].event_type
    ]);
    let (all, mut run, receipt) = ready_same_from(all).await;
    let assertion = super::super::human_teaching_claims::admit_assertion(&all, &run).await;
    let before = inventory().await;
    let result = report(&mut run, &receipt).await.unwrap();
    assert_eq!(result.identities()[0].state(), IdentityCheckState::Current);
    assert_eq!(inventory().await, before);
    assert!(
        super::super::human_teaching_claims::consume(&mut run, &receipt, assertion)
            .await
            .is_err()
    );
    assert_eq!(inventory().await, before);
}
