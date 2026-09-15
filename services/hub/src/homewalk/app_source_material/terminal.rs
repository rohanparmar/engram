//! Recorded stop/terminal receipts correlated with the complete original MCAP.

use super::{
    archive::View,
    check,
    controls::{closed, milliseconds, recorded_time, sorted_digests},
    digest, sha, text, Error, Value,
};
use engram_core::homewalk_app_inventory::{
    verify_app_checkpoint_journal, verify_bounded_app_checkpoint_journal, AppInventoryDocument,
};
use engram_mcap_adapter::RawMcapIndex;

pub(super) fn verify(
    view: &View<'_, '_>,
    inventory: &AppInventoryDocument,
    index: &RawMcapIndex,
    lineage_groups: usize,
) -> Result<(), Error> {
    let terminal = view.original_json(inventory, "capture.terminal.json", 2 * 1_048_576)?;
    envelope(&terminal, &inventory.session_id)?;
    let acquisition = view.original_json(inventory, "capture.acquisition-source.json", 131_072)?;
    let stop = view.original_json(inventory, "capture.stopped-boundary.json", 16_384)?;
    shape(&stop, "schemaVersion sessionID acquisitionSourceSHA256 producerQuiescedObservedAtUnixMilliseconds timeSemantics parentStartReceiptSHA256 receiptSHA256", "")?;
    check(
        stop["schemaVersion"] == "homewalk.capture-stopped-boundary/v1"
            && stop["sessionID"] == inventory.session_id
            && stop["acquisitionSourceSHA256"] == acquisition["sourceSHA256"]
            && stop["timeSemantics"] == "PRODUCERS_QUIESCED_BEFORE_MCAP_FINALIZATION"
            && stop["parentStartReceiptSHA256"] == terminal["startReceipt"]["receiptSHA256"]
            && milliseconds(&stop["producerQuiescedObservedAtUnixMilliseconds"])?
                >= milliseconds(&acquisition["source"]["observedAtUnixMilliseconds"])?
            && view.manifest["parent_receipt_sha256"] == terminal["receiptSHA256"],
    )?;
    recorded_time(
        &view.manifest["closed_at_utc"],
        &stop["producerQuiescedObservedAtUnixMilliseconds"],
    )?;
    receipt(&stop, "", "schemaVersion sessionID acquisitionSourceSHA256 producerQuiescedObservedAtUnixMilliseconds timeSemantics parentStartReceiptSHA256", &[])?;
    mcap(&terminal, inventory, index)?;
    let verify_journal = if view.bounded {
        verify_bounded_app_checkpoint_journal
    } else {
        verify_app_checkpoint_journal
    };
    verify_journal(
        view.original_bytes(inventory, "capture.checkpoints")?,
        view.artifact(&inventory.mcap_artifact_id)?.1,
        &digest(text(&terminal["mcapCloseReceipt"]["contentChainSHA256"])?)?,
        64 * 1_048_576,
        1_000_000,
    )
    .map_err(super::inventory_error)?;
    // Source aliases share one primary. Embedded privacy/consent, inventory and
    // the three verified RGB extraction artifacts and every checked bounded
    // lineage group are the only added primaries.
    let originals: std::collections::BTreeSet<_> = inventory
        .original_files
        .iter()
        .map(|row| &row.artifact_id)
        .collect();
    check(view.artifacts.len() == originals.len() + 6 + lineage_groups)
}

fn envelope(terminal: &Value, session: &str) -> Result<(), Error> {
    shape(terminal, "schemaVersion sessionID consentReceiptSHA256 startReceipt finishReceipt backpressureFinalizationReceipt mcapCloseReceipt mcapVerificationReceipt clockSegmentReceiptSHA256s persistenceState receiptSHA256",
        "producerStartIntentReceiptSHA256 producerStartReceiptSHA256 producerFinishReceiptSHA256 producerStartAbortReceiptSHA256 captureHealthHistoryBindingSHA256")?;
    check(
        terminal["schemaVersion"] == "1.0.0"
            && terminal["sessionID"] == session
            && terminal["persistenceState"] == "DURABLE_SEALED_TERMINAL",
    )?;
    let clocks = sorted_digests(&terminal["clockSegmentReceiptSHA256s"])?;
    let mut clock_set = vec!["homewalk-live-clock-segment-set-v1".to_owned()];
    clock_set.extend(clocks.into_iter().map(str::to_owned));
    let clock_set = hashed(&clock_set);
    let tail = producer_tail(terminal)?;
    let start = &terminal["startReceipt"];
    let finish = &terminal["finishReceipt"];
    shape(start, "schemaVersion status sessionID consentReceiptSHA256 receiptSHA256", "producerStartIntentReceiptSHA256 producerStartReceiptSHA256 producerStartAbortReceiptSHA256")?;
    shape(finish, "schemaVersion status sessionID consentReceiptSHA256 parentStartReceiptSHA256 framesObserved finalizationReceiptSHA256 receiptSHA256", "captureHealthHistoryBindingSHA256")?;
    check(
        start["status"] == "STARTED"
            && finish["status"] == "FINISHED"
            && finish["framesObserved"].is_u64()
            && finish["parentStartReceiptSHA256"] == start["receiptSHA256"],
    )?;
    for field in [
        "producerStartIntentReceiptSHA256",
        "producerStartReceiptSHA256",
        "producerStartAbortReceiptSHA256",
    ] {
        check(start.get(field) == terminal.get(field))?;
    }
    let mut start_tail = Vec::new();
    if start.get("producerStartIntentReceiptSHA256").is_some()
        || start.get("producerStartAbortReceiptSHA256").is_some()
    {
        for field in [
            "producerStartIntentReceiptSHA256",
            "producerStartReceiptSHA256",
            "producerStartAbortReceiptSHA256",
        ] {
            start_tail.push(optional(start, field)?.unwrap_or("").to_owned());
        }
    } else if let Some(value) = optional(start, "producerStartReceiptSHA256")? {
        start_tail.push(value.to_owned());
    }
    receipt(
        start,
        "",
        "schemaVersion status sessionID consentReceiptSHA256",
        &start_tail,
    )?;
    let finish_tail = optional(finish, "captureHealthHistoryBindingSHA256")?
        .map(str::to_owned)
        .into_iter()
        .collect::<Vec<_>>();
    receipt(finish, "", "schemaVersion status sessionID consentReceiptSHA256 parentStartReceiptSHA256 framesObserved finalizationReceiptSHA256", &finish_tail)?;
    let mut envelope = vec![
        "homewalk-live-terminal-envelope-v1".to_owned(),
        session.to_owned(),
        text(&terminal["consentReceiptSHA256"])?.to_owned(),
    ];
    for field in [
        "startReceipt",
        "finishReceipt",
        "backpressureFinalizationReceipt",
        "mcapCloseReceipt",
        "mcapVerificationReceipt",
    ] {
        let row = &terminal[field];
        check(row["sessionID"] == session && row["schemaVersion"] == "1.0.0")?;
        digest(text(&row["receiptSHA256"])?)?;
        envelope.push(text(&row["receiptSHA256"])?.to_owned());
    }
    envelope.extend([clock_set.clone(), "DURABLE_SEALED_TERMINAL".into()]);
    envelope.extend(tail.clone());
    check(terminal["receiptSHA256"] == hashed(&envelope))?;
    let mut finalization = vec![
        "homewalk-live-finalization-v2".to_owned(),
        session.to_owned(),
        text(&terminal["consentReceiptSHA256"])?.to_owned(),
    ];
    for field in [
        "startReceipt",
        "backpressureFinalizationReceipt",
        "mcapCloseReceipt",
        "mcapVerificationReceipt",
    ] {
        finalization.push(text(&terminal[field]["receiptSHA256"])?.to_owned());
    }
    finalization.extend([
        text(&terminal["mcapCloseReceipt"]["artifactSHA256"])?.to_owned(),
        clock_set,
        scalar(&finish["framesObserved"])?,
        scalar(&terminal["mcapCloseReceipt"]["messageCount"])?,
    ]);
    finalization.extend(tail);
    check(finish["finalizationReceiptSHA256"] == hashed(&finalization))?;
    backpressure(&terminal["backpressureFinalizationReceipt"])
}

fn producer_tail(terminal: &Value) -> Result<Vec<String>, Error> {
    let intent = optional(terminal, "producerStartIntentReceiptSHA256")?;
    let start = optional(terminal, "producerStartReceiptSHA256")?;
    let finish = optional(terminal, "producerFinishReceiptSHA256")?;
    let abort = optional(terminal, "producerStartAbortReceiptSHA256")?;
    let mask = [
        intent.is_some(),
        start.is_some(),
        finish.is_some(),
        abort.is_some(),
    ];
    check(
        [
            [false, false, false, false],
            [false, true, true, false],
            [true, true, true, false],
            [true, false, false, true],
        ]
        .contains(&mask),
    )?;
    let mut tail = optional(terminal, "captureHealthHistoryBindingSHA256")?
        .map(str::to_owned)
        .into_iter()
        .collect::<Vec<_>>();
    if let Some(intent) = intent {
        tail.extend(
            [
                intent,
                start.unwrap_or(""),
                finish.unwrap_or(""),
                abort.unwrap_or(""),
            ]
            .map(str::to_owned),
        );
    } else if let (Some(start), Some(finish)) = (start, finish) {
        tail.extend([start.to_owned(), finish.to_owned()]);
    }
    Ok(tail)
}

fn backpressure(value: &Value) -> Result<(), Error> {
    shape(value, "schemaVersion sessionID configurationSHA256 operationCount durableControlEvidenceReceiptCount pendingPayloadSpoolCount pendingQueuedMessageCount queueSnapshotSHA256 persistenceState receiptSHA256", "headReceiptSHA256")?;
    check(
        value["operationCount"].is_u64()
            && value["durableControlEvidenceReceiptCount"].is_u64()
            && value["pendingPayloadSpoolCount"] == 0
            && value["pendingQueuedMessageCount"] == 0
            && value["persistenceState"] == "DURABLE_FINALIZATION_BARRIER",
    )?;
    for field in ["configurationSHA256", "queueSnapshotSHA256"] {
        digest(text(&value[field])?)?;
    }
    let mut fields = values(value, "schemaVersion sessionID configurationSHA256 operationCount durableControlEvidenceReceiptCount pendingPayloadSpoolCount pendingQueuedMessageCount")?;
    fields.push(
        optional(value, "headReceiptSHA256")?
            .unwrap_or("ROOT")
            .to_owned(),
    );
    fields.extend(values(value, "queueSnapshotSHA256 persistenceState")?);
    check(value["receiptSHA256"] == hashed(&fields))
}

fn mcap(
    terminal: &Value,
    inventory: &AppInventoryDocument,
    index: &RawMcapIndex,
) -> Result<(), Error> {
    let close = &terminal["mcapCloseReceipt"];
    let verified = &terminal["mcapVerificationReceipt"];
    shape(close, "schemaVersion sessionID privacyLabel privacyLabelSHA256 catalogSHA256 descriptorSetSHA256 capabilityReceiptSHA256 consentReceiptSHA256 catalogRegistrationReceiptSHA256 fileSizeBytes messageCount chunkCount messageStartTime messageEndTime contentChainSHA256 artifactSHA256 durability receiptSHA256", "")?;
    shape(verified, "schemaVersion sessionID catalogSHA256 descriptorSetSHA256 privacyLabelSHA256 fileSizeBytes schemaCount channelCount messageCount chunkCount messageStartTime messageEndTime artifactSHA256 receiptSHA256", "")?;
    check(
        close["privacyLabel"] == "RESTRICTED"
            && close["durability"] == "DURABLE_FILE_JOURNAL_AND_PARENT_DIRECTORIES_FSYNC",
    )?;
    for row in [
        close,
        verified,
        &terminal["startReceipt"],
        &terminal["finishReceipt"],
    ] {
        if row.get("consentReceiptSHA256").is_some() {
            check(row["consentReceiptSHA256"] == terminal["consentReceiptSHA256"])?;
        }
    }
    for row in [close, verified] {
        check(
            row["catalogSHA256"] == inventory.catalog_sha256
                && row["descriptorSetSHA256"] == inventory.descriptor_set_sha256
                && row["artifactSHA256"] == inventory.mcap_sha256
                && row["fileSizeBytes"].as_u64() == Some(index.file_bytes)
                && row["messageCount"].as_u64() == Some(index.messages.len() as u64)
                && row["chunkCount"].as_u64() == Some(index.chunk_count)
                && row["messageStartTime"].as_u64()
                    == index.messages.first().map(|message| message.log_time_ns)
                && row["messageEndTime"].as_u64()
                    == index.messages.last().map(|message| message.log_time_ns),
        )?;
    }
    check(verified["schemaCount"] == 15 && verified["channelCount"] == 15)?;
    for row in &inventory.channels {
        let metadata = &row.metadata;
        check(
            close["privacyLabelSHA256"] == metadata.privacy_label_sha256
                && verified["privacyLabelSHA256"] == metadata.privacy_label_sha256
                && close["consentReceiptSHA256"] == metadata.homewalk_consent_receipt_sha256
                && close["capabilityReceiptSHA256"] == metadata.homewalk_capability_receipt_sha256
                && close["catalogRegistrationReceiptSHA256"]
                    == metadata.homewalk_catalog_registration_receipt_sha256,
        )?;
    }
    digest(text(&close["contentChainSHA256"])?)?;
    receipt(close, "homewalk-mcap-close-receipt-v1", "sessionID privacyLabel privacyLabelSHA256 catalogSHA256 descriptorSetSHA256 capabilityReceiptSHA256 consentReceiptSHA256 catalogRegistrationReceiptSHA256 fileSizeBytes messageCount chunkCount messageStartTime messageEndTime contentChainSHA256 artifactSHA256 durability", &[])?;
    let mut verification = vec!["homewalk-mcap-verification-receipt-v1".into()];
    verification.extend(values(
        verified,
        "sessionID catalogSHA256 descriptorSetSHA256 privacyLabelSHA256",
    )?);
    verification.push(text(&close["capabilityReceiptSHA256"])?.to_owned());
    verification.extend(values(verified, "fileSizeBytes schemaCount channelCount messageCount chunkCount messageStartTime messageEndTime artifactSHA256")?);
    check(verified["receiptSHA256"] == hashed(&verification))
}

fn shape(value: &Value, required: &str, optional: &str) -> Result<(), Error> {
    closed(
        value,
        &required.split_whitespace().collect::<Vec<_>>(),
        &optional.split_whitespace().collect::<Vec<_>>(),
    )
}
fn optional<'a>(value: &'a Value, field: &str) -> Result<Option<&'a str>, Error> {
    value
        .get(field)
        .map(|value| {
            let value = text(value)?;
            digest(value)?;
            Ok(value)
        })
        .transpose()
}
fn scalar(value: &Value) -> Result<String, Error> {
    if let Some(value) = value.as_str() {
        Ok(value.to_owned())
    } else {
        value
            .as_u64()
            .map(|value| value.to_string())
            .ok_or(Error::InvalidDocument)
    }
}
fn values(value: &Value, fields: &str) -> Result<Vec<String>, Error> {
    fields
        .split_whitespace()
        .map(|field| scalar(&value[field]))
        .collect()
}
fn hashed(fields: &[String]) -> String {
    sha(fields.join("\u{1f}").as_bytes())
}
fn receipt(value: &Value, domain: &str, fields: &str, tail: &[String]) -> Result<(), Error> {
    let mut preimage = if domain.is_empty() {
        Vec::new()
    } else {
        vec![domain.to_owned()]
    };
    preimage.extend(values(value, fields)?);
    preimage.extend_from_slice(tail);
    check(value["receiptSHA256"] == hashed(&preimage))
}
