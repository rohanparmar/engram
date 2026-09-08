"""Independent reconstruction-path audit; real PostgreSQL remains required."""

from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[2]
MAPPING = ROOT / "services/hub/tests/homewalk/native_mapping.rs"
COLD = ROOT / "services/hub/tests/homewalk/native_mapping/proposed_claims/multiselector/cold_owner"


class ColdOwnerContract(unittest.TestCase):
    def test_cold_path_has_no_admission_registration_or_indexing(self):
        raw = (COLD / "reconstruct.rs").read_text()
        for forbidden in (
            ".enroll(",
            "receiver_with_policy(",
            "register_exact(",
            "index_mcap(",
            "append_",
            "admit_",
            ".issue(",
            "prepare(",
            "prepare_with(",
            "model_binding(",
            "indexed_catalog(",
        ):
            with self.subTest(forbidden=forbidden):
                self.assertNotIn(forbidden, raw)
        for constructor in (
            "CurrentConsentJournal::open_receiver(",
            "SiteMcapCatalog::with_source(",
            "LocalMcapSource::new(",
            "NativeIdentityMappingOwner::from_trusted_local(",
            "NativeImportOwner::from_local_sources(",
            "fixture::reopen(",
            "CapabilitySecret::from_header(",
        ):
            self.assertIn(constructor, raw)

    def test_extracted_recipes_remain_pure_and_exactly_bounded(self):
        raw = MAPPING.read_text()
        context = raw.split("fn model_context(", 1)[1].split("\n}\n", 1)[0]
        limits = raw.split("fn mcap_index_limits(", 1)[1].split("\n}\n", 1)[0]
        for recipe in (context, limits):
            self.assertNotIn(".await", recipe)
            self.assertNotIn(".register", recipe)
            self.assertNotIn(".index", recipe)
        expected = {
            "max_file_bytes": "65_536",
            "max_record_bytes": "65_536",
            "max_chunks": "16",
            "max_decoded_chunk_bytes": "65_536",
            "max_total_decoded_chunk_bytes": "65_536",
            "max_schema_records": "16",
            "max_schema_bytes": "65_536",
            "max_channel_records": "16",
            "max_message_records": "256",
            "max_message_bytes": "65_536",
            "max_metadata_records": "16",
            "max_metadata_bytes": "65_536",
            "max_string_bytes": "4096",
            "max_attachment_records": "16",
        }
        for key, value in expected.items():
            self.assertIn(f"{key}: {value},", limits)
        self.assertIn('"engram.local-model-registrar/v1"', context)
        self.assertIn('"local-development-only"', context)
        self.assertIn('"PRIVACY_CLASS_SENSITIVE_PERSONAL"', context)


if __name__ == "__main__":
    unittest.main()
