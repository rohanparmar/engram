//! Valid separately signed sources cannot change a different original axis.
use super::*;

pub(super) async fn changed_intents(
    f: &PersonalFixture,
    process: &Process,
    original: &HomewalkHumanImageCorrection,
    first: &Value,
    second: &Value,
) {
    let id = |value: &Value| {
        Uuid::parse_str(value.as_str().unwrap())
            .unwrap()
            .as_bytes()
            .to_vec()
    };
    let mut cases = Vec::new();
    let mut changed = original.clone();
    changed.correction.as_mut().unwrap().subject_entity_id =
        id(&second["effects"]["object_entity_id"]);
    cases.push(("different OBJECT", changed, StatusCode::FORBIDDEN));
    let mut changed = original.clone();
    changed
        .correction
        .as_mut()
        .unwrap()
        .corrected_value
        .as_mut()
        .unwrap()
        .value = Some(Scalar::EntityId(id(&second["effects"]["object_entity_id"])));
    cases.push((
        "OBJECT cannot serve as PLACE",
        changed,
        StatusCode::FORBIDDEN,
    ));
    let mut changed = original.clone();
    changed
        .world_valid_time
        .as_mut()
        .unwrap()
        .start
        .as_mut()
        .unwrap()
        .seconds -= 1;
    cases.push((
        "different original interval",
        changed,
        StatusCode::FORBIDDEN,
    ));
    let mut changed = original.clone();
    changed.source_import_request_sha256[0] ^= 1;
    cases.push(("different request digest", changed, StatusCode::FORBIDDEN));
    let mut changed = original.clone();
    changed.target_claim_id = id(&second["effects"]["claim_id"]);
    cases.push(("different original Claim", changed, StatusCode::CONFLICT));
    let mut changed = original.clone();
    changed
        .correction
        .as_mut()
        .unwrap()
        .corrected_value
        .as_mut()
        .unwrap()
        .value = Some(Scalar::EntityId(id(&first["effects"]["place_entity_id"])));
    cases.push(("unchanged current PLACE", changed, StatusCode::CONFLICT));
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    for (case, intent, expected) in cases {
        let path = signed_correction(f, process, &intent).await;
        let response = post(
            process.address,
            &path,
            VERSION,
            &f.capabilities["import"],
            vec![],
            None,
        )
        .await;
        assert_eq!(response.0, expected, "{case}");
        assert_eq!(
            admin
                .query_one("SELECT count(*) FROM engram.claims", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            2,
            "{case}"
        );
        assert_eq!(
            admin
                .query_one("SELECT count(*) FROM engram.memory_correction_audit", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            0,
            "{case}"
        );
    }
}
