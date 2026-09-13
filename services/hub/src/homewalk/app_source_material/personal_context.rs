//! Exact personal capture declarations and attachments, never controller authority.

use super::{
    archive::View,
    array, canonical, check,
    context::embedded,
    controls::{closed, sorted_strings},
    joined, sha, text, Error, Value,
};
use engram_core::homewalk_app_inventory::AppInventoryDocument;
use engram_core::homewalk_native_access_receipts::personal::PersonalDevicePolicy;
use std::fmt::Write as _;

pub(super) fn verify(
    view: &View<'_, '_>,
    inventory: &AppInventoryDocument,
    policy: &PersonalDevicePolicy,
) -> Result<(), Error> {
    let wire = view.original_bytes(inventory, "capture.source-context.json")?;
    let context_hash = sha(wire);
    let context = view.original_json(inventory, "capture.source-context.json", 8 * 1_048_576)?;
    closed(
        &context,
        &[
            "schemaVersion",
            "sessionID",
            "consentReceiptSHA256",
            "sourceClockProfile",
            "consentAuthorization",
        ],
        &[],
    )?;
    let mut policy_hash = String::with_capacity(64);
    for byte in policy.exact_sha256() {
        write!(policy_hash, "{byte:02x}").map_err(|_| Error::InvalidDocument)?;
    }
    check(
        context["schemaVersion"] == "1.0.0"
            && context["sessionID"] == inventory.session_id
            && inventory.session_id == policy.session_id()
            && context["sourceClockProfile"] == "HOMEWALK_MANIFEST_CLOCK_NAMES_V1"
            && context["consentReceiptSHA256"] == policy_hash,
    )?;
    let authorization = &context["consentAuthorization"];
    let record = &authorization["sessionPrivacyRecord"];
    verify_authorization(authorization, policy, &policy_hash)?;
    let privacy_hash = text(&record["privacySHA256"])?;
    check(
        record["schemaVersion"] == "homewalk.personal-device-session-privacy-record/v1"
            && record["consentSourceSHA256"] == policy_hash
            && record["captureAuthorizationReceiptSHA256"] == policy_hash
            && record["recordSHA256"]
                == joined(&[
                    "homewalk.personal-device-session-privacy-record/v1",
                    privacy_hash,
                    &policy_hash,
                    &policy_hash,
                ]),
    )?;
    let privacy = embedded(
        view,
        record,
        "privacyJSON",
        "privacySHA256",
        "ORIGINAL_EMBEDDED_PRIVACY_JSON",
        &context_hash,
        131_072,
    )?;
    let embedded_policy = embedded(
        view,
        record,
        "consentSourceJSON",
        "consentSourceSHA256",
        "ORIGINAL_PERSONAL_DEVICE_POLICY_JSON",
        &context_hash,
        1_048_576,
    )?;
    check(
        privacy == view.manifest["privacy"]
            && embedded_policy == authorization["personalDevicePolicy"],
    )?;
    let acquisition = view.original_json(inventory, "capture.acquisition-source.json", 131_072)?;
    check(acquisition["source"]["authorizationReceiptSHA256"] == authorization["receiptSHA256"])?;
    for channel in &inventory.channels {
        check(
            channel.metadata.privacy_label_sha256 == privacy_hash
                && channel.metadata.homewalk_consent_receipt_sha256 == policy_hash,
        )?;
    }
    Ok(())
}

fn verify_authorization(
    authorization: &Value,
    policy: &PersonalDevicePolicy,
    policy_hash: &str,
) -> Result<(), Error> {
    closed(
        authorization,
        &[
            "schemaVersion",
            "status",
            "sessionID",
            "authorizedModalities",
            "participantRecordSHA256",
            "consentRecordSHA256",
            "purpose",
            "zoneID",
            "privacyLabel",
            "applicability",
            "source",
            "sourceConsentReceiptSHA256",
            "personalDevicePolicy",
            "sessionPrivacyRecord",
            "receiptSHA256",
        ],
        &[],
    )?;
    check(
        authorization["schemaVersion"] == "1.0.0"
            && authorization["status"] == "PASS"
            && authorization["sessionID"] == policy.session_id()
            && authorization["purpose"] == "CAPTURE"
            && authorization["zoneID"] == "zone:personal-device"
            && authorization["privacyLabel"] == "RESTRICTED"
            && authorization["applicability"] == "APPLICABLE"
            && authorization["source"] == "PERSONAL_DEVICE"
            && authorization["sourceConsentReceiptSHA256"] == ""
            && array(&authorization["participantRecordSHA256"])?.is_empty()
            && array(&authorization["consentRecordSHA256"])?.is_empty()
            && sha(&canonical(&authorization["personalDevicePolicy"])?) == policy_hash,
    )?;
    let modalities = sorted_strings(&authorization["authorizedModalities"])?;
    check(
        !modalities.is_empty()
            && modalities.iter().all(|value| {
                matches!(
                    *value,
                    "AUDIO" | "DEPTH" | "IMU" | "MESH" | "POSE" | "RGB" | "ROOMPLAN"
                )
            }),
    )?;
    let record = &authorization["sessionPrivacyRecord"];
    closed(
        record,
        &[
            "schemaVersion",
            "privacyJSON",
            "privacySHA256",
            "consentSourceJSON",
            "consentSourceSHA256",
            "captureAuthorizationReceiptSHA256",
            "recordSHA256",
        ],
        &[],
    )?;
    // Native preimage uses the policy's retention token in the legacy expiry
    // position, followed by the personal policy domain and exact digest. No
    // expiry, participant grant, current authorization or clock bound is inferred.
    check(
        authorization["receiptSHA256"]
            == authorization_hash(
                policy.session_id(),
                &modalities.join(","),
                text(&record["recordSHA256"])?,
                policy_hash,
            ),
    )
}

fn authorization_hash(session: &str, modalities: &str, record: &str, policy: &str) -> String {
    joined(&[
        "homewalk-capture-consent-authorization-v1",
        "1.0.0",
        "PASS",
        session,
        modalities,
        "",
        "",
        "CAPTURE",
        "zone:personal-device",
        "UNTIL_MANUAL_DELETION",
        "RESTRICTED",
        "APPLICABLE",
        "NONE",
        "PERSONAL_DEVICE",
        "",
        "FULL_PRIVACY_RECORD_V1",
        record,
        "homewalk.personal-device-policy/v1",
        policy,
    ])
}
