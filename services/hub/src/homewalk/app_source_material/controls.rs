//! Original stopped lifecycle and acquisition declarations, not present authority.

use super::{
    archive::View, array, attachments::check_build, canonical, check, digest, sha, text, Error,
    Value,
};
use engram_core::homewalk_app_inventory::AppInventoryDocument;
use serde_json::json;

pub(super) fn verify_acquisition(
    view: &View<'_, '_>,
    inventory: &AppInventoryDocument,
) -> Result<(), Error> {
    let envelope = view.original_json(inventory, "capture.acquisition-source.json", 131_072)?;
    closed(&envelope, &["source", "sourceSHA256"], &[])?;
    let source = &envelope["source"];
    closed(
        source,
        &[
            "schemaVersion",
            "sessionID",
            "authorizationReceiptSHA256",
            "sourceClockProfile",
            "observedAtUnixMilliseconds",
            "deviceReference",
            "platform",
            "modelFamily",
            "osVersion",
            "captureAppVersion",
            "availableCapabilities",
            "build",
            "runtimeManifest",
            "runtimeManifestSHA256",
            "checkpointManifest",
            "checkpointManifestSHA256",
            "parentLineageSHA256",
        ],
        &[],
    )?;
    check(
        source["schemaVersion"] == "homewalk.capture-acquisition-source/v1"
            && source["sessionID"] == inventory.session_id
            && source["sourceClockProfile"] == "HOMEWALK_MANIFEST_CLOCK_NAMES_V1"
            && envelope["sourceSHA256"] == sha(&canonical(source)?)
            && envelope["sourceSHA256"]
                == view.manifest["extensions"]["x-homewalk-acquisition-source-sha256"],
    )?;
    let reference = text(&source["deviceReference"])?;
    digest(
        reference
            .strip_prefix("device:sha256:")
            .ok_or(Error::InvalidDocument)?,
    )?;
    check(matches!(text(&source["platform"])?, "IOS" | "IPADOS"))?;
    let family = text(&source["modelFamily"])?;
    check(
        !family.is_empty()
            && family.len() <= 64
            && family.as_bytes()[0].is_ascii_alphanumeric()
            && family
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._ -".contains(&b)),
    )?;
    for field in ["osVersion", "captureAppVersion"] {
        version(text(&source[field])?)?;
    }
    let capabilities = sorted_strings(&source["availableCapabilities"])?;
    check(
        !capabilities.is_empty()
            && capabilities.iter().all(|value| {
                matches!(
                    *value,
                    "AUDIO"
                        | "CAMERA_INTRINSICS"
                        | "CAMERA_POSE"
                        | "DEPTH"
                        | "IMU"
                        | "LOCATION"
                        | "RGB_VIDEO"
                )
            }),
    )?;
    check_build(&source["build"], false)?;
    for (field, hash) in [
        ("runtimeManifest", "runtimeManifestSHA256"),
        ("checkpointManifest", "checkpointManifestSHA256"),
    ] {
        let map = source[field].as_object().ok_or(Error::InvalidDocument)?;
        check(
            map.values().all(Value::is_string) && source[hash] == sha(&canonical(&source[field])?),
        )?;
    }
    let parents = sorted_digests(&source["parentLineageSHA256"])?;
    let authorization = text(&source["authorizationReceiptSHA256"])?;
    digest(authorization)?;
    check(parents.contains(&authorization))?;
    check(
        view.manifest["device"]
            == json!({"device_ref":reference, "platform":source["platform"],
        "model_family":family, "os_version":source["osVersion"], "capture_app_version":source["captureAppVersion"],
        "available_capabilities":source["availableCapabilities"]}),
    )?;
    recorded_time(
        &view.manifest["created_at_utc"],
        &source["observedAtUnixMilliseconds"],
    )
}

pub(super) fn closed(value: &Value, required: &[&str], optional: &[&str]) -> Result<(), Error> {
    let object = value.as_object().ok_or(Error::InvalidDocument)?;
    check(
        required.iter().all(|key| object.contains_key(*key))
            && object
                .keys()
                .all(|key| required.contains(&key.as_str()) || optional.contains(&key.as_str())),
    )?;
    check(
        optional
            .iter()
            .all(|key| object.get(*key).is_none_or(|value| !value.is_null())),
    )
}
pub(super) fn sorted_strings(value: &Value) -> Result<Vec<&str>, Error> {
    let values = array(value)?
        .iter()
        .map(text)
        .collect::<Result<Vec<_>, _>>()?;
    check(values.windows(2).all(|pair| pair[0] < pair[1]))?;
    Ok(values)
}
pub(super) fn sorted_digests(value: &Value) -> Result<Vec<&str>, Error> {
    let values = sorted_strings(value)?;
    for value in &values {
        digest(value)?;
    }
    Ok(values)
}
fn version(value: &str) -> Result<(), Error> {
    let parts: Vec<_> = value.split('.').collect();
    check(
        parts.len() == 3
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())),
    )
}
pub(super) fn milliseconds(value: &Value) -> Result<u64, Error> {
    let value = value.as_u64().ok_or(Error::InvalidDocument)?;
    check(value <= 253_402_300_799_999)?;
    Ok(value)
}
pub(super) fn recorded_time(timestamp: &Value, value: &Value) -> Result<(), Error> {
    let millis = milliseconds(value)?;
    let time = chrono::DateTime::parse_from_rfc3339(text(timestamp)?)
        .map_err(|_| Error::InvalidDocument)?;
    check(
        u64::try_from(time.timestamp_millis()).ok() == Some(millis)
            && time.timestamp_subsec_nanos() % 1_000_000 == 0,
    )
}
