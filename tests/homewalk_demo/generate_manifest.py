#!/usr/bin/env python3
"""Mechanically refresh file identities, without rewriting source history."""

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "specs/homewalk-demo/v1/manifest.json"
ADDITIONS = (
    "db/migrations/0036_homewalk_current_consent.sql",
    "services/hub/src/homewalk/consent.rs",
    "services/hub/src/homewalk/consent/checks.rs",
    "services/hub/src/homewalk/consent/bridge.rs",
    "services/hub/src/homewalk/consent/updates.rs",
    "services/hub/src/homewalk/consent/journal.rs",
    "services/hub/src/homewalk/consent/sources.rs",
    "services/hub/src/homewalk/consent/validation.rs",
    "services/hub/src/homewalk/consent/wire.rs",
    "services/hub/tests/homewalk_current_consent.rs",
    "services/hub/tests/homewalk/current_consent_setup.rs",
    "services/hub/tests/homewalk/current_consent_fixture.rs",
    "services/hub/tests/homewalk/current_consent_transactions.rs",
    "services/hub/tests/homewalk/current_consent_lifecycle.rs",
    "services/hub/tests/homewalk/current_consent_expiry.rs",
    "services/hub/tests/homewalk/current_consent_tickets.rs",
    "specs/homewalk-demo/v1/current-consent-owner.md",
    "specs/homewalk-demo/v1/fixtures/current-consent-profile.json",
    "specs/homewalk-demo/v1/fixtures/current-consent.json",
    "specs/homewalk-demo/v1/fixtures/current-consent-negatives.json",
    "specs/homewalk-demo/v1/fixtures/current-consent-lifecycle.json",
    "tests/homewalk_demo/generate_current_consent.py",
    "tests/homewalk_demo/current_consent_postgres.sh",
    "config/schema/homewalk-package-receipts-v1.schema.json",
    "crates/engram-core/src/homewalk_native_seal.rs",
    "crates/engram-core/src/homewalk_native_seal/wire.rs",
    "crates/engram-core/tests/homewalk_native_seal.rs",
    "specs/homewalk-demo/v1/native-package-receipts.md",
    "specs/homewalk-demo/v1/fixtures/native-seal.json",
    "tests/homewalk_demo/generate_native_seal.py",
    "tests/homewalk_demo/test_native_seal.py",
    "config/schema/homewalk-native-consent-receipt-v1.schema.json",
    "config/schema/homewalk-native-export-receipt-v1.schema.json",
    "crates/engram-core/src/homewalk_native_access_receipts.rs",
    "crates/engram-core/tests/homewalk_native_access_receipts.rs",
    "specs/homewalk-demo/v1/native-access-receipts.md",
    "specs/homewalk-demo/v1/fixtures/native-access-receipts.json",
    "tests/homewalk_demo/generate_native_access_receipts.py",
    "tests/homewalk_demo/test_native_access_receipts.py",
    "config/schema/homewalk-consent-corpus-v1.schema.json",
    "crates/engram-core/src/homewalk_native_consent.rs",
    "crates/engram-core/src/homewalk_native_consent/wire.rs",
    "crates/engram-core/tests/homewalk_native_consent.rs",
    "specs/homewalk-demo/v1/native-consent-corpus.md",
    "specs/homewalk-demo/v1/native-consent-sources.json",
    "specs/homewalk-demo/v1/fixtures/native-consent.json",
    "tests/homewalk_demo/generate_native_consent.py",
    "tests/homewalk_demo/test_native_consent.py",
    "crates/engram-core/src/homewalk_native_archive.rs",
    "crates/engram-core/src/homewalk_native_archive/container.rs",
    "crates/engram-core/src/homewalk_native_archive/literal.rs",
    "crates/engram-core/tests/homewalk_native_archive.rs",
    "specs/homewalk-demo/v1/native-archive.md",
    "specs/homewalk-demo/v1/fixtures/native-archive.json",
    "tests/homewalk_demo/generate_native_archive.py",
    "tests/homewalk_demo/test_native_archive.py",
    "config/schema/homewalk-tree-verification-document-v1.schema.json",
    "specs/homewalk-demo/v1/native-tree-verification.md",
    "specs/homewalk-demo/v1/fixtures/native-tree.json",
    "crates/engram-core/src/homewalk_native_tree.rs",
    "crates/engram-core/src/homewalk_native_tree/json.rs",
    "crates/engram-core/src/homewalk_native_tree/wire.rs",
    "crates/engram-core/tests/homewalk_native_tree.rs",
    "tests/homewalk_demo/generate_native_tree.py",
    "tests/homewalk_demo/test_native_tree.py",
    "crates/engram-core/src/homewalk_native_json.rs",
    "crates/engram-core/src/homewalk_native_timestamp.rs",
    "crates/engram-core/src/homewalk_native_manifest.rs",
    "crates/engram-core/src/homewalk_native_manifest/validation.rs",
    "crates/engram-core/tests/homewalk_native_manifest.rs",
    "specs/homewalk-demo/v1/native-manifest.md",
    "specs/homewalk-demo/v1/native-manifest-inputs.json",
    "specs/homewalk-demo/v1/manifest-validation-receipt-v1.schema.json",
    "specs/homewalk-demo/v1/fixtures/native-manifest.json",
    "tests/homewalk_demo/generate_native_manifest.py",
    "tests/homewalk_demo/test_native_manifest.py",
    "crates/engram-core/src/homewalk_native_index.rs",
    "specs/homewalk-demo/v1/native-index.md",
    "specs/homewalk-demo/v1/fixtures/native-package-index.base64",
    "specs/homewalk-demo/v1/fixtures/native-index-vectors.json",
    "tests/homewalk_demo/generate_native_index_vectors.py",
    "crates/engram-core/Cargo.toml",
    "crates/engram-core/src/homewalk_native_observations.rs",
    "crates/engram-core/src/homewalk_native_observations/canonical.rs",
    "crates/engram-core/tests/homewalk_native_observations.rs",
    "specs/homewalk-demo/v1/native-observations.md",
    "specs/homewalk-demo/v1/fixtures/native-observations.json",
    "tests/homewalk_demo/generate_native_observations.py",
    "tests/homewalk_demo/test_native_observations.py",
    "api/homewalk-sources-v2.openapi.yaml",
    "api/homewalk-import-v2.openapi.yaml",
    "python/engram/homewalk_review_inputs.py",
    "config/schema-registry/homewalk-review-inputs-v1-validator.json",
    "proto/engram/v1/homewalk_review_inputs.proto",
    "proto/compatibility/draft-baselines/0013-homewalk-review-inputs.binpb",
    "specs/homewalk-demo/v1/review-inputs.md",
    "specs/homewalk-demo/v1/fixtures/review-inputs.json",
    "crates/engram-core/src/homewalk_review_inputs.rs",
    "tests/homewalk_demo/generate_review_inputs.py",
    "specs/homewalk-demo/v1/fixtures/verified-responses.json",
    "proto/engram/v1/homewalk_model_binding.proto",
    "proto/compatibility/draft-baselines/0012-homewalk-model-binding.binpb",
    "config/schema-registry/homewalk-model-binding-v1-validator.json",
    "crates/engram-core/src/model_binding.rs",
    "python/engram/homewalk_model_binding.py",
    "specs/homewalk-demo/v1/model-bindings.md",
    "specs/homewalk-demo/v1/fixtures/model-bindings.json",
    "tests/homewalk_demo/generate_model_bindings.py",
    "api/homewalk-sources-v1.openapi.yaml",
    "config/schema-registry/homewalk-ingest-v1-validator.json",
    "config/schema-registry/homewalk-payloads-v1-validator.json",
    "crates/engram-core/src/homewalk_admission.rs",
    "proto/engram/v1/homewalk_ingest.proto",
    "proto/compatibility/draft-baselines/0011-homewalk-ingest-assertions.binpb",
    "crates/engram-core/src/homewalk_ingest.rs",
    "python/engram/homewalk_ingest.py",
    "specs/homewalk-demo/v1/fixtures/ingest.json",
    "tests/homewalk_demo/generate_ingest.py",
    "proto/engram/v1/homewalk_operations.proto",
    "proto/compatibility/draft-baselines/0009-homewalk-operations.binpb",
    "proto/compatibility/draft-baselines/0010-homewalk-operation-correlation.binpb",
    "api/homewalk-operations-v1.openapi.yaml",
    "crates/engram-core/src/homewalk_demo.rs",
    "crates/engram-core/src/homewalk_operations.rs",
    "python/engram/homewalk_demo.py",
    "python/engram/homewalk_operations.py",
    "specs/homewalk-demo/v1/fixtures/responses.json",
    "specs/homewalk-demo/v1/fixtures/operations.json",
    "tests/homewalk_demo/generate_responses.py",
    "tests/homewalk_demo/generate_operations.py",
    "tests/homewalk_demo/generate_manifest.py",
)


def expected_manifest(document):
    result = document | {
        "status": "ENGRAM_OPERATION_CONTRACTS_NOT_RELEASED",
        "operation_contract_version": "engram.homewalk-operations/v2",
        "simulator_adapter_version": "engram.homewalk-simulator/v1",
        "verified_import_contract_version": "engram.homewalk-import/v2",
        "verified_import_receipt_contract_version": "engram.homewalk-import/v2",
        "assessment_contract_version": "engram.homewalk-assessment/v1",
        "source_verification_contract_version": "engram.homewalk-source-verification/v1",
        "native_tree_document_contract_version": "engram.homewalk-tree-verification-document/v1",
        "native_package_receipts_contract_version": "engram.homewalk-package-receipts/v1",
        "reviewed_source_admission_contract_version": "engram.homewalk-source-admission/v2",
        "local_model_binding_contract_version": "engram.homewalk-model-binding/v1",
        "review_input_descriptor_sequence": 13,
        "operation_pre_change_revision": "48bbb6e8df40b9ae11a3182b4976e97768b7265a",
    }
    paths = sorted({entry["path"] for entry in document["files"]} | set(ADDITIONS))
    result["files"] = [
        {"path": path, "sha256": hashlib.sha256((ROOT / path).read_bytes()).hexdigest()}
        for path in paths
    ]
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    actual = json.loads(MANIFEST.read_text())
    expected = expected_manifest(actual)
    if args.write:
        MANIFEST.write_text(json.dumps(expected, indent=2) + "\n")
    elif actual != expected:
        raise SystemExit("C-02 contract manifest drift")
    print(f"C-02 contract manifest verified: {len(expected['files'])} files")
