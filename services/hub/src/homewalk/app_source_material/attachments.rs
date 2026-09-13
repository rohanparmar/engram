//! Exact primary/sidecar provenance, including original and extracted input sets.

use super::{archive::View, canonical, check, digest, joined, sha, text, Error, Value};
use engram_core::homewalk_native_index::EntryKind;
use serde_json::json;
use std::collections::BTreeSet;
use std::fmt::Write as _;

impl View<'_, '_> {
    pub(super) fn attachment(&self, row: &Value) -> Result<Value, Error> {
        let hash = text(&row["artifact_manifest_sha256"])?;
        digest(hash)?;
        let path = format!("artifacts/sha256/{}/{hash}", &hash[..2]);
        let body = self
            .archive
            .member_by_path(&path)
            .ok_or(Error::InvalidDocument)?
            .decoded_bytes();
        if body.len() > 65_536 {
            return Err(Error::ResourceLimit);
        }
        let value: Value = serde_json::from_slice(body).map_err(|_| Error::InvalidDocument)?;
        check(canonical(&value)? == body && sha(body) == hash)?;
        let scope = text(&self.manifest["session_id"])?
            .split(':')
            .nth(3)
            .ok_or(Error::InvalidDocument)?;
        let id = format!(
            "hw:v2:artifact:{scope}:{}",
            &joined(&["attachment-manifest", hash])[..32]
        );
        let entry = self
            .archive
            .index()
            .entry_by_artifact_id(&id)
            .map_err(|_| Error::InvalidDocument)?
            .ok_or(Error::InvalidDocument)?;
        check(
            entry.path() == path
                && entry.kind() == EntryKind::Artifact
                && entry.media_type() == "application/json"
                && entry.privacy_label() == "RESTRICTED"
                && entry.applicability() == "APPLICABLE"
                && entry.degraded_state().is_none()
                && entry.compression() == "STORE"
                && entry.parent_sha256() == [text(&row["sha256"])?],
        )?;
        Ok(value)
    }
    pub(super) fn check_attachment(
        &self,
        row: &Value,
        derivation: &str,
        inputs: &[&str],
        parents: &[&str],
    ) -> Result<(), Error> {
        let metadata = self.attachment(row)?;
        let common = self.attachment(self.role("STREAM_INDEX")?.0)?;
        let build = &metadata["build"];
        let runtime = &metadata["runtime_manifest"];
        check_build(build, Some(self.projector_revision))?;
        check(
            runtime
                == &json!({"schema_version":"homewalk.package-projection-runtime/v1",
            "implementation":"FOUNDATION_CANONICAL_JSON_AND_VERIFIED_MCAP_SNAPSHOT", "profile":"homewalk.stopped-capture-sensor-views/v1",
            "operating_system":text(&runtime["operating_system"])?, "bundle_identifier":text(&runtime["bundle_identifier"])?,
            "compiler_identity":"RECORDED_IN_SEPARATE_BUILD_QUALIFICATION"})
                && !text(&runtime["operating_system"])?.is_empty()
                && !text(&runtime["bundle_identifier"])?.is_empty(),
        )?;
        let checkpoint = json!({"schema_version":"homewalk.package-projection-checkpoint/v1", "model_use":"NONE", "checkpoint_identity":"NOT_APPLICABLE"});
        let parents = parents.iter().copied().collect::<BTreeSet<_>>();
        let inputs = inputs.iter().copied().collect::<BTreeSet<_>>();
        for hash in parents.iter().chain(&inputs) {
            digest(hash)?;
        }
        check(
            metadata
                == json!({"schema_version":"homewalk.capture-attachment-manifest/v1", "session_id":self.manifest["session_id"],
            "artifact_id":row["artifact_id"], "sha256":row["sha256"], "size_bytes":row["size_bytes"], "derivation":derivation,
            "input_sha256":inputs, "build":build, "runtime_manifest":runtime, "runtime_manifest_sha256":sha(&canonical(runtime)?),
            "checkpoint_manifest":checkpoint, "checkpoint_manifest_sha256":sha(&canonical(&checkpoint)?),
            "original_acquisition_source_sha256":self.manifest["extensions"]["x-homewalk-acquisition-source-sha256"],
            "parent_lineage_sha256":parents, "privacy_label":"RESTRICTED"})
                && metadata["build"] == common["build"]
                && metadata["runtime_manifest"] == common["runtime_manifest"]
                && row["parent_artifact_sha256"] == json!(parents),
        )?;
        let id = text(&row["artifact_id"])?;
        let session = text(&self.manifest["session_id"])?;
        let scope = session.split(':').nth(3).ok_or(Error::InvalidDocument)?;
        let primary = joined(&[
            "homewalk.stopped-capture-sensor-views/v1",
            session,
            text(&row["role"])?,
            "",
            text(&row["sha256"])?,
        ]);
        check(id == format!("hw:v2:artifact:{scope}:{}", &primary[..32]))?;
        let path = if row["role"] == "EVIDENCE_LOG" {
            format!("evidence/streams/{}.mcap", text(&row["sha256"])?)
        } else {
            let hash = text(&row["sha256"])?;
            format!("artifacts/sha256/{}/{hash}", &hash[..2])
        };
        let entry = self
            .archive
            .index()
            .entries()
            .iter()
            .find(|entry| entry.path() == path)
            .ok_or(Error::InvalidDocument)?;
        check(
            entry.privacy_label() == "RESTRICTED"
                && entry.applicability() == "APPLICABLE"
                && entry.degraded_state().is_none()
                && entry.compression() == "STORE"
                && if row["role"] == "EVIDENCE_LOG" {
                    entry.kind() == EntryKind::EvidenceLog
                        && entry.media_type() == "application/x-mcap"
                        && entry.artifact_id().is_none()
                } else {
                    entry.kind() == EntryKind::Artifact
                        && entry.media_type() == "application/octet-stream"
                        && entry.artifact_id() == Some(id)
                }
                && entry
                    .parent_sha256()
                    .iter()
                    .map(String::as_str)
                    .collect::<BTreeSet<_>>()
                    == parents,
        )?;
        Ok(())
    }
    pub(super) fn check_index_closure(&self, content_root: &[u8]) -> Result<(), Error> {
        let mut expected = BTreeSet::new();
        for row in self.artifacts.values() {
            let primary = text(&row["sha256"])?;
            let path = if row["role"] == "EVIDENCE_LOG" {
                format!("evidence/streams/{primary}.mcap")
            } else {
                format!("artifacts/sha256/{}/{primary}", &primary[..2])
            };
            let sidecar = text(&row["artifact_manifest_sha256"])?;
            check(
                expected.insert(path)
                    && expected.insert(format!("artifacts/sha256/{}/{sidecar}", &sidecar[..2])),
            )?;
        }
        let mut root = String::with_capacity(content_root.len() * 2);
        for byte in content_root {
            write!(root, "{byte:02x}").map_err(|_| Error::InvalidDocument)?;
        }
        let final_wire = canonical(&json!({"content_root_sha256":root,"status":"PASS"}))?;
        let final_path = format!("receipts/{}.json", sha(&final_wire));
        for (path, kind, parent) in [
            (
                "manifest/session.json",
                EntryKind::SessionManifest,
                text(&self.manifest["extensions"]["x-homewalk-source-inventory-sha256"])?,
            ),
            (
                final_path.as_str(),
                EntryKind::Receipt,
                text(&self.manifest["parent_receipt_sha256"])?,
            ),
        ] {
            check(expected.insert(path.into()))?;
            let entry = self
                .archive
                .index()
                .entry_by_path(path)
                .ok_or(Error::InvalidDocument)?;
            check(
                entry.kind() == kind
                    && entry.media_type() == "application/json"
                    && entry.artifact_id().is_none()
                    && entry.privacy_label() == "RESTRICTED"
                    && entry.applicability() == "DEGRADED"
                    && entry.degraded_state() == self.manifest["degraded_state"].as_str()
                    && entry.compression() == "DEFLATE_FIXED_V1"
                    && entry.parent_sha256() == [parent],
            )?;
        }
        check(
            self.archive
                .member_by_path(&final_path)
                .ok_or(Error::InvalidDocument)?
                .decoded_bytes()
                == final_wire
                && self
                    .archive
                    .index()
                    .entries()
                    .iter()
                    .map(|entry| entry.path().to_owned())
                    .collect::<BTreeSet<_>>()
                    == expected,
        )
    }
    pub(super) fn by_hash(&self, hash: &str) -> Result<(&Value, &[u8]), Error> {
        let mut rows = self
            .artifacts
            .iter()
            .filter(|(_, row)| row["sha256"] == hash);
        let (id, _) = rows.next().ok_or(Error::InvalidDocument)?;
        check(rows.next().is_none())?;
        self.artifact(id)
    }
    pub(super) fn check_rgb_bytes(
        &self,
        protobuf: &[u8],
        pixels: &[u8],
        witness: &Value,
    ) -> Result<(), Error> {
        let mcap = text(&witness["mcap_sha256"])?;
        let protobuf_sha = sha(protobuf);
        let pixels_sha = sha(pixels);
        let witness_wire = canonical(witness)?;
        for (bytes, derivation, inputs, parents) in [
            (
                protobuf,
                "EXACT_FIRST_APPLICABLE_RGB_PROTOBUF",
                vec![mcap],
                vec![mcap],
            ),
            (
                pixels,
                "EXACT_RGB_PAYLOAD_FIELD_7",
                vec![mcap, &protobuf_sha],
                vec![protobuf_sha.as_str()],
            ),
            (
                witness_wire.as_slice(),
                "EXACT_RGB_EXTRACTION_BINDING",
                vec![mcap, &protobuf_sha, &pixels_sha],
                vec![protobuf_sha.as_str(), &pixels_sha],
            ),
        ] {
            let (row, original) = self.by_hash(&sha(bytes))?;
            check(original == bytes && row["role"] == "CAPTURE_DIAGNOSTIC")?;
            self.check_attachment(row, derivation, &inputs, &parents)?;
        }
        Ok(())
    }
}

pub(super) fn check_build(build: &Value, projector_revision: Option<&str>) -> Result<(), Error> {
    let revision = text(&build["vcsRevision"])?;
    check(
        revision.len() == 40
            && revision
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
    )?;
    if let Some(expected) = projector_revision {
        check(revision == expected)?;
    }
    check(
        build
            == &json!({"schemaVersion":"1.0.0", "sourceCommitDomain":"homewalk-source-commit-v1",
        "vcsAlgorithm":"GIT_SHA1", "vcsRevision":revision, "sourceTreeState":"CLEAN",
        "sourceCommitSHA256":joined(&["homewalk-source-commit-v1", revision])}),
    )
}
