#!/usr/bin/env python3
"""Pin the additive MCAP evidence-catalog schema contract."""

from __future__ import annotations

from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0009_mcap_evidence_catalog.sql"


class McapCatalogSchemaContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = MIGRATION.read_text(encoding="utf-8")

    def test_catalog_preserves_replayable_index_facts_without_payload_blobs(self) -> None:
        for table in (
            "mcap_catalogs",
            "mcap_schemas",
            "mcap_channels",
            "mcap_messages",
            "mcap_metadata_records",
            "event_mcap_evidence_references",
        ):
            self.assertIn(f"CREATE TABLE engram.{table}", self.source)

        for exact_fact in (
            "record_ordinal numeric(20, 0)",
            "message_ordinal numeric(20, 0)",
            "channel_message_ordinal numeric(20, 0)",
            "log_time_ns numeric(20, 0)",
            "publish_time_ns numeric(20, 0)",
            "data_byte_sha256 bytea",
            "evidence_kind engram.evidence_kind",
            "file_bytes numeric(20, 0)",
            "content_sha256 bytea",
            "catalog_sha256 bytea",
            "locator_kind text",
            "local_root_id text",
            "relative_path text",
            "endpoint_origin text",
            "bucket text",
            "object_key text",
            "selector_profile text",
            "schema_count numeric(20, 0)",
            "channel_count numeric(20, 0)",
            "message_count numeric(20, 0)",
            "metadata_count numeric(20, 0)",
            "reference_ordinal integer",
            "time_start_ns numeric(20, 0)",
            "time_end_exclusive_ns numeric(20, 0)",
            "frame_start numeric(20, 0)",
            "frame_end_exclusive numeric(20, 0)",
        ):
            self.assertIn(exact_fact, self.source)

        self.assertNotRegex(self.source, re.compile(r"\b(message|schema)_data\s+bytea\b"))
        self.assertNotRegex(
            self.source,
            re.compile(r"\b(?:uri|url|credential|bearer_token)\s+[a-z]", re.IGNORECASE),
        )

    def test_catalog_is_scoped_immutable_and_fail_closed(self) -> None:
        for table in (
            "mcap_catalogs",
            "mcap_schemas",
            "mcap_channels",
            "mcap_messages",
            "mcap_metadata_records",
            "event_mcap_evidence_references",
        ):
            self.assertIn(f"ALTER TABLE engram.{table} ENABLE ROW LEVEL SECURITY", self.source)
            self.assertIn(f"ALTER TABLE engram.{table} FORCE ROW LEVEL SECURITY", self.source)

        self.assertIn("engram.context_matches(tenant_id, site_id, purpose_scope)", self.source)
        self.assertIn("EXECUTE FUNCTION engram.reject_immutable_mutation()", self.source)
        self.assertIn("REFERENCES engram.evidence_objects", self.source)
        self.assertIn("REFERENCES engram.event_admission_records", self.source)
        self.assertIn("CREATE FUNCTION engram.require_complete_mcap_catalog()", self.source)
        self.assertEqual(self.source.count("DEFERRABLE INITIALLY DEFERRED"), 5)
        for child_suffix in ("schema", "channel", "message", "metadata"):
            self.assertIn(
                f"require_complete_mcap_catalog_after_{child_suffix}", self.source
            )
        self.assertIn("CHECK (selector_profile = 'mcap-log-time-channel-order-half-open-v0')", self.source)
        self.assertIn("CHECK (channel_id BETWEEN 0 AND 65535)", self.source)
        self.assertIn("CHECK (time_mode IN ('ALL', 'POINT', 'HALF_OPEN'))", self.source)
        self.assertIn("CHECK (reference_ordinal BETWEEN 0 AND 255)", self.source)


if __name__ == "__main__":
    unittest.main()
