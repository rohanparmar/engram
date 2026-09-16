//! Reconstruct every bounded source group through the existing exact attachment owner.

use super::{archive::View, canonical, check, sha, text, Error};
use engram_core::homewalk_app_inventory::AppInventoryDocument;
use serde_json::json;
use std::collections::BTreeSet;

impl View<'_, '_> {
    pub(super) fn check_source_lineage(
        &self,
        inventory: &AppInventoryDocument,
    ) -> Result<(Vec<String>, usize), Error> {
        let mut roots: Vec<_> = inventory
            .original_files
            .iter()
            .map(|row| row.original_sha256.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut expected = BTreeSet::new();
        let mut level = 0_u64;
        while roots.len() > 128 {
            let mut next = BTreeSet::new();
            for batch in roots.chunks(128) {
                let wire = canonical(&json!({
                    "schema_version":"homewalk.source-lineage-group/v1",
                    "source_profile":self.source_profile(),
                    "session_id":inventory.session_id,
                    "level":level,
                    "input_sha256":batch,
                    "independent_evidence_root":false
                }))?;
                let hash = sha(&wire);
                let (row, body) = self.by_hash(&hash)?;
                check(row["role"] == "CAPTURE_DIAGNOSTIC" && body == wire)?;
                let inputs = batch.iter().map(String::as_str).collect::<Vec<_>>();
                self.check_attachment(row, "COMPLETE_SOURCE_LINEAGE_GROUP", &inputs, &inputs)?;
                check(expected.insert(hash.clone()) && next.insert(hash))?;
            }
            roots = next.into_iter().collect();
            level += 1;
        }
        check(inventory.source_lineage_sha256.as_ref() == Some(&roots))?;
        let mut actual = BTreeSet::new();
        for row in self.artifacts.values() {
            if self.attachment(row)?["derivation"] == "COMPLETE_SOURCE_LINEAGE_GROUP" {
                check(actual.insert(text(&row["sha256"])?.to_owned()))?;
            }
        }
        check(actual == expected)?;
        Ok((roots, expected.len()))
    }
}
