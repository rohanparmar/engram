//! Exact embedded historical privacy/consent bytes. Current consent stays separate.

use super::{
    archive::View,
    array, canonical, check,
    controls::{closed, sorted_digests, sorted_strings},
    digest, joined, sha, text, Error, Value,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use engram_core::homewalk_app_inventory::AppInventoryDocument;

#[allow(
    clippy::too_many_lines,
    reason = "closed original authorization/record shapes and ordered historical-byte correlations"
)]
pub(super) fn verify(
    view: &View<'_, '_>,
    inventory: &AppInventoryDocument,
    corpus: &[u8],
) -> Result<(), Error> {
    let context_wire = view.original_bytes(inventory, "capture.source-context.json")?;
    let context_hash = sha(context_wire);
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
    check(
        context["schemaVersion"] == "1.0.0"
            && context["sessionID"] == inventory.session_id
            && context["sourceClockProfile"] == "HOMEWALK_MANIFEST_CLOCK_NAMES_V1",
    )?;
    let authorization = &context["consentAuthorization"];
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
            "expiresAtUTC",
            "privacyLabel",
            "applicability",
            "source",
            "sourceConsentReceiptSHA256",
            "receiptSHA256",
            "sessionPrivacyRecord",
        ],
        &["degradedState"],
    )?;
    check(
        authorization["schemaVersion"] == "1.0.0"
            && authorization["status"] == "PASS"
            && authorization["sessionID"] == inventory.session_id
            && authorization["privacyLabel"] == "RESTRICTED"
            && authorization["applicability"] == "APPLICABLE"
            && authorization.get("degradedState").is_none()
            && authorization["purpose"] == "CAPTURE"
            && authorization["sourceConsentReceiptSHA256"] == context["consentReceiptSHA256"],
    )?;
    let modalities = sorted_strings(&authorization["authorizedModalities"])?;
    check(
        !modalities.is_empty()
            && modalities.iter().all(|item| {
                matches!(
                    *item,
                    "AUDIO" | "DEPTH" | "IMU" | "MESH" | "POSE" | "RGB" | "ROOMPLAN"
                )
            }),
    )?;
    sorted_digests(&authorization["participantRecordSHA256"])?;
    sorted_digests(&authorization["consentRecordSHA256"])?;
    digest(text(&authorization["receiptSHA256"])?)?;
    digest(text(&context["consentReceiptSHA256"])?)?;
    let acquisition = view.original_json(inventory, "capture.acquisition-source.json", 131_072)?;
    check(acquisition["source"]["authorizationReceiptSHA256"] == authorization["receiptSHA256"])?;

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
    check(matches!(
        text(&authorization["source"])?,
        "REPOSITORY_VALIDATED" | "TEST_PREAUTHORIZED"
    ))?;
    let modalities = modalities.join(",");
    let people = sorted_digests(&authorization["participantRecordSHA256"])?.join(",");
    let consents = sorted_digests(&authorization["consentRecordSHA256"])?.join(",");
    let authorization_hash = joined(&[
        "homewalk-capture-consent-authorization-v1",
        text(&authorization["schemaVersion"])?,
        text(&authorization["status"])?,
        text(&authorization["sessionID"])?,
        &modalities,
        &people,
        &consents,
        text(&authorization["purpose"])?,
        text(&authorization["zoneID"])?,
        text(&authorization["expiresAtUTC"])?,
        text(&authorization["privacyLabel"])?,
        text(&authorization["applicability"])?,
        "NONE",
        text(&authorization["source"])?,
        text(&authorization["sourceConsentReceiptSHA256"])?,
        "FULL_PRIVACY_RECORD_V1",
        text(&record["recordSHA256"])?,
    ]);
    check(authorization["receiptSHA256"] == authorization_hash)?;
    check(
        record["schemaVersion"] == "homewalk.capture-session-privacy-record/v1"
            && record["captureAuthorizationReceiptSHA256"] == context["consentReceiptSHA256"]
            && record["recordSHA256"]
                == joined(&[
                    text(&record["schemaVersion"])?,
                    text(&record["privacySHA256"])?,
                    text(&record["consentSourceSHA256"])?,
                    text(&record["captureAuthorizationReceiptSHA256"])?,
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
    let consent = embedded(
        view,
        record,
        "consentSourceJSON",
        "consentSourceSHA256",
        "ORIGINAL_EMBEDDED_CONSENT_JSON",
        &context_hash,
        4 * 1_048_576,
    )?;
    // The native manifest owner already validated this entire privacy shape and
    // its intrinsic label ID. Equality binds that checked declaration to the
    // exact embedded bytes; no new permission is derived from their old expiry.
    check(
        privacy == view.manifest["privacy"]
            && privacy["retention"]["expires_at_utc"] == authorization["expiresAtUTC"],
    )?;
    closed(
        &consent,
        &[
            "schema_version",
            "session_id",
            "zone_id",
            "evaluated_at_utc",
            "capture_authorization_receipt_sha256",
            "source_repository_revision",
            "source_repository_content_sha256",
            "source_repository_audit_head_sha256",
            "participant_record_sha256",
            "consent_record_sha256",
            "participant_records",
            "consent_records",
            "revocation_records",
            "consent_decision_semantics",
        ],
        &[],
    )?;
    check(
        consent["schema_version"] == "homewalk.capture-consent-source/v1"
            && consent["session_id"] == inventory.session_id
            && consent["zone_id"] == authorization["zoneID"]
            && consent["capture_authorization_receipt_sha256"] == context["consentReceiptSHA256"]
            && consent["participant_record_sha256"] == authorization["participantRecordSHA256"]
            && consent["consent_record_sha256"] == authorization["consentRecordSHA256"]
            && consent["consent_decision_semantics"]
                == "REPOSITORY_CAPTURE_EVALUATION_NOT_NEW_HUMAN_GRANT",
    )?;
    let corpus: Value = serde_json::from_slice(corpus).map_err(|_| Error::InvalidDocument)?;
    // All original record values were checked by the existing native consent
    // owner. Preserve this exact historical set, including revocations.
    // Native wrapper consent records follow participant order; the auxiliary
    // canonical corpus uses effective-time/ID order. Compare exact record values
    // with multiplicity without rewriting either original input array.
    for (source, target) in [
        ("participant_records", "participants"),
        ("consent_records", "consents"),
        ("revocation_records", "revocations"),
    ] {
        check(ordered_records(&consent[source])? == ordered_records(&corpus[target])?)?;
    }
    for (records, hashes) in [
        ("participant_records", "participant_record_sha256"),
        ("consent_records", "consent_record_sha256"),
    ] {
        let mut actual = array(&consent[records])?
            .iter()
            .map(|record| text(&record[hashes]))
            .collect::<Result<Vec<_>, _>>()?;
        actual.sort_unstable();
        check(
            serde_json::to_value(actual).map_err(|_| Error::InvalidDocument)? == consent[hashes],
        )?;
    }
    for row in &inventory.channels {
        check(
            row.metadata.privacy_label_sha256 == text(&record["privacySHA256"])?
                && row.metadata.homewalk_consent_receipt_sha256
                    == text(&context["consentReceiptSHA256"])?,
        )?;
    }
    Ok(())
}

fn ordered_records(value: &Value) -> Result<Vec<Vec<u8>>, Error> {
    let mut records = array(value)?
        .iter()
        .map(canonical)
        .collect::<Result<Vec<_>, _>>()?;
    records.sort_unstable();
    Ok(records)
}

pub(super) fn embedded(
    view: &View<'_, '_>,
    record: &Value,
    field: &str,
    hash_field: &str,
    derivation: &str,
    context_hash: &str,
    maximum_bytes: usize,
) -> Result<Value, Error> {
    let encoded = text(&record[field])?;
    if encoded.len() > maximum_bytes.div_ceil(3) * 4 {
        return Err(Error::ResourceLimit);
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| Error::InvalidDocument)?;
    if bytes.len() > maximum_bytes {
        return Err(Error::ResourceLimit);
    }
    check(!bytes.is_empty() && STANDARD.encode(&bytes) == encoded)?;
    let hash = text(&record[hash_field])?;
    check(sha(&bytes) == hash)?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidDocument)?;
    check(canonical(&value)? == bytes)?;
    let (row, original) = view.by_hash(hash)?;
    check(original == bytes && row["role"] == "CAPTURE_DIAGNOSTIC")?;
    view.check_attachment(row, derivation, &[context_hash, hash], &[context_hash])?;
    Ok(value)
}
