#!/usr/bin/env python3
"""Hostile tests for the Grafana source-provenance contract."""

from __future__ import annotations

import copy
import json
from pathlib import Path
import tarfile
import tempfile
import tomllib
import unittest
from unittest.mock import patch

import verify_grafana_provenance
import verify_go_module_provenance


ROOT = Path(__file__).resolve().parents[1]


class GrafanaProvenanceSelfTest(unittest.TestCase):
    def test_security_workflow_replays_authenticated_grafana_archive(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        workflow = (ROOT / ".github/workflows/security.yml").read_text(encoding="utf-8")
        source = manifest["source"]
        for fragment in (
            "Replay authenticated Grafana source and provenance",
            'grafana_source_dir="$(mktemp -d "${RUNNER_TEMP}/engram-grafana-source.XXXXXX")"',
            str(source["archive_url"]),
            f"printf '%s  %s\\n' '{source['archive_sha256']}' \"$grafana_source_dir/grafana.tar.gz\" | sha256sum -c -",
            './scripts/mise.sh exec -- python3 scripts/verify_grafana_provenance.py --source-archive "$grafana_source_dir/grafana.tar.gz" --verify-computations',
        ):
            self.assertIn(fragment, workflow)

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

    def test_archive_discovery_enumerates_unlisted_license_notice_assets(self) -> None:
        root_name = "grafana-afdab62868c728d60df3f87657e68c8ed6dbb926"
        members = []
        for relative in (
            "LICENSE",
            "pkg/NOTICE-extra.txt",
            "pkg/COPYRIGHT.txt",
            "pkg/LICENSING.md",
            "pkg/data.txt",
        ):
            member = tarfile.TarInfo(f"{root_name}/{relative}")
            member.size = 0
            members.append(member)
        self.assertEqual(
            verify_grafana_provenance.discover_license_notice_paths(members, root_name),
            {
                "LICENSE",
                "pkg/NOTICE-extra.txt",
                "pkg/COPYRIGHT.txt",
                "pkg/LICENSING.md",
            },
        )

    def test_malformed_archive_manifest_returns_controlled_failure(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        with tempfile.TemporaryDirectory(prefix="engram-grafana-provenance-") as directory:
            archive = Path(directory) / "source.tar.gz"
            archive.write_bytes(b"not a tar archive")
            missing_source = copy.deepcopy(manifest)
            missing_source.pop("source", None)
            missing_archive_sha = copy.deepcopy(manifest)
            missing_archive_sha["source"].pop("archive_sha256", None)
            for candidate in (missing_source, missing_archive_sha):
                failures = verify_grafana_provenance.validate_source_archive(
                    ROOT, candidate, archive
                )
                self.assertTrue(failures)
                self.assertTrue(all(isinstance(failure, str) for failure in failures))

    def test_malformed_graph_mappings_return_controlled_failure(self) -> None:
        manifest = verify_grafana_provenance.load_manifest(
            ROOT / verify_grafana_provenance.MANIFEST_PATH
        )
        for field in ("go_graph", "yarn_graph"):
            candidate = copy.deepcopy(manifest)
            candidate["source"][field] = []
            failures = verify_grafana_provenance.validate_manifest(ROOT, candidate)
            self.assertTrue(failures)
            self.assertTrue(all(isinstance(failure, str) for failure in failures))

    def test_dockerfile_verifier_uses_normalized_instruction_receipt(self) -> None:
        dockerfile = (ROOT / verify_grafana_provenance.DOCKERFILE_PATH).read_text(encoding="utf-8")
        mutated = dockerfile.replace("WORKDIR /src", "WORKDIR /changed", 1)
        with (ROOT / "versions.lock").open("rb") as handle:
            expected_receipt = tomllib.load(handle)["grafana"]["dockerfile_instructions_sha256"]
        failures = verify_grafana_provenance.dockerfile_instruction_failures(
            mutated, expected_receipt
        )
        self.assertTrue(any("instruction" in failure for failure in failures))

    def test_yarn_graph_counts_are_recomputed_from_lock_text(self) -> None:
        counts = verify_grafana_provenance.compute_yarn_graph(
            "__metadata:\nfoo@npm:1.0.0:\n  checksum: abc\nbar@npm:2.0.0:\n"
        )
        self.assertEqual(counts, {"descriptor_count": 3, "checksum_count": 1})

    def test_go_replay_validates_local_docker_before_builder_acquisition(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-grafana-provenance-") as directory:
            root = Path(directory)
            (root / "go.work").write_text("go 1.26.7\nuse .\n", encoding="utf-8")
            module_cache = root / "cache"
            module_cache.mkdir()
            with (
                patch.object(
                    verify_grafana_provenance,
                    "validate_local_docker",
                    side_effect=verify_go_module_provenance.ProvenanceError(
                        "remote Docker endpoint is not allowed"
                    ),
                ) as validate_docker,
                patch.object(verify_grafana_provenance, "ensure_builder_image") as ensure,
            ):
                with self.assertRaisesRegex(
                    verify_grafana_provenance.ProvenanceError,
                    "remote Docker endpoint is not allowed",
                ):
                    verify_grafana_provenance.compute_go_graph(
                        root,
                        module_cache,
                        "docker.io/library/golang:1.26.7@sha256:" + "a" * 64,
                    )
            validate_docker.assert_called_once_with()
            ensure.assert_not_called()

    def test_go_graph_is_compared_online_and_offline_and_hashes_offline_result(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-grafana-provenance-") as directory:
            root = Path(directory)
            (root / "go.work").write_text("go 1.26.7\nuse .\n", encoding="utf-8")
            module_cache = root / "cache"
            module_cache.mkdir()
            calls: list[tuple[tuple[str, ...], bool]] = []

            def fake_run_go(
                arguments: list[str],
                *,
                context: object,
                network: bool = False,
                extra_environment: dict[str, str] | None = None,
            ) -> str:
                del context, extra_environment
                command = tuple(arguments)
                calls.append((command, network))
                if command == ("version",):
                    return "go version go1.26.7 linux/amd64\n"
                if command == ("mod", "graph"):
                    return "main dep@v1.0.0\n"
                if command == ("list", "-m", "-json", "all"):
                    return '{"Path":"main","Main":true}\n{"Path":"dep","Version":"v1.0.0"}\n'
                return ""

            with (
                patch.object(verify_grafana_provenance, "validate_local_docker"),
                patch.object(verify_grafana_provenance, "ensure_builder_image"),
                patch.object(verify_grafana_provenance, "run_go", side_effect=fake_run_go),
            ):
                result = verify_grafana_provenance.compute_go_graph(
                    root,
                    module_cache,
                    "docker.io/library/golang:1.26.7@sha256:" + "a" * 64,
                    "1.26.7",
                )

        self.assertEqual(result["edge_count"], 1)
        self.assertEqual(
            calls,
            [
                (("version",), False),
                (("mod", "download"), True),
                (("mod", "verify"), False),
                (("mod", "graph"), True),
                (("list", "-m", "-json", "all"), True),
                (("mod", "graph"), False),
                (("list", "-m", "-json", "all"), False),
            ],
        )

    def test_go_graph_replay_rejects_online_offline_mismatch(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-grafana-provenance-") as directory:
            root = Path(directory)
            (root / "go.work").write_text("go 1.26.7\nuse .\n", encoding="utf-8")
            module_cache = root / "cache"
            module_cache.mkdir()
            graph_outputs = iter(("main dep@v1.0.0\n", "main other@v1.0.0\n"))

            def fake_run_go(
                arguments: list[str],
                *,
                context: object,
                network: bool = False,
                extra_environment: dict[str, str] | None = None,
            ) -> str:
                del context, network, extra_environment
                command = tuple(arguments)
                if command == ("version",):
                    return "go version go1.26.7 linux/amd64\n"
                if command == ("mod", "graph"):
                    return next(graph_outputs)
                if command == ("list", "-m", "-json", "all"):
                    return '{"Path":"main","Main":true}\n'
                return ""

            with (
                patch.object(verify_grafana_provenance, "validate_local_docker"),
                patch.object(verify_grafana_provenance, "ensure_builder_image"),
                patch.object(verify_grafana_provenance, "run_go", side_effect=fake_run_go),
            ):
                with self.assertRaisesRegex(
                    verify_grafana_provenance.ProvenanceError,
                    "online and offline",
                ):
                    verify_grafana_provenance.compute_go_graph(
                        root,
                        module_cache,
                        "docker.io/library/golang:1.26.7@sha256:" + "a" * 64,
                        "1.26.7",
                    )

    def test_go_graph_replay_rejects_malformed_module_json_without_traceback(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-grafana-provenance-") as directory:
            root = Path(directory)
            (root / "go.work").write_text("go 1.26.7\nuse .\n", encoding="utf-8")
            module_cache = root / "cache"
            module_cache.mkdir()

            def fake_run_go(
                arguments: list[str],
                *,
                context: object,
                network: bool = False,
                extra_environment: dict[str, str] | None = None,
            ) -> str:
                del context, network, extra_environment
                command = tuple(arguments)
                if command == ("version",):
                    return "go version go1.26.7 linux/amd64\n"
                if command == ("mod", "graph"):
                    return "main dep@v1.0.0\n"
                if command == ("list", "-m", "-json", "all"):
                    return '{"Path":'
                return ""

            with (
                patch.object(verify_grafana_provenance, "validate_local_docker"),
                patch.object(verify_grafana_provenance, "ensure_builder_image"),
                patch.object(verify_grafana_provenance, "run_go", side_effect=fake_run_go),
            ):
                with self.assertRaisesRegex(
                    verify_grafana_provenance.ProvenanceError,
                    "invalid JSON",
                ):
                    verify_grafana_provenance.compute_go_graph(
                        root,
                        module_cache,
                        "docker.io/library/golang:1.26.7@sha256:" + "a" * 64,
                        "1.26.7",
                    )

    def test_go_replay_maps_docker_disappearance_after_preflight(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-grafana-provenance-") as directory:
            root = Path(directory)
            (root / "go.work").write_text("go 1.26.7\nuse .\n", encoding="utf-8")
            module_cache = root / "cache"
            module_cache.mkdir()
            with (
                patch.object(verify_grafana_provenance, "validate_local_docker"),
                patch.object(verify_grafana_provenance, "ensure_builder_image"),
                patch.object(
                    verify_go_module_provenance.subprocess,
                    "run",
                    side_effect=FileNotFoundError("docker"),
                ),
            ):
                with self.assertRaisesRegex(
                    verify_grafana_provenance.ProvenanceError,
                    "Grafana Go version probe failed.*cannot execute Go version",
                ):
                    verify_grafana_provenance.compute_go_graph(
                        root,
                        module_cache,
                        "docker.io/library/golang:1.26.7@sha256:" + "a" * 64,
                        "1.26.7",
                    )

    def test_missing_docker_executable_is_a_controlled_provenance_failure(self) -> None:
        with patch.object(
            verify_go_module_provenance.subprocess,
            "run",
            side_effect=FileNotFoundError("docker"),
        ):
            with self.assertRaisesRegex(
                verify_go_module_provenance.ProvenanceError,
                "cannot acquire the digest-pinned Go builder",
            ):
                verify_go_module_provenance.ensure_builder_image(
                    {"builder_image": "docker.io/library/golang:1.26.7@sha256:" + "a" * 64}
                )

    def test_computed_evidence_is_repeatable_in_the_same_parent_directory(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-grafana-provenance-") as directory:
            source_root = Path(directory) / "source"
            source_root.mkdir()
            (source_root / "yarn.lock").write_text("__metadata:\n", encoding="utf-8")
            source = {
                "builder_images": {"go": "docker.io/library/golang:1.26.7@sha256:" + "a" * 64},
                "go_graph": {},
                "yarn_graph": {},
            }
            with (
                patch.object(verify_grafana_provenance, "compute_go_graph", return_value={}),
                patch.object(verify_grafana_provenance, "compute_yarn_graph", return_value={}),
            ):
                self.assertEqual(
                    verify_grafana_provenance.validate_computed_evidence(source_root, source),
                    [],
                )
                self.assertEqual(
                    verify_grafana_provenance.validate_computed_evidence(source_root, source),
                    [],
                )


if __name__ == "__main__":
    unittest.main()
