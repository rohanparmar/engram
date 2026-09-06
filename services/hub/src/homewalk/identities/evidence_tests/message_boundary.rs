//! Aggregate selected-message limits over a genuine runtime-generated MCAP.

use super::*;
use crate::evidence::EvidenceCatalogError;
use sha2::{Digest, Sha256};

pub(super) async fn check_numeric_order() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let fixture = message_fixture(&url, 11, &[11]).await;
    let resolved = fixture
        .catalog
        .open_event_reference(id(21), 0)
        .await
        .unwrap();
    let observed: Vec<_> = resolved
        .messages()
        .iter()
        .map(|message| message.message_order())
        .collect();
    assert_eq!(observed, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
}

pub(super) async fn check() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let mut ends = vec![1_024; 64];
    ends.push(1_025);
    let fixture = message_fixture(&url, 1_025, &ends).await;
    let mut client = connect(&url).await;
    assert_eq!(normalized_count(&mut client).await, 0);
    let context = access();

    // Repeated ranges count selected work, never independent evidence roots.
    // Each ordinal is genuinely verified through the catalog; no result is fake.
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let selected: Vec<_> = (0..64).map(selection).collect();
    let normalized = super::super::normalize_identity_evidence_in_transaction(
        &tx,
        &context,
        &fixture.source,
        &fixture.catalog,
        &selected,
    )
    .await
    .unwrap();
    for source in &selected {
        assert_eq!(
            normalized.get(source).unwrap().resolved().messages().len(),
            1_024
        );
    }
    assert_pending_rows(&tx, 64).await;
    tx.rollback().await.unwrap();
    assert_eq!(normalized_count(&mut client).await, 0);

    // The larger second range independently succeeds: the negative below is
    // the aggregate guard, not a per-file or per-selector reader limit.
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let single = super::super::normalize_identity_evidence_in_transaction(
        &tx,
        &context,
        &fixture.source,
        &fixture.catalog,
        &[selection(64)],
    )
    .await
    .unwrap();
    assert_eq!(
        single
            .get(&selection(64))
            .unwrap()
            .resolved()
            .messages()
            .len(),
        1_025
    );
    tx.rollback().await.unwrap();

    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let mut excessive = selected.clone();
    excessive[63] = selection(64);
    let overflow = super::super::normalize_identity_evidence_in_transaction(
        &tx,
        &context,
        &fixture.source,
        &fixture.catalog,
        &excessive,
    )
    .await;
    let exceeded = matches!(overflow, Err(EvidenceCatalogError::LimitExceeded));
    if exceeded {
        assert_pending_rows(&tx, 63).await;
    }
    tx.rollback().await.unwrap();
    assert!(
        exceeded,
        "65,537 actual selected messages must exceed the aggregate limit"
    );
    assert_eq!(normalized_count(&mut client).await, 0);

    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    super::super::normalize_identity_evidence_in_transaction(
        &tx,
        &context,
        &fixture.source,
        &fixture.catalog,
        &selected,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(normalized_count(&mut client).await, 64);
}

async fn assert_pending_rows(tx: &tokio_postgres::Transaction<'_>, expected: i64) {
    let row = tx.query_one("SELECT (SELECT count(*) FROM engram.homewalk_identity_evidence), (SELECT count(*) FROM engram.evidence_segments), (SELECT count(*) FROM engram.event_evidence_segments)", &[]).await.unwrap();
    for index in 0..3 {
        assert_eq!(
            row.get::<_, i64>(index),
            expected,
            "genuine pending normalization rows"
        );
    }
}

async fn message_fixture(url: &str, message_count: u64, reference_ends: &[u64]) -> Fixture {
    let root = std::env::temp_dir().join(format!("engram-e04-message-boundary-{}", Uuid::now_v7()));
    std::fs::create_dir(&root).unwrap();
    let status = std::process::Command::new("python3")
        .arg(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/homewalk_demo/generate_message_boundary.py"),
        )
        .arg(root.join("source.mcap"))
        .arg(message_count.to_string())
        .status()
        .unwrap();
    assert!(
        status.success(),
        "existing synthetic MCAP generator succeeds"
    );
    let bytes = std::fs::read(root.join("source.mcap")).unwrap();
    assert!(bytes.len() < 131_072);
    let content = ContentSha256::from_bytes(Sha256::digest(&bytes).into());
    let mut event =
        EventEnvelope::decode(source_wire(u64::try_from(bytes.len()).unwrap(), false).as_slice())
            .unwrap();
    let payload = event.payload.as_mut().unwrap();
    let mut object = EvidenceObject::decode(payload.value.as_slice()).unwrap();
    object.sha256 = content.as_bytes().to_vec();
    payload.value = object.encode_to_vec();
    let reference = event.evidence_refs[0].clone();
    event.evidence_refs = reference_ends
        .iter()
        .map(|end| EvidenceReference {
            frame_start: Some(0),
            frame_end: Some(*end),
            ..reference.clone()
        })
        .collect();
    let index_limits = IndexLimits {
        max_file_bytes: 131_072,
        max_message_bytes: 131_072,
        max_message_records: 2_048,
        ..limits()
    };
    fixture_from_source(url, root, sign_source(event), content, index_limits).await
}
