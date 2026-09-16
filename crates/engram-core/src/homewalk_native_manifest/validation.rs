//! Closed native schema and intrinsic cross-field checks, with no authority inputs.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{hex, Error, ManifestParseLimits};
use crate::{homewalk_native_json, homewalk_native_timestamp::timestamp_micros};

pub(super) fn check(valid: bool) -> Result<(), Error> {
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidShape)
    }
}
pub(super) fn text(value: &Value) -> Result<&str, Error> {
    value.as_str().ok_or(Error::InvalidShape)
}
pub(super) fn object<'a>(
    value: &'a Value,
    required: &str,
    optional: &str,
) -> Result<&'a serde_json::Map<String, Value>, Error> {
    let map = value.as_object().ok_or(Error::InvalidShape)?;
    check(
        required.split_whitespace().all(|key| map.contains_key(key))
            && map.keys().all(|key| {
                required
                    .split_whitespace()
                    .chain(optional.split_whitespace())
                    .any(|allowed| key == allowed)
            }),
    )?;
    Ok(map)
}
pub(super) fn array(value: &Value, minimum: usize, maximum: usize) -> Result<&[Value], Error> {
    let values = value.as_array().ok_or(Error::InvalidShape)?;
    check((minimum..=maximum).contains(&values.len()))?;
    Ok(values)
}
pub(super) fn hash(value: &Value) -> Result<String, Error> {
    Ok(hex(&Sha256::digest(
        homewalk_native_json::encode(value).map_err(|_| Error::InvalidJson)?,
    )))
}
pub(super) fn integer(value: &Value, minimum: u64, maximum: u64) -> Result<u64, Error> {
    let result = if let Some(value) = value.as_u64() {
        value
    } else {
        let float = value.as_f64().ok_or(Error::InvalidShape)?;
        if !float.is_finite()
            || float.fract() != 0.0
            || !(0.0..18_446_744_073_709_551_616.0).contains(&float)
        {
            return Err(Error::UnsupportedNumber);
        }
        // JSON Schema integers include mathematically integral floating encodings.
        // The strict upper check excludes the rounded f64 representation of 2^64.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let converted = float as u64;
        converted
    };
    check((minimum..=maximum).contains(&result))?;
    Ok(result)
}
fn choice<'a>(value: &'a Value, choices: &str) -> Result<&'a str, Error> {
    let value = text(value)?;
    check(choices.split_whitespace().any(|choice| choice == value))?;
    Ok(value)
}
fn bounded_text(value: &Value, minimum: usize, maximum: usize) -> Result<&str, Error> {
    let value = text(value)?;
    check((minimum..=maximum).contains(&value.chars().count()))?;
    Ok(value)
}
fn sha(value: &Value) -> Result<(), Error> {
    let value = text(value)?;
    check(
        value.len() == 64
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
    )
}
fn nullable(
    value: &Value,
    validate: impl FnOnce(&Value) -> Result<(), Error>,
) -> Result<(), Error> {
    if value.is_null() {
        Ok(())
    } else {
        validate(value)
    }
}
fn timestamp(value: &Value) -> Result<i64, Error> {
    timestamp_micros(text(value)?).map_err(|_| Error::InvalidTemporal)
}
fn sorted(values: &[Value], key: impl Fn(&Value) -> Result<String, Error>) -> Result<(), Error> {
    let keys = values.iter().map(key).collect::<Result<Vec<_>, _>>()?;
    check(keys.windows(2).all(|pair| pair[0] < pair[1]))
}
fn sorted_strings(
    value: &Value,
    minimum: usize,
    maximum: usize,
    validate: impl Fn(&Value) -> Result<(), Error>,
) -> Result<(), Error> {
    let values = array(value, minimum, maximum)?;
    for value in values {
        validate(value)?;
    }
    sorted(values, |value| Ok(text(value)?.into()))
}
fn unique_strings(
    value: &Value,
    minimum: usize,
    maximum: usize,
    validate: impl Fn(&Value) -> Result<(), Error>,
) -> Result<(), Error> {
    let values = array(value, minimum, maximum)?;
    let mut seen = BTreeSet::new();
    for value in values {
        validate(value)?;
        check(seen.insert(text(value)?))?;
    }
    Ok(())
}
fn identifier<'a>(value: &'a Value, kind: &str, site: Option<&str>) -> Result<&'a str, Error> {
    let value = text(value)?;
    let pieces: Vec<_> = value.split(':').collect();
    check(pieces.len() == 5 && pieces[0] == "hw" && pieces[1] == "v2" && pieces[2] == kind)?;
    for piece in &pieces[3..] {
        check(
            piece.len() == 32
                && piece
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        )?;
    }
    check(pieces[4] != "00000000000000000000000000000000")?;
    if kind == "site" {
        check(pieces[3] == "00000000000000000000000000000000")?;
    } else {
        check(pieces[3] != "00000000000000000000000000000000")?;
    }
    if site.is_some_and(|site| pieces[3] != site) {
        return Err(Error::InvalidReference);
    }
    Ok(pieces[4])
}
fn token(
    value: &Value,
    prefix: &str,
    minimum: usize,
    maximum: usize,
    first_letter: bool,
) -> Result<(), Error> {
    let value = text(value)?
        .strip_prefix(prefix)
        .ok_or(Error::InvalidShape)?;
    check(
        (minimum..=maximum).contains(&value.len())
            && value
                .as_bytes()
                .first()
                .is_some_and(|b| b.is_ascii_lowercase() || (!first_letter && b.is_ascii_digit()))
            && value
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)),
    )
}
fn semver(value: &Value) -> Result<(), Error> {
    let value = text(value)?;
    let (version, suffix) = value
        .split_once('-')
        .map_or((value, None), |(v, s)| (v, Some(s)));
    let parts: Vec<_> = version.split('.').collect();
    check(
        parts.len() == 3
            && parts.iter().all(|part| {
                !part.is_empty()
                    && part.bytes().all(|b| b.is_ascii_digit())
                    && (part.len() == 1 || !part.starts_with('0'))
            })
            && suffix.is_none_or(|suffix| {
                !suffix.is_empty()
                    && suffix
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            }),
    )
}
fn applicability(value: &Value, maximum: usize) -> Result<(), Error> {
    if choice(
        &value["applicability"],
        "APPLICABLE DEGRADED NOT_APPLICABLE",
    )? == "DEGRADED"
    {
        bounded_text(&value["degraded_state"], 1, maximum)?;
    } else {
        check(value["degraded_state"].is_null())?;
    }
    Ok(())
}
const CAPABILITIES: &str = "AUDIO CAMERA_INTRINSICS CAMERA_POSE DEPTH IMU LOCATION RGB_VIDEO";
const PURPOSES: &str = "CAPTURE RECONSTRUCTION REVIEW SIMULATION SUPPORT EXPORT BENCHMARK DELETION";
fn privacy_rank(value: &Value) -> Result<usize, Error> {
    let value = text(value)?;
    ["PUBLIC", "INTERNAL", "CONFIDENTIAL", "RESTRICTED"]
        .iter()
        .position(|item| *item == value)
        .ok_or(Error::InvalidShape)
}

pub(super) fn manifest(value: &Value) -> Result<(), Error> {
    manifest_with_policy(value, None, "1.0.0", 4096)
}

pub(super) fn personal_manifest(
    value: &Value,
    policy: &crate::homewalk_native_access_receipts::personal::PersonalDevicePolicy,
) -> Result<(), Error> {
    manifest_with_policy(value, Some(policy), "1.1.0", 4096)
}

pub(super) fn bounded_personal_manifest(
    value: &Value,
    policy: &crate::homewalk_native_access_receipts::personal::PersonalDevicePolicy,
) -> Result<(), Error> {
    if value["extensions"]["x-homewalk-source-profile"]
        != "homewalk.stopped-capture-sensor-views/v2"
    {
        return Err(Error::UnsupportedVersion);
    }
    manifest_with_policy(value, Some(policy), "1.2.0", 32768)
}

fn manifest_with_policy(
    value: &Value,
    policy: Option<&crate::homewalk_native_access_receipts::personal::PersonalDevicePolicy>,
    version: &str,
    maximum_artifacts: usize,
) -> Result<(), Error> {
    object(value, "schema_version package_format_version manifest_sha256 session_id site_id participant_ids device capabilities clocks streams privacy models interruptions artifacts status created_at_utc closed_at_utc parent_receipt_sha256 applicability degraded_state", "extensions")?;
    if value["schema_version"] != version || value["package_format_version"] != "1.0.0" {
        return Err(Error::UnsupportedVersion);
    }
    sha(&value["manifest_sha256"])?;
    let site = identifier(&value["site_id"], "site", None)?;
    identifier(&value["session_id"], "session", Some(site))?;
    let (minimum, maximum) = if policy.is_some() { (0, 0) } else { (1, 64) };
    sorted_strings(&value["participant_ids"], minimum, maximum, |id| {
        identifier(id, "participant", Some(site)).map(|_| ())
    })?;
    let device = &value["device"];
    validate_device(device)?;
    for capabilities in [&device["available_capabilities"], &value["capabilities"]] {
        sorted_strings(capabilities, 1, 7, |v| choice(v, CAPABILITIES).map(|_| ()))?;
    }
    let clocks = array(&value["clocks"], 1, 32)?;
    validate_clocks(clocks)?;
    let streams = array(&value["streams"], 1, 64)?;
    sorted(streams, |stream| Ok(text(&stream["stream_id"])?.into()))?;
    for stream in streams {
        validate_stream(stream, site)?;
    }
    let required: BTreeSet<_> = streams
        .iter()
        .map(|stream| text(&stream["kind"]))
        .collect::<Result<_, _>>()?;
    let declared: BTreeSet<_> = value["capabilities"]
        .as_array()
        .ok_or(Error::InvalidShape)?
        .iter()
        .map(text)
        .collect::<Result<_, _>>()?;
    let available: BTreeSet<_> = device["available_capabilities"]
        .as_array()
        .ok_or(Error::InvalidShape)?
        .iter()
        .map(text)
        .collect::<Result<_, _>>()?;
    check(required == declared && declared.is_subset(&available))?;
    let models = array(&value["models"], 0, 32)?;
    validate_models(models)?;
    let artifacts = array(&value["artifacts"], 0, maximum_artifacts)?;
    validate_artifacts(artifacts, site)?;
    let status = choice(&value["status"], "OPEN FINALIZED ABORTED PARTIAL")?;
    let interruptions = array(&value["interruptions"], 0, 4096)?;
    let mut previous = None;
    for interruption in interruptions {
        object(interruption, "started_session_time_ns ended_session_time_ns reason affected_stream_ids operation_receipt_sha256", "")?;
        let start = integer(&interruption["started_session_time_ns"], 0, u64::MAX)?;
        check(previous.is_none_or(|before| before <= start))?;
        previous = Some(start);
        if interruption["ended_session_time_ns"].is_null() {
            check(matches!(status, "OPEN" | "PARTIAL"))?;
        } else {
            check(integer(&interruption["ended_session_time_ns"], 0, u64::MAX)? > start)?;
        }
        choice(&interruption["reason"], "APP_BACKGROUNDED DEVICE_LOCKED RESOURCE_PRESSURE SENSOR_UNAVAILABLE USER_PAUSED PROCESS_RESTART UNKNOWN")?;
        sorted_strings(&interruption["affected_stream_ids"], 1, 64, |v| {
            identifier(v, "stream", None).map(|_| ())
        })?;
        sha(&interruption["operation_receipt_sha256"])?;
    }
    if let Some(policy) = policy {
        personal_privacy(value, policy)?;
    } else {
        privacy(&value["privacy"], value)?;
    }
    references(value, clocks, streams, artifacts, interruptions)?;
    let created = timestamp(&value["created_at_utc"])?;
    if status == "OPEN" {
        check(value["closed_at_utc"].is_null())?;
    } else if timestamp(&value["closed_at_utc"])? < created {
        return Err(Error::InvalidTemporal);
    }
    if timestamp(&value["privacy"]["created_at_utc"])? > created {
        return Err(Error::InvalidTemporal);
    }
    nullable(&value["parent_receipt_sha256"], sha)?;
    applicability(value, 256)?;
    if let Some(extensions) = value.get("extensions") {
        let entries = extensions.as_object().ok_or(Error::InvalidShape)?;
        check(entries.len() <= 32)?;
        for (key, value) in entries {
            let name = key.strip_prefix("x-").ok_or(Error::InvalidShape)?;
            check(
                !name.is_empty()
                    && name.split(['.', '-']).all(|part| {
                        !part.is_empty()
                            && part
                                .bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                    })
                    && !matches!(value, Value::Array(_) | Value::Object(_)),
            )?;
        }
    }
    Ok(())
}

fn personal_privacy(
    value: &Value,
    policy: &crate::homewalk_native_access_receipts::personal::PersonalDevicePolicy,
) -> Result<(), Error> {
    check(value["site_id"] == policy.site_id() && value["session_id"] == policy.session_id())?;
    crate::homewalk_native_access_receipts::personal::verify_personal_privacy(
        policy,
        &homewalk_native_json::encode(&value["privacy"]).map_err(|_| Error::InvalidJson)?,
        1_048_576,
    )
    .map(|_| ())
    .map_err(|error| match error {
        crate::homewalk_native_access_receipts::NativeAccessReceiptError::ResourceLimit => {
            Error::InputLimit
        }
        _ => Error::InvalidShape,
    })
}

fn validate_device(device: &Value) -> Result<(), Error> {
    object(
        device,
        "device_ref platform model_family os_version capture_app_version available_capabilities",
        "",
    )?;
    sha(&Value::String(
        text(&device["device_ref"])?
            .strip_prefix("device:sha256:")
            .ok_or(Error::InvalidShape)?
            .into(),
    ))?;
    choice(
        &device["platform"],
        "IOS IPADOS ANDROID SPECIALIZED_CAPTURE",
    )?;
    let family = bounded_text(&device["model_family"], 1, 64)?;
    check(
        family.as_bytes()[0].is_ascii_alphanumeric()
            && family
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._ -".contains(&b)),
    )?;
    semver(&device["os_version"])?;
    semver(&device["capture_app_version"])?;
    Ok(())
}

fn validate_clocks(clocks: &[Value]) -> Result<(), Error> {
    sorted(clocks, |clock| Ok(text(&clock["clock_id"])?.into()))?;
    for clock in clocks {
        object(clock, "clock_id domain segments", "")?;
        token(&clock["clock_id"], "clock:", 1, 64, false)?;
        choice(&clock["domain"], "DEVICE_MONOTONIC MEDIA_PRESENTATION WALL_UTC ARKIT AUDIO PROCESSOR_MONOTONIC ENGRAM_RECORD SIMULATION")?;
        let segments = array(&clock["segments"], 1, 1024)?;
        let mut previous = None;
        for segment in segments {
            object(
                segment,
                "segment_id ticks_per_second wrap_modulus_ticks calibration_receipt_sha256",
                "",
            )?;
            let id = integer(&segment["segment_id"], 0, u64::MAX)?;
            check(previous.is_none_or(|before| before < id))?;
            previous = Some(id);
            integer(&segment["ticks_per_second"], 1, 1_000_000_000_000)?;
            nullable(&segment["wrap_modulus_ticks"], |v| {
                integer(v, 2, u64::MAX).map(|_| ())
            })?;
            nullable(&segment["calibration_receipt_sha256"], sha)?;
        }
    }
    Ok(())
}

fn validate_models(models: &[Value]) -> Result<(), Error> {
    sorted(models, |model| {
        Ok(format!(
            "{}\0{}\0{}",
            text(&model["role"])?,
            text(&model["model_manifest_sha256"])?,
            text(&model["runtime_manifest_sha256"])?
        ))
    })?;
    for model in models {
        object(
            model,
            "role model_manifest_sha256 runtime_manifest_sha256 applicability degraded_state",
            "",
        )?;
        choice(
            &model["role"],
            "CAPTURE_ASSIST DEPTH_ESTIMATION RECONSTRUCTION SEMANTIC_PROPOSAL",
        )?;
        sha(&model["model_manifest_sha256"])?;
        sha(&model["runtime_manifest_sha256"])?;
        applicability(model, 256)?;
    }
    Ok(())
}

fn validate_artifacts(artifacts: &[Value], site: &str) -> Result<(), Error> {
    sorted(artifacts, |artifact| {
        Ok(text(&artifact["artifact_id"])?.into())
    })?;
    for artifact in artifacts {
        object(artifact, "artifact_id role sha256 size_bytes stream_id artifact_manifest_sha256 parent_artifact_sha256 privacy_label applicability degraded_state", "")?;
        identifier(&artifact["artifact_id"], "artifact", Some(site))?;
        choice(
            &artifact["role"],
            "EVIDENCE_LOG STREAM_INDEX CLOCK_CALIBRATION CAPTURE_DIAGNOSTIC DERIVED_PREVIEW",
        )?;
        sha(&artifact["sha256"])?;
        sha(&artifact["artifact_manifest_sha256"])?;
        integer(&artifact["size_bytes"], 0, u64::MAX)?;
        nullable(&artifact["stream_id"], |v| {
            identifier(v, "stream", None).map(|_| ())
        })?;
        sorted_strings(&artifact["parent_artifact_sha256"], 0, 128, sha)?;
        privacy_rank(&artifact["privacy_label"])?;
        applicability(artifact, 256)?;
    }
    Ok(())
}

fn validate_stream(stream: &Value, site: &str) -> Result<(), Error> {
    object(stream, "stream_id kind required_capability clock_id media_type codec expected_rate_hz resolution artifact_id applicability degraded_state", "")?;
    identifier(&stream["stream_id"], "stream", Some(site))?;
    let kind = choice(&stream["kind"], CAPABILITIES)?;
    check(stream["required_capability"] == kind)?;
    token(&stream["clock_id"], "clock:", 1, 64, false)?;
    let media: Vec<_> = text(&stream["media_type"])?.split('/').collect();
    check(
        media.len() == 2
            && media.iter().all(|part| {
                !part.is_empty()
                    && part.as_bytes()[0].is_ascii_alphanumeric()
                    && part.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b".+-".contains(&b)
                    })
            }),
    )?;
    nullable(&stream["codec"], |v| token(v, "", 1, 64, false))?;
    nullable(&stream["expected_rate_hz"], |v| {
        check(
            v.as_f64()
                .is_some_and(|f| f.is_finite() && f > 0.0 && f <= 1_000_000.0),
        )
    })?;
    if matches!(kind, "RGB_VIDEO" | "DEPTH") {
        object(&stream["resolution"], "width_pixels height_pixels", "")?;
        integer(&stream["resolution"]["width_pixels"], 1, 32768)?;
        integer(&stream["resolution"]["height_pixels"], 1, 32768)?;
    } else {
        check(stream["resolution"].is_null())?;
    }
    nullable(&stream["artifact_id"], |v| {
        identifier(v, "artifact", None).map(|_| ())
    })?;
    applicability(stream, 256)
}

fn references(
    value: &Value,
    clocks: &[Value],
    streams: &[Value],
    artifacts: &[Value],
    interruptions: &[Value],
) -> Result<(), Error> {
    let clocks: BTreeSet<_> = clocks
        .iter()
        .map(|clock| text(&clock["clock_id"]))
        .collect::<Result<_, _>>()?;
    let streams_by_id: BTreeMap<_, _> = streams
        .iter()
        .map(|s| Ok((text(&s["stream_id"])?, s)))
        .collect::<Result<_, Error>>()?;
    let artifacts_by_id: BTreeMap<_, _> = artifacts
        .iter()
        .map(|a| Ok((text(&a["artifact_id"])?, a)))
        .collect::<Result<_, Error>>()?;
    for stream in streams {
        if !clocks.contains(text(&stream["clock_id"])?) {
            return Err(Error::InvalidReference);
        }
        if let Some(id) = stream["artifact_id"].as_str() {
            let artifact = artifacts_by_id.get(id).ok_or(Error::InvalidReference)?;
            if artifact["stream_id"] != stream["stream_id"] {
                return Err(Error::InvalidReference);
            }
        }
    }
    for artifact in artifacts {
        if artifact["stream_id"]
            .as_str()
            .is_some_and(|id| !streams_by_id.contains_key(id))
        {
            return Err(Error::InvalidReference);
        }
        check(
            privacy_rank(&artifact["privacy_label"])?
                >= privacy_rank(&value["privacy"]["privacy_label"])?,
        )?;
    }
    for interruption in interruptions {
        for id in array(&interruption["affected_stream_ids"], 1, 64)? {
            if !streams_by_id.contains_key(text(id)?) {
                return Err(Error::InvalidReference);
            }
        }
    }
    Ok(())
}

fn privacy(label: &Value, manifest: &Value) -> Result<(), Error> {
    object(label, "schema_version label_id target_kind resource_id privacy_label tenant_id site_id subject_ids consent allowed_purposes retention deidentification source_label_sha256 authorized_narrowing created_at_utc parent_receipt_sha256 applicability degraded_state", "")?;
    check(
        label["schema_version"] == "1.0.0"
            && label["target_kind"] == "SESSION"
            && label["resource_id"] == manifest["session_id"]
            && label["site_id"] == manifest["site_id"]
            && label["subject_ids"] == manifest["participant_ids"],
    )?;
    // The two native schemas intersect: sessions require participants, whereas
    // PUBLIC labels forbid any subjects. This is intrinsic consistency only.
    check(privacy_rank(&label["privacy_label"])? > 0)?;
    token(&label["tenant_id"], "tenant:", 3, 64, false)?;
    sorted_strings(&label["allowed_purposes"], 1, 8, |v| {
        choice(v, PURPOSES).map(|_| ())
    })?;
    check(
        label["allowed_purposes"]
            .as_array()
            .ok_or(Error::InvalidShape)?
            .iter()
            .any(|v| v == "CAPTURE"),
    )?;
    sorted_strings(&label["source_label_sha256"], 0, 128, sha)?;
    let consent = &label["consent"];
    object(consent, "state receipt_sha256 decided_at_utc", "")?;
    if choice(&consent["state"], "GRANTED DENIED WITHDRAWN UNKNOWN")? == "UNKNOWN" {
        check(consent["receipt_sha256"].is_null() && consent["decided_at_utc"].is_null())?;
    } else {
        sha(&consent["receipt_sha256"])?;
        // The native owner applies JSON Schema FormatChecker here, but does not
        // pass this field through Python parse_utc. Schema permits lowercase z.
        let decided = text(&consent["decided_at_utc"])?;
        let schema_time = decided
            .strip_suffix('z')
            .map_or_else(|| decided.to_owned(), |prefix| format!("{prefix}Z"));
        timestamp_micros(&schema_time).map_err(|_| Error::InvalidTemporal)?;
    }
    let retention = &label["retention"];
    object(retention, "policy_id expires_at_utc action", "")?;
    token(&retention["policy_id"], "", 3, 64, true)?;
    timestamp(&retention["expires_at_utc"])?;
    choice(&retention["action"], "DELETE REVIEW LEGAL_HOLD")?;
    let deidentification = &label["deidentification"];
    object(
        deidentification,
        "state method transformation_receipt_sha256",
        "",
    )?;
    if choice(
        &deidentification["state"],
        "NONE PSEUDONYMIZED AGGREGATED ANONYMIZED",
    )? == "NONE"
    {
        check(
            deidentification["method"].is_null()
                && deidentification["transformation_receipt_sha256"].is_null(),
        )?;
    } else {
        bounded_text(&deidentification["method"], 1, usize::MAX)?;
        sha(&deidentification["transformation_receipt_sha256"])?;
    }
    nullable(&label["authorized_narrowing"], |narrowing| {
        object(
            narrowing,
            "capability policy_id authorization_receipt_sha256 source_label_sha256",
            "",
        )?;
        check(narrowing["capability"] == "privacy.deidentify")?;
        token(&narrowing["policy_id"], "", 3, 64, true)?;
        sha(&narrowing["authorization_receipt_sha256"])?;
        // Upstream requires uniqueness, not order or a numeric maximum here.
        unique_strings(&narrowing["source_label_sha256"], 1, usize::MAX, sha)
    })?;
    timestamp(&label["created_at_utc"])?;
    nullable(&label["parent_receipt_sha256"], sha)?;
    applicability(label, usize::MAX)?;
    let mut material = label.clone();
    material
        .as_object_mut()
        .ok_or(Error::InvalidShape)?
        .remove("label_id");
    if text(&label["label_id"])? != format!("privacy:{}", hash(&material)?) {
        return Err(Error::HashMismatch);
    }
    Ok(())
}

pub(super) fn parse(wire: &[u8], limits: ManifestParseLimits) -> Result<Value, Error> {
    if wire.is_empty() || wire.len() > limits.maximum_bytes {
        return Err(Error::InputLimit);
    }
    let mut quoted = false;
    let mut escaped = false;
    let mut depth = 0_usize;
    let mut position = 0;
    while position < wire.len() {
        let byte = wire[position];
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > limits.maximum_depth {
                        return Err(Error::InputLimit);
                    }
                }
                b'}' | b']' => {
                    depth = depth.checked_sub(1).ok_or(Error::InvalidJson)?;
                }
                b'-' | b'0'..=b'9' => {
                    let start = position;
                    while wire
                        .get(position)
                        .is_some_and(|b| b.is_ascii_digit() || b"-+.eE".contains(b))
                    {
                        position += 1;
                    }
                    let token = &wire[start..position];
                    if !token.iter().any(|b| b".eE".contains(b)) {
                        let token = std::str::from_utf8(token).map_err(|_| Error::InvalidJson)?;
                        if token.parse::<i64>().is_err() && token.parse::<u64>().is_err() {
                            return Err(Error::UnsupportedNumber);
                        }
                    }
                    continue;
                }
                _ => {}
            }
        }
        position += 1;
    }
    let _: UniqueValue = serde_json::from_slice(wire).map_err(|_| Error::InvalidJson)?;
    homewalk_native_json::material(wire).map_err(|_| Error::InvalidJson)
}

// Duplicate keys must be rejected before a JSON map could erase them. This
// validates recursively without retaining a second complete document tree.
struct UniqueValue;
impl<'de> Deserialize<'de> for UniqueValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct UniqueVisitor;
        impl<'de> Visitor<'de> for UniqueVisitor {
            type Value = UniqueValue;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON without duplicate object keys")
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<UniqueValue, E> {
                Ok(UniqueValue)
            }
            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<UniqueValue, E> {
                Ok(UniqueValue)
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<UniqueValue, E> {
                Ok(UniqueValue)
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<UniqueValue, E> {
                Ok(UniqueValue)
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<UniqueValue, E> {
                Ok(UniqueValue)
            }
            fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<UniqueValue, E> {
                Ok(UniqueValue)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<UniqueValue, A::Error> {
                while access.next_element::<UniqueValue>()?.is_some() {}
                Ok(UniqueValue)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<UniqueValue, A::Error> {
                let mut keys = BTreeSet::new();
                while let Some(key) = access.next_key::<String>()? {
                    if !keys.insert(key) {
                        return Err(serde::de::Error::custom("duplicate JSON key"));
                    }
                    access.next_value::<UniqueValue>()?;
                }
                Ok(UniqueValue)
            }
        }
        deserializer.deserialize_any(UniqueVisitor)
    }
}
