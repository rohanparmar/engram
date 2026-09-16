//! Bind declared source paths to exact checked archive members without opening paths.

use super::{array, check, sha, text, Error, Value};
use engram_core::homewalk_app_inventory::AppInventoryDocument;
use engram_core::homewalk_native_archive::NativeArchive;
use std::collections::BTreeMap;

pub(super) struct View<'a, 'wire> {
    pub archive: &'a NativeArchive<'wire>,
    pub manifest: &'a Value,
    pub artifacts: BTreeMap<&'a str, &'a Value>,
    pub projector_revision: &'static str,
    pub bounded: bool,
    pub inventory_attachment: Value,
}
impl<'a, 'wire> View<'a, 'wire> {
    pub const fn source_profile(&self) -> &'static str {
        if self.bounded {
            "homewalk.stopped-capture-sensor-views/v2"
        } else {
            "homewalk.stopped-capture-sensor-views/v1"
        }
    }
    pub fn original_bytes(
        &self,
        inventory: &AppInventoryDocument,
        path: &str,
    ) -> Result<&[u8], Error> {
        let row = inventory
            .original_files
            .iter()
            .find(|row| row.relative_path == path)
            .ok_or(Error::InvalidDocument)?;
        check(row.encoding == "IDENTITY")?;
        Ok(self.artifact(&row.artifact_id)?.1)
    }
    pub fn original_json(
        &self,
        inventory: &AppInventoryDocument,
        path: &str,
        maximum_bytes: usize,
    ) -> Result<Value, Error> {
        let raw = self.original_bytes(inventory, path)?;
        if raw.len() > maximum_bytes {
            return Err(Error::ResourceLimit);
        }
        let value: Value = serde_json::from_slice(raw).map_err(|_| Error::InvalidDocument)?;
        check(super::canonical(&value)? == raw)?;
        Ok(value)
    }
    pub fn new(
        archive: &'a NativeArchive<'wire>,
        manifest: &'a Value,
        projector_revision: &'static str,
        bounded: bool,
    ) -> Result<Self, Error> {
        let mut artifacts = BTreeMap::new();
        for artifact in array(&manifest["artifacts"])? {
            check(
                artifacts
                    .insert(text(&artifact["artifact_id"])?, artifact)
                    .is_none(),
            )?;
        }
        let mut view = Self {
            archive,
            manifest,
            artifacts,
            projector_revision,
            bounded,
            inventory_attachment: Value::Null,
        };
        // All attachments must name the same projector. Check the immutable
        // inventory and its sidecar once before comparing that common metadata.
        view.inventory_attachment = view.attachment(view.role("STREAM_INDEX")?.0)?;
        Ok(view)
    }
    pub fn artifact(&self, id: &str) -> Result<(&Value, &[u8]), Error> {
        let artifact = *self.artifacts.get(id).ok_or(Error::InvalidDocument)?;
        check(
            artifact["stream_id"].is_null()
                && artifact["privacy_label"] == "RESTRICTED"
                && artifact["applicability"] == "APPLICABLE"
                && artifact["degraded_state"].is_null(),
        )?;
        let hash = text(&artifact["sha256"])?;
        let body = if artifact["role"] == "EVIDENCE_LOG" {
            let path = format!("evidence/streams/{hash}.mcap");
            let entry = self
                .archive
                .index()
                .entry_by_path(&path)
                .ok_or(Error::InvalidDocument)?;
            check(entry.artifact_id().is_none())?;
            self.archive
                .member_by_path(&path)
                .ok_or(Error::InvalidDocument)?
                .decoded_bytes()
        } else {
            self.archive
                .member_by_artifact_id(id)
                .map_err(|_| Error::InvalidDocument)?
                .ok_or(Error::InvalidDocument)?
                .decoded_bytes()
        };
        check(sha(body) == hash && artifact["size_bytes"].as_u64() == Some(body.len() as u64))?;
        Ok((artifact, body))
    }
    pub fn role(&self, role: &str) -> Result<(&Value, &[u8]), Error> {
        let mut rows = self.artifacts.iter().filter(|(_, row)| row["role"] == role);
        let (id, _) = rows.next().ok_or(Error::InvalidDocument)?;
        check(rows.next().is_none())?;
        self.artifact(id)
    }
    pub fn inventory_bytes(&self) -> Result<&[u8], Error> {
        let extensions = &self.manifest["extensions"];
        check(
            extensions["x-homewalk-source-profile"] == self.source_profile()
                && extensions["x-homewalk-system-model-identity"]
                    == "OPAQUE_PLATFORM_CHECKPOINTS_IN_ACQUISITION_SOURCE"
                && extensions["x-homewalk-world-valid-time"]
                    == "NOT_INFERRED_FROM_CAPTURE_RECORD_TIME",
        )?;
        let (row, body) = self.role("STREAM_INDEX")?;
        check(row["sha256"] == extensions["x-homewalk-source-inventory-sha256"])?;
        Ok(body)
    }
    pub fn check_inventory(&self, inventory: &AppInventoryDocument) -> Result<usize, Error> {
        check(self.manifest["session_id"] == inventory.session_id)?;
        let (row, _) = self.role("EVIDENCE_LOG")?;
        check(
            row["artifact_id"] == inventory.mcap_artifact_id
                && row["sha256"] == inventory.mcap_sha256
                && row["size_bytes"].as_u64() == Some(inventory.mcap_size_bytes),
        )?;
        for original in &inventory.original_files {
            let (row, body) = self.artifact(&original.artifact_id)?;
            check(sha(body) == original.stored_sha256)?;
            if original.encoding == "IDENTITY" {
                check(
                    body.len() as u64 == original.original_size_bytes
                        && sha(body) == original.original_sha256,
                )?;
                // Native aliases of the complete MCAP share its single artifact.
                check(
                    row["role"]
                        == if original.original_sha256 == inventory.mcap_sha256 {
                            "EVIDENCE_LOG"
                        } else {
                            "CAPTURE_DIAGNOSTIC"
                        },
                )?;
                self.check_attachment(
                    row,
                    "IMMUTABLE_SOURCE_ATTACHMENT",
                    &[&original.original_sha256],
                    &[],
                )?;
            } else {
                let encoded: Value =
                    serde_json::from_slice(body).map_err(|_| Error::InvalidDocument)?;
                check(
                    encoded
                        == serde_json::json!({"schema_version":"homewalk.empty-source-bytes/v1", "encoding":"BASE64", "original_size_bytes":0, "original_sha256":original.original_sha256, "bytes":""}),
                )?;
                check(super::canonical(&encoded)? == body && row["role"] == "CAPTURE_DIAGNOSTIC")?;
                self.check_attachment(
                    row,
                    "LOSSLESS_EMPTY_SOURCE_ENCODING",
                    &[&original.original_sha256],
                    &[&original.original_sha256],
                )?;
            }
        }
        let (roots, lineage_groups) = if self.bounded {
            self.check_source_lineage(inventory)?
        } else {
            (
                inventory
                    .original_files
                    .iter()
                    .map(|row| row.original_sha256.clone())
                    .collect(),
                0,
            )
        };
        let hashes = roots.iter().map(String::as_str).collect::<Vec<_>>();
        self.check_attachment(
            self.role("STREAM_INDEX")?.0,
            "VERIFIED_COMPLETE_SOURCE_INVENTORY",
            &hashes,
            &hashes,
        )?;
        Ok(lineage_groups)
    }
}
