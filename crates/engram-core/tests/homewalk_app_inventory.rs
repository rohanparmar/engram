//! Independently authored inventory facts, not producer bytes or physical capture.

use engram_core::homewalk_app_inventory::decode_app_source_inventory;
use serde_json::{json, Value};

const CATALOG: &str = "0da8d72a5c5f51df9e2c502b0c57bb4fa0b1ff19db11bdfd1be5b16fb53d0202";
const DESCRIPTOR: &str = "d790cb97c0decda739fc2ad335b34cb2469bc0a15cec61a08df021df81d2d583";
const SITE: &str = "11111111111111111111111111111111";

fn bounded_inventory() -> Value {
    let mut bounded = inventory();
    let catalog = "d0157a049adf53dd46e0d422531637eb1cc2b3893124fc15d090b45800f3300c";
    bounded["catalog_sha256"] = catalog.into();
    for channel in bounded["channels"].as_array_mut().unwrap() {
        channel["metadata"]["homewalk_catalog_sha256"] = catalog.into();
    }
    bounded["schema_version"] = "2.0.0".into();
    bounded["inventory_contract"] = "homewalk.complete-mcap-source-inventory/v2".into();
    bounded["profile"] = "homewalk.stopped-capture-sensor-views/v2".into();
    bounded["lineage_contract"] = "homewalk.source-lineage-group/v1".into();
    bounded["source_lineage_sha256"] = json!([
        format!("{:064x}", 1),
        format!("{:064x}", 2),
        format!("{:064x}", 3),
        format!("{:064x}", 4),
        format!("{:064x}", 5),
        format!("{:064x}", 6)
    ]);
    bounded
}

#[test]
fn bounded_personal_inventory_selects_v2_and_keeps_shared_uncertain_acquisition() {
    use engram_core::homewalk_app_inventory::{
        decode_bounded_personal_app_source_inventory, decode_personal_app_source_inventory,
    };
    let mut bounded = bounded_inventory();
    bounded["mcap_size_bytes"] = json!(67_108_865);
    bounded["original_files"][2]["original_size_bytes"] = json!(67_108_865);
    let wire = serde_json::to_vec(&bounded).unwrap();
    let checked = decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap();
    assert_eq!(checked.document().mcap_size_bytes, 67_108_865);
    assert_eq!(
        checked.document().evidence_root_semantics,
        "ONE_SHARED_ACQUISITION_CONTAINER_NOT_INDEPENDENT_SENSOR_ROOTS"
    );
    assert_eq!(
        checked.document().channels[12].maximum_source_uncertainty_ns_decimal,
        Some(u64::MAX)
    );
    assert_eq!(
        checked
            .document()
            .source_lineage_sha256
            .as_ref()
            .unwrap()
            .len(),
        6
    );
    assert!(decode_personal_app_source_inventory(&wire, wire.len()).is_err());
    assert!(decode_app_source_inventory(&wire, wire.len()).is_err());
    assert!(decode_bounded_personal_app_source_inventory(&wire, wire.len() - 1).is_err());
}

#[test]
fn personal_inventory_requires_its_explicit_catalog_and_preserves_unknown_clocks() {
    use engram_core::homewalk_app_inventory::decode_personal_app_source_inventory;
    let mut personal = inventory();
    let catalog = "d0157a049adf53dd46e0d422531637eb1cc2b3893124fc15d090b45800f3300c";
    personal["catalog_sha256"] = catalog.into();
    for channel in personal["channels"].as_array_mut().unwrap() {
        channel["metadata"]["homewalk_catalog_sha256"] = catalog.into();
    }
    let wire = serde_json::to_vec(&personal).unwrap();
    let checked = decode_personal_app_source_inventory(&wire, wire.len()).unwrap();
    assert_eq!(checked.document().channels.len(), 15);
    assert_eq!(checked.document().channels[0].message_count_decimal, 0);
    assert_eq!(
        checked.document().channels[12].maximum_source_uncertainty_ns_decimal,
        Some(u64::MAX)
    );
    assert!(decode_app_source_inventory(&wire, wire.len()).is_err());
    let old = serde_json::to_vec(&inventory()).unwrap();
    assert!(decode_personal_app_source_inventory(&old, old.len()).is_err());
    assert!(decode_personal_app_source_inventory(&wire, wire.len() - 1).is_err());
    for index in 0..15 {
        let mut mixed = personal.clone();
        mixed["channels"][index]["metadata"]["homewalk_catalog_sha256"] = CATALOG.into();
        let mixed = serde_json::to_vec(&mixed).unwrap();
        assert!(
            decode_personal_app_source_inventory(&mixed, mixed.len()).is_err(),
            "channel {index}"
        );
    }
    for (pointer, replacement) in [
        ("/catalog_sha256", json!(CATALOG)),
        ("/descriptor_set_sha256", json!("0".repeat(64))),
        ("/channels/12/message_count_decimal", json!("0")),
        (
            "/channels/12/maximum_source_uncertainty_ns_decimal",
            Value::Null,
        ),
    ] {
        let mut changed = personal.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        let changed = serde_json::to_vec(&changed).unwrap();
        assert!(
            decode_personal_app_source_inventory(&changed, changed.len()).is_err(),
            "{pointer}"
        );
    }
}

fn id(kind: &str, n: u32) -> String {
    format!("hw:v2:{kind}:{SITE}:{n:032x}")
}

#[allow(
    clippy::too_many_lines,
    reason = "complete independent fifteen-topic inventory oracle"
)]
fn inventory() -> Value {
    // Exact pinned source schema facts; the synthetic identities and diagnostics
    // below are authored here and never describe an actual producer acquisition.
    let topics = [
        ("audio", "AudioChunk", "AUDIO", false, Some("AUDIO")),
        (
            "camera/intrinsics",
            "CameraIntrinsics",
            "ARKIT",
            true,
            Some("CAMERA_INTRINSICS"),
        ),
        (
            "camera/pose",
            "CameraPose",
            "ARKIT",
            true,
            Some("CAMERA_POSE"),
        ),
        (
            "confidence",
            "ConfidenceFrame",
            "MEDIA_PRESENTATION",
            true,
            None,
        ),
        ("consent", "ConsentEvent", "DEVICE_MONOTONIC", false, None),
        (
            "depth",
            "DepthFrame",
            "MEDIA_PRESENTATION",
            true,
            Some("DEPTH"),
        ),
        ("hand_pose", "HandPose", "ARKIT", true, None),
        ("health", "HealthSample", "DEVICE_MONOTONIC", false, None),
        ("imu", "ImuSample", "DEVICE_MONOTONIC", true, Some("IMU")),
        (
            "interruption",
            "InterruptionEvent",
            "DEVICE_MONOTONIC",
            false,
            None,
        ),
        ("marker", "MarkerObservation", "ARKIT", true, None),
        ("mesh", "MeshUpdate", "ARKIT", true, None),
        (
            "rgb",
            "RgbFrame",
            "MEDIA_PRESENTATION",
            true,
            Some("RGB_VIDEO"),
        ),
        ("roomplan", "RoomPlanUpdate", "ARKIT", true, None),
        ("tracking_state", "TrackingState", "ARKIT", true, None),
    ];
    let channels: Vec<_> = topics.iter().enumerate().map(|(i, (topic, schema, domain, spatial, sensor))| {
        let mut metadata = json!({
            "schema_version":"1.0.0", "session_id":id("session",2),
            "stream_id":id("stream",u32::try_from(i).unwrap()+1), "clock_domain":domain,
            "clock_id":format!("clock:synthetic-{domain}").to_ascii_lowercase(),
            "applicability":"APPLICABLE", "degraded_state":"", "message_encoding":"protobuf",
            "privacy_label":"RESTRICTED", "privacy_label_sha256":"22".repeat(32),
            "parent_receipt_sha256":"33".repeat(32),
            "homewalk_capability_receipt_sha256":"44".repeat(32),
            "homewalk_catalog_registration_receipt_sha256":"55".repeat(32),
            "homewalk_catalog_sha256":CATALOG, "homewalk_consent_receipt_sha256":"66".repeat(32),
            "homewalk_descriptor_set_sha256":DESCRIPTOR
        });
        if *spatial { metadata["frame_id"] = id("frame",1).into(); }
        let rgb = *topic == "rgb";
        json!({
            "topic":format!("/homewalk/v2/{topic}"),
            "schema_name":format!("homewalk.v2.topics.v1.{schema}"),
            "message_encoding":"protobuf", "metadata":metadata, "sensor_kind":sensor,
            "message_count_decimal":if rgb {"1"} else {"0"},
            "applicable_message_count_decimal":if rgb {"1"} else {"0"},
            "maximum_source_uncertainty_ns_decimal":if rgb {Some("18446744073709551615")} else {None},
            "maximum_session_uncertainty_ns_decimal":if rgb {Some("18446744073709551615")} else {None},
            "first_session_time_ns_decimal":if rgb {Some("0")} else {None},
            "last_session_time_ns_decimal":if rgb {Some("0")} else {None}
        })
    }).collect();
    let files = [
        "capture.acquisition-source.json",
        "capture.checkpoints",
        "capture.mcap",
        "capture.source-context.json",
        "capture.stopped-boundary.json",
        "capture.terminal.json",
    ];
    let originals: Vec<_> = files
        .iter()
        .enumerate()
        .map(|(i, path)| {
            json!({
                "relative_path":path,"original_sha256":format!("{:064x}",i+1),
                "stored_sha256":format!("{:064x}",i+1),"original_size_bytes":100,
                "artifact_id":id("artifact",u32::try_from(i).unwrap()+1),"encoding":"IDENTITY"
            })
        })
        .collect();
    json!({
        "schema_version":"1.0.0", "inventory_contract":"homewalk.complete-mcap-source-inventory/v1",
        "profile":"homewalk.stopped-capture-sensor-views/v1", "session_id":id("session",2),
        "mcap_sha256":format!("{:064x}",3), "mcap_artifact_id":id("artifact",3), "mcap_size_bytes":100,
        "mcap_privacy_label":"RESTRICTED", "catalog_sha256":CATALOG, "descriptor_set_sha256":DESCRIPTOR,
        "evidence_root_semantics":"ONE_SHARED_ACQUISITION_CONTAINER_NOT_INDEPENDENT_SENSOR_ROOTS",
        "original_files":originals, "channels":channels,
        "clock_segments":[{"clock_id":"clock:synthetic-media_presentation", "domain":"MEDIA_PRESENTATION",
            "segment_id_decimal":"1", "ticks_per_second_decimal":"1000000000"}]
    })
}

#[test]
fn declared_inventory_preserves_empty_channels_and_unsigned_clock_uncertainty() {
    let wire = serde_json::to_vec(&inventory()).unwrap();
    let checked = decode_app_source_inventory(&wire, wire.len()).unwrap();
    let facts = checked.document();
    assert_eq!(facts.channels.len(), 15);
    assert_eq!(facts.original_files.len(), 6);
    assert_eq!(facts.channels[0].message_count_decimal, 0);
    assert_eq!(
        facts.channels[0].maximum_source_uncertainty_ns_decimal,
        None
    );
    assert_eq!(facts.channels[12].message_count_decimal, 1);
    assert_eq!(
        facts.channels[12].maximum_source_uncertainty_ns_decimal,
        Some(u64::MAX)
    );
    assert_eq!(
        facts.channels[12].maximum_session_uncertainty_ns_decimal,
        Some(u64::MAX)
    );
    assert_eq!(facts.channels[12].first_session_time_ns_decimal, Some(0));
    assert_eq!(
        facts.clock_segments[0].ticks_per_second_decimal,
        1_000_000_000
    );
    assert_eq!(format!("{checked:?}"), "AppSourceInventory([REDACTED])");
}

#[test]
fn inconsistent_declared_scope_clocks_topics_and_originals_are_rejected() {
    for (pointer, replacement) in [
        ("/mcap_privacy_label", json!("PUBLIC")),
        ("/session_id", json!(id("artifact", 2))),
        ("/mcap_sha256", json!("ff")),
        ("/mcap_size_bytes", json!(0)),
        ("/original_files/0/relative_path", json!("../outside")),
        ("/original_files/0/original_sha256", json!("FF".repeat(32))),
        ("/original_files/0/stored_sha256", json!("ff".repeat(32))),
        ("/original_files/0/encoding", json!("BASE64")),
        ("/original_files/0/artifact_id", json!(id("session", 1))),
        ("/original_files/2/original_size_bytes", json!(101)),
        ("/channels/0/topic", json!("/homewalk/v2/rgb")),
        (
            "/channels/0/schema_name",
            json!("homewalk.v2.topics.v1.RgbFrame"),
        ),
        ("/channels/0/message_encoding", json!("json")),
        ("/channels/0/sensor_kind", Value::Null),
        ("/channels/0/metadata/clock_domain", json!("ARKIT")),
        ("/channels/0/metadata/session_id", json!(id("session", 999))),
        (
            "/channels/0/metadata/homewalk_catalog_sha256",
            json!("11".repeat(32)),
        ),
        (
            "/channels/0/metadata/homewalk_descriptor_set_sha256",
            json!("11".repeat(32)),
        ),
        ("/channels/0/metadata/stream_id", json!(id("stream", 2))),
        ("/channels/0/metadata/clock_id", json!("")),
        ("/channels/0/metadata/privacy_label", json!("PUBLIC")),
        ("/channels/0/metadata/privacy_label_sha256", json!("BAD")),
        ("/channels/0/applicable_message_count_decimal", json!("1")),
        (
            "/channels/0/maximum_source_uncertainty_ns_decimal",
            json!("0"),
        ),
        (
            "/channels/12/maximum_source_uncertainty_ns_decimal",
            Value::Null,
        ),
        (
            "/channels/12/first_session_time_ns_decimal",
            json!("9223372036854775808"),
        ),
        ("/channels/12/first_session_time_ns_decimal", json!("1")),
        ("/clock_segments/0/segment_id_decimal", json!("0")),
        ("/clock_segments/0/ticks_per_second_decimal", json!("0")),
        ("/clock_segments/0/domain", json!("UTC_ASSUMED")),
    ] {
        let mut value = inventory();
        *value.pointer_mut(pointer).unwrap() = replacement;
        let wire = serde_json::to_vec(&value).unwrap();
        assert!(
            decode_app_source_inventory(&wire, wire.len()).is_err(),
            "{pointer}"
        );
    }
}

#[test]
fn native_inventory_rejects_hidden_paths_and_non_native_metadata_tokens() {
    for (pointer, replacement) in [
        ("/original_files/0/relative_path", json!("capture/.hidden")),
        (
            "/original_files/0/relative_path",
            json!("capture/UPPERCASE"),
        ),
        (
            "/original_files/0/relative_path",
            json!("capture with spaces"),
        ),
        ("/channels/0/metadata/applicability", json!("UNKNOWN")),
        ("/channels/0/metadata/degraded_state", json!("UNKNOWN")),
        ("/channels/0/metadata/clock_id", json!("clock:Wrong")),
    ] {
        let mut value = inventory();
        if pointer.starts_with("/original_files/") {
            let files = value["original_files"].as_array_mut().unwrap();
            let mut extra = files[0].clone();
            extra["relative_path"] = replacement;
            files.push(extra);
            files.sort_by(|a, b| {
                a["relative_path"]
                    .as_str()
                    .cmp(&b["relative_path"].as_str())
            });
        } else {
            *value.pointer_mut(pointer).unwrap() = replacement;
        }
        let wire = serde_json::to_vec(&value).unwrap();
        assert!(
            decode_app_source_inventory(&wire, wire.len()).is_err(),
            "{pointer}"
        );
    }
}

#[test]
fn every_required_native_field_is_present_and_duplicate_keys_are_never_erased() {
    for pointer in [
        "",
        "/channels/0",
        "/channels/0/metadata",
        "/original_files/0",
        "/clock_segments/0",
    ] {
        let base = inventory();
        for key in base.pointer(pointer).unwrap().as_object().unwrap().keys() {
            let mut changed = base.clone();
            changed
                .pointer_mut(pointer)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key);
            let raw = serde_json::to_vec(&changed).unwrap();
            assert!(
                decode_app_source_inventory(&raw, raw.len()).is_err(),
                "missing {pointer}/{key}"
            );
        }
        let mut changed = base;
        changed
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("extra".into(), json!(true));
        let raw = serde_json::to_vec(&changed).unwrap();
        assert!(
            decode_app_source_inventory(&raw, raw.len()).is_err(),
            "unknown {pointer}"
        );
    }
    let wire = serde_json::to_string(&inventory()).unwrap();
    for field in [
        "catalog_sha256",
        "schema_version",
        "original_sha256",
        "segment_id_decimal",
    ] {
        let token = format!("\"{field}\":");
        let index = wire.find(&token).unwrap();
        let repeated = format!("{}\"{field}\":null,{}", &wire[..index], &wire[index..]);
        assert!(
            decode_app_source_inventory(repeated.as_bytes(), repeated.len()).is_err(),
            "duplicate {field}"
        );
    }
    for pointer in [
        "/channels/0/sensor_kind",
        "/channels/0/maximum_source_uncertainty_ns_decimal",
        "/channels/0/maximum_session_uncertainty_ns_decimal",
        "/channels/0/first_session_time_ns_decimal",
        "/channels/0/last_session_time_ns_decimal",
    ] {
        let mut changed = inventory();
        *changed.pointer_mut(pointer).unwrap() = json!(false);
        let raw = serde_json::to_vec(&changed).unwrap();
        assert!(
            decode_app_source_inventory(&raw, raw.len()).is_err(),
            "wrong nullable type {pointer}"
        );
    }
    for malformed in [
        json!("18446744073709551616"),
        json!("99999999999999999999"),
        json!("-1"),
        json!("+1"),
        json!("01"),
        json!("1.0"),
        json!(" 1"),
        json!(1),
        json!(1.0),
        Value::Null,
    ] {
        let mut changed = inventory();
        changed["channels"][12]["message_count_decimal"] = malformed;
        let raw = serde_json::to_vec(&changed).unwrap();
        assert!(decode_app_source_inventory(&raw, raw.len()).is_err());
    }
}

#[test]
fn aliases_empty_originals_and_numeric_clock_segments_keep_their_distinctions() {
    let mut value = inventory();
    let mut alias = value["original_files"][2].clone();
    alias["relative_path"] = "duplicate-mcap".into();
    value["original_files"].as_array_mut().unwrap().push(alias);
    value["original_files"].as_array_mut().unwrap().push(json!({
        "relative_path":"empty-journal", "original_sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "stored_sha256":"77".repeat(32), "original_size_bytes":0, "artifact_id":id("artifact",100),
        "encoding":"EMPTY_SOURCE_JSON_V1"
    }));
    value["channels"][12]["message_count_decimal"] = "3".into();
    value["channels"][12]["applicable_message_count_decimal"] = "3".into();
    for segment in [2, 10] {
        let mut clock = value["clock_segments"][0].clone();
        clock["segment_id_decimal"] = segment.to_string().into();
        value["clock_segments"].as_array_mut().unwrap().push(clock);
    }
    let raw = serde_json::to_vec(&value).unwrap();
    let accepted = decode_app_source_inventory(&raw, raw.len()).unwrap();
    assert_eq!(accepted.document().original_files.len(), 8);
    assert_eq!(accepted.document().clock_segments[2].segment_id_decimal, 10);
    for (pointer, replacement) in [
        ("/original_files/6/stored_sha256", "88".repeat(32)),
        ("/original_files/6/artifact_id", id("artifact", 888)),
        ("/original_files/7/encoding", "IDENTITY".into()),
    ] {
        let mut changed = value.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement.into();
        let raw = serde_json::to_vec(&changed).unwrap();
        assert!(decode_app_source_inventory(&raw, raw.len()).is_err());
    }
    value["clock_segments"].as_array_mut().unwrap().swap(1, 2);
    let raw = serde_json::to_vec(&value).unwrap();
    assert!(decode_app_source_inventory(&raw, raw.len()).is_err());
}

#[test]
fn native_clock_segment_ceiling_is_enforced_before_any_byte_verification() {
    let mut value = inventory();
    value["channels"][12]["message_count_decimal"] = "1025".into();
    value["channels"][12]["applicable_message_count_decimal"] = "1025".into();
    let clock = value["clock_segments"][0].clone();
    value["clock_segments"] = (1..=1024)
        .map(|segment| {
            let mut row = clock.clone();
            row["segment_id_decimal"] = segment.to_string().into();
            row
        })
        .collect::<Vec<_>>()
        .into();
    let raw = serde_json::to_vec(&value).unwrap();
    decode_app_source_inventory(&raw, raw.len()).unwrap();
    let mut extra = clock;
    extra["segment_id_decimal"] = "1025".into();
    value["clock_segments"].as_array_mut().unwrap().push(extra);
    let raw = serde_json::to_vec(&value).unwrap();
    assert!(decode_app_source_inventory(&raw, raw.len()).is_err());
}

#[test]
fn original_byte_budgets_charge_aliases_and_distinct_hashes_are_bounded() {
    let mut value = inventory();
    value["original_files"][0]["original_size_bytes"] = (64_u64 * 1_048_576 - 500).into();
    let raw = serde_json::to_vec(&value).unwrap();
    decode_app_source_inventory(&raw, raw.len()).unwrap();
    let mut alias = value["original_files"][0].clone();
    alias["relative_path"] = "duplicate-original".into();
    value["original_files"].as_array_mut().unwrap().push(alias);
    let raw = serde_json::to_vec(&value).unwrap();
    assert!(decode_app_source_inventory(&raw, raw.len()).is_err());

    let mut value = inventory();
    for i in 0..122 {
        value["original_files"].as_array_mut().unwrap().push(json!({
            "relative_path":format!("original-{i:04}"), "original_sha256":format!("{:064x}",i+1000),
            "stored_sha256":format!("{:064x}",i+1000),"original_size_bytes":1,
            "artifact_id":id("artifact",i+1000),"encoding":"IDENTITY"
        }));
    }
    let raw = serde_json::to_vec(&value).unwrap();
    decode_app_source_inventory(&raw, raw.len()).unwrap();
    let mut extra = value["original_files"][127].clone();
    extra["relative_path"] = "original-9999".into();
    extra["original_sha256"] = "ee".repeat(32).into();
    extra["stored_sha256"] = "ee".repeat(32).into();
    extra["artifact_id"] = id("artifact", 9999).into();
    value["original_files"].as_array_mut().unwrap().push(extra);
    let raw = serde_json::to_vec(&value).unwrap();
    assert!(decode_app_source_inventory(&raw, raw.len()).is_err());

    let raw = serde_json::to_vec(&inventory()).unwrap();
    assert!(decode_app_source_inventory(&raw, 0).is_err());
    assert!(decode_app_source_inventory(&raw, raw.len() - 1).is_err());
    let mut too_large = raw;
    too_large.resize(1_048_577, b' ');
    assert!(decode_app_source_inventory(&too_large, usize::MAX).is_err());
}

#[test]
fn bounded_inventory_retains_long_paths_within_native_document_budget() {
    use engram_core::homewalk_app_inventory::{
        decode_bounded_personal_app_source_inventory, AppInventoryError,
    };
    let mut document = bounded_inventory();
    let prefix = format!("{}/", "p".repeat(200)).repeat(20);
    let original = document["original_files"][1].clone();
    for index in 0..9000 {
        let mut alias = original.clone();
        alias["relative_path"] = format!("{prefix}source-{index:05}.bin").into();
        document["original_files"]
            .as_array_mut()
            .unwrap()
            .push(alias);
    }
    let wire = serde_json::to_vec(&document).unwrap();
    assert!(wire.len() > 32 * 1_048_576 && wire.len() < 256 * 1_048_576);
    let checked = decode_bounded_personal_app_source_inventory(&wire, 256 * 1_048_576).unwrap();
    assert_eq!(checked.document().original_files.len(), 9006);
    assert_eq!(
        checked
            .document()
            .original_files
            .last()
            .unwrap()
            .relative_path,
        format!("{prefix}source-08999.bin")
    );
    assert_eq!(
        decode_bounded_personal_app_source_inventory(&wire, 32 * 1_048_576).unwrap_err(),
        AppInventoryError::ResourceLimit
    );
}

#[test]
fn bounded_inventory_requires_complete_matching_lineage_profile() {
    use engram_core::homewalk_app_inventory::{
        decode_bounded_personal_app_source_inventory, AppInventoryError,
    };
    for key in ["lineage_contract", "source_lineage_sha256"] {
        for missing in [false, true] {
            let mut document = bounded_inventory();
            if missing {
                document.as_object_mut().unwrap().remove(key);
            } else {
                document[key] = Value::Null;
            }
            let wire = serde_json::to_vec(&document).unwrap();
            assert_eq!(
                decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap_err(),
                if missing {
                    AppInventoryError::UnsupportedProfile
                } else {
                    AppInventoryError::InvalidJson
                },
                "{key}, missing={missing}"
            );
        }
    }
    for (key, value) in [
        ("schema_version", "1.0.0"),
        (
            "inventory_contract",
            "homewalk.complete-mcap-source-inventory/v1",
        ),
        ("profile", "homewalk.stopped-capture-sensor-views/v1"),
        ("lineage_contract", "homewalk.source-lineage-group/v2"),
        ("catalog_sha256", CATALOG),
    ] {
        let mut document = bounded_inventory();
        document[key] = value.into();
        let wire = serde_json::to_vec(&document).unwrap();
        assert_eq!(
            decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap_err(),
            AppInventoryError::UnsupportedProfile,
            "{key}"
        );
    }
}

#[test]
fn bounded_inventory_lineage_roots_are_nonempty_sorted_unique_lowercase_and_capped() {
    use engram_core::homewalk_app_inventory::{
        decode_bounded_personal_app_source_inventory, AppInventoryError,
    };
    for count in [1, 128] {
        let mut document = bounded_inventory();
        document["source_lineage_sha256"] =
            json!((1..=count).map(|n| format!("{n:064x}")).collect::<Vec<_>>());
        let wire = serde_json::to_vec(&document).unwrap();
        let checked = decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap();
        assert_eq!(
            checked
                .document()
                .source_lineage_sha256
                .as_ref()
                .unwrap()
                .len(),
            count
        );
    }
    for roots in [
        Vec::<String>::new(),
        (1..=129).map(|n| format!("{n:064x}")).collect(),
        vec!["01".repeat(32), "01".repeat(32)],
        vec!["02".repeat(32), "01".repeat(32)],
        vec!["AB".repeat(32)],
        vec!["g0".repeat(32)],
        vec!["a".repeat(63)],
        vec!["a".repeat(65)],
    ] {
        let mut document = bounded_inventory();
        document["source_lineage_sha256"] = json!(roots);
        let wire = serde_json::to_vec(&document).unwrap();
        assert_eq!(
            decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap_err(),
            AppInventoryError::InvalidInventory
        );
    }
}

#[test]
fn bounded_inventory_caps_all_paths_even_when_extra_path_aliases_existing_hash() {
    use engram_core::homewalk_app_inventory::{
        decode_bounded_personal_app_source_inventory, AppInventoryError,
    };
    let mut document = bounded_inventory();
    for index in 6..24_000 {
        document["original_files"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "relative_path":format!("source-{index:05}"),
                "original_sha256":format!("{:064x}", index + 1),
                "stored_sha256":format!("{:064x}", index + 1),
                "original_size_bytes":1, "artifact_id":id("artifact", index + 1),
                "encoding":"IDENTITY"
            }));
    }
    let wire = serde_json::to_vec(&document).unwrap();
    let checked = decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap();
    assert_eq!(checked.document().original_files.len(), 24_000);
    assert_eq!(
        checked
            .document()
            .original_files
            .last()
            .unwrap()
            .relative_path,
        "source-23999"
    );
    for distinct in [false, true] {
        let mut extra = document["original_files"][23_999].clone();
        extra["relative_path"] = "source-24000".into();
        if distinct {
            extra["original_sha256"] = format!("{:064x}", 24_001).into();
            extra["stored_sha256"] = format!("{:064x}", 24_001).into();
            extra["artifact_id"] = id("artifact", 24_001).into();
        }
        document["original_files"]
            .as_array_mut()
            .unwrap()
            .push(extra);
        let wire = serde_json::to_vec(&document).unwrap();
        assert_eq!(
            decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap_err(),
            AppInventoryError::InvalidInventory
        );
        document["original_files"].as_array_mut().unwrap().pop();
    }
}

#[test]
fn bounded_inventory_charges_exact_total_original_byte_budget() {
    use engram_core::homewalk_app_inventory::{
        decode_bounded_personal_app_source_inventory, AppInventoryError,
    };
    let mut document = bounded_inventory();
    // Five other independent declared originals contribute exactly 500 bytes.
    document["original_files"][0]["original_size_bytes"] = json!(536_870_412_u64);
    let wire = serde_json::to_vec(&document).unwrap();
    decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap();
    document["original_files"][0]["original_size_bytes"] = json!(536_870_413_u64);
    let wire = serde_json::to_vec(&document).unwrap();
    assert_eq!(
        decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap_err(),
        AppInventoryError::ResourceLimit
    );
}

#[test]
fn bounded_inventory_charges_original_alias_bytes_at_the_limit() {
    use engram_core::homewalk_app_inventory::{
        decode_bounded_personal_app_source_inventory, AppInventoryError,
    };
    let mut document = bounded_inventory();
    // Two aliased paths plus five 100-byte originals total exactly 512 MiB.
    document["original_files"][0]["original_size_bytes"] = json!(268_435_206_u64);
    let mut alias = document["original_files"][0].clone();
    alias["relative_path"] = "duplicate-original".into();
    document["original_files"]
        .as_array_mut()
        .unwrap()
        .push(alias);
    let wire = serde_json::to_vec(&document).unwrap();
    decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap();
    let mut extra = document["original_files"][1].clone();
    extra["relative_path"] = "extra-checkpoints".into();
    document["original_files"]
        .as_array_mut()
        .unwrap()
        .push(extra);
    let wire = serde_json::to_vec(&document).unwrap();
    assert_eq!(
        decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap_err(),
        AppInventoryError::ResourceLimit
    );
}

#[test]
fn bounded_inventory_caps_declared_mcap_bytes_without_inventing_payload_proof() {
    use engram_core::homewalk_app_inventory::{
        decode_bounded_personal_app_source_inventory, AppInventoryError,
    };
    let mut document = bounded_inventory();
    for index in [0, 1, 3, 4, 5] {
        let original = &mut document["original_files"][index];
        original["original_size_bytes"] = 0.into();
        original["original_sha256"] =
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into();
        original["stored_sha256"] = "77".repeat(32).into();
        original["artifact_id"] = id("artifact", 1).into();
        original["encoding"] = "EMPTY_SOURCE_JSON_V1".into();
    }
    document["mcap_size_bytes"] = json!(536_870_912_u64);
    document["original_files"][2]["original_size_bytes"] = json!(536_870_912_u64);
    let wire = serde_json::to_vec(&document).unwrap();
    let checked = decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap();
    assert_eq!(checked.document().mcap_size_bytes, 536_870_912);
    document["mcap_size_bytes"] = json!(536_870_913_u64);
    document["original_files"][2]["original_size_bytes"] = json!(536_870_913_u64);
    let wire = serde_json::to_vec(&document).unwrap();
    assert_eq!(
        decode_bounded_personal_app_source_inventory(&wire, wire.len()).unwrap_err(),
        AppInventoryError::InvalidInventory
    );
}
