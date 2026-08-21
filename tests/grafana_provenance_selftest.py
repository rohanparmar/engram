#!/usr/bin/env python3
"""Hostile tests for the Grafana source-provenance contract."""

from __future__ import annotations

import copy
import json
from pathlib import Path
import tarfile
import tempfile
import unittest

import verify_grafana_provenance


ROOT = Path(__file__).resolve().parents[1]


class GrafanaProvenanceSelfTest(unittest.TestCase):
    def test_checked_in_source_contract_is_valid(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        self.assertEqual(verify_grafana_provenance.validate_manifest(ROOT, manifest), [])

    def test_release_admission_fails_closed_until_choices_are_complete(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        failures = verify_grafana_provenance.release_admission_failures(manifest)
        self.assertTrue(failures)
        self.assertTrue(any("AGPL" in failure for failure in failures))
        self.assertTrue(any("Go" in failure or "Yarn" in failure for failure in failures))

    def test_source_checksum_drift_is_rejected(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        candidate = copy.deepcopy(manifest)
        candidate["source"]["files"]["go_mod_sha256"] = "0" * 64
        failures = verify_grafana_provenance.validate_manifest(ROOT, candidate)
        self.assertTrue(any("go_mod_sha256" in failure for failure in failures))

    def test_missing_notice_asset_is_rejected(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        candidate = copy.deepcopy(manifest)
        candidate["source"]["discovered_license_notice_assets"].pop()
        failures = verify_grafana_provenance.validate_manifest(ROOT, candidate)
        self.assertTrue(any("license/notice" in failure for failure in failures))

    def test_unapproved_agpl_status_cannot_be_changed_by_metadata_only(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        candidate = copy.deepcopy(manifest)
        candidate["license_decision"]["status"] = "approved"
        failures = verify_grafana_provenance.validate_manifest(ROOT, candidate)
        self.assertTrue(any("approved" in failure for failure in failures))

    def test_fixture_json_is_not_accepted_as_a_manifest(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        candidate = copy.deepcopy(manifest)
        candidate["source"]["go_graph"]["edge_count"] = True
        with tempfile.TemporaryDirectory(prefix="engram-grafana-provenance-") as directory:
            path = Path(directory) / "manifest.json"
            path.write_text(json.dumps(candidate), encoding="utf-8")
            loaded = verify_grafana_provenance.load_manifest(path)
        failures = verify_grafana_provenance.validate_manifest(ROOT, loaded)
        self.assertTrue(any("edge_count" in failure for failure in failures))

    def test_archive_symlink_is_checked_after_member_relative_resolution(self) -> None:
        root_name = "grafana-afdab62868c728d60df3f87657e68c8ed6dbb926"
        safe = tarfile.TarInfo(f"{root_name}/pkg/test/link")
        safe.type = tarfile.SYMTYPE
        safe.linkname = "../target"
        failures: list[str] = []
        verify_grafana_provenance._safe_archive_member(safe, root_name, set(), failures)
        self.assertEqual(failures, [])

        unsafe = tarfile.TarInfo(f"{root_name}/pkg/test/link")
        unsafe.type = tarfile.SYMTYPE
        unsafe.linkname = "../../../../outside"
        failures = []
        verify_grafana_provenance._safe_archive_member(unsafe, root_name, set(), failures)
        self.assertTrue(any("escapes" in failure for failure in failures))


if __name__ == "__main__":
    unittest.main()
