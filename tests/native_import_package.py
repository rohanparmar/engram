"""Exact-byte source staging at the public package build seam."""

import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "build_native_import_client", ROOT / "scripts/build_native_import_client.py"
)
BUILDER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BUILDER)


class NativeImportPackageTests(unittest.TestCase):
    def test_staging_preserves_canonical_sources_and_provenance(self):
        with tempfile.TemporaryDirectory() as temporary:
            destination = Path(temporary) / "package"
            BUILDER.stage_project(ROOT, destination)
            manifest = json.loads(
                (destination / "src/engram/native_import_provenance.json").read_text()
            )
            self.assertEqual(manifest["contract_version"], "engram.native-import-package/v1")
            paths = {item["source"] for item in manifest["files"]}
            self.assertIn("python/engram/homewalk_client.py", paths)
            self.assertIn("python/engram/homewalk_identity_client.py", paths)
            self.assertIn("python/engram/homewalk_client_cli.py", paths)
            self.assertIn("python/engram/homewalk_source_evidence_client.py", paths)
            self.assertIn("python/engram/homewalk_source_evidence_cli.py", paths)
            self.assertIn("python/engram/homewalk_memory_cli.py", paths)
            self.assertIn("gen/python/engram/v1/homewalk_ingest_pb2.py", paths)
            self.assertIn("LICENSE", paths)
            self.assertIn("NOTICE", paths)
            for item in manifest["files"]:
                self.assertEqual(
                    (destination / item["destination"]).read_bytes(),
                    (ROOT / item["source"]).read_bytes(),
                )
            self.assertFalse(list(destination.rglob("*_pb2_grpc.py")))
            with self.assertRaises(FileExistsError):
                BUILDER.stage_project(ROOT, destination)

    @unittest.skipUnless(
        os.environ.get("ENGRAM_NATIVE_IMPORT_PACKAGE_INTEGRATION") == "1",
        "explicit offline wheel/sdist/isolated-install qualification",
    )
    def test_offline_wheel_sdist_and_isolated_install(self):
        uv = os.environ.get("ENGRAM_NATIVE_IMPORT_UV", "uv")
        environment = os.environ.copy()
        environment.pop("PYTHONPATH", None)
        with tempfile.TemporaryDirectory() as temporary:
            outside = Path(temporary)
            output = outside / "package"

            def run(*command, input=None):
                result = subprocess.run(
                    command,
                    input=input,
                    cwd=outside,
                    env=environment,
                    check=False,
                    text=True,
                    capture_output=True,
                    timeout=60,
                )
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                return result

            run(
                sys.executable,
                str(ROOT / "scripts/build_native_import_client.py"),
                "--output",
                str(output),
                "--uv",
                uv,
            )
            (wheel,) = (output / "dist").glob("*.whl")
            (sdist,) = (output / "dist").glob("*.tar.gz")
            manifest = json.loads(
                (output / "source/src/engram/native_import_provenance.json").read_text()
            )
            with zipfile.ZipFile(wheel) as archive:
                expected = {name: archive.read(name) for name in archive.namelist()}
            for item in manifest["files"]:
                if item["destination"].startswith("src/"):
                    self.assertEqual(
                        expected[item["destination"][4:]],
                        (ROOT / item["source"]).read_bytes(),
                    )
            for name in ("LICENSE", "NOTICE"):
                (installed,) = (p for p in expected if p.endswith("/licenses/" + name))
                self.assertEqual(expected[installed], (ROOT / name).read_bytes())
            self.assertFalse(any(name.endswith("_pb2_grpc.py") for name in expected))
            unpacked = outside / "sdist"
            with tarfile.open(sdist) as archive:
                archive.extractall(unpacked, filter="data")
            (project,) = unpacked.iterdir()
            run(
                uv,
                "build",
                "--offline",
                "--no-config",
                "--wheel",
                "--project",
                str(project),
                "--out-dir",
                str(outside / "rebuilt"),
            )
            (rebuilt,) = (outside / "rebuilt").glob("*.whl")
            with zipfile.ZipFile(rebuilt) as archive:
                self.assertEqual(
                    expected, {name: archive.read(name) for name in archive.namelist()}
                )
            venv = outside / "venv"
            run(uv, "venv", "--offline", "--python", sys.executable, str(venv))
            python = venv / "bin/python"
            wheelhouse = os.environ.get("ENGRAM_NATIVE_IMPORT_WHEELHOUSE")
            links = ("--find-links", wheelhouse) if wheelhouse else ()
            run(uv, "pip", "install", "--offline", *links, "--python", str(python), str(wheel))
            result = run(
                str(python),
                "-I",
                "-c",
                "import engram.homewalk_client, engram.homewalk_client_cli, engram.homewalk_source_evidence_client, engram.homewalk_source_evidence_cli, engram.homewalk_memory_cli, engram.crypto, engram.homewalk_image_teaching; "
                "from importlib.metadata import version; "
                "print(version('engram-native-import-client'))",
            )
            self.assertEqual(result.stdout.strip(), "0.1.0.dev0")
            help_result = run(str(venv / "bin/engram-import"), "--help")
            self.assertIn("usage", help_result.stdout.lower())
            evidence_help = run(str(venv / "bin/engram-evidence"), "--help")
            self.assertIn("mcap", evidence_help.stdout)
            memory_help = run(str(venv / "bin/engram-memory"), "--help")
            self.assertIn("evidence", memory_help.stdout)
            # Actual installed executable outside checkout; peer supplies synthetic wire,
            # separate from actual configured-owner/DB acceptance.
            sys.path.insert(0, str(ROOT / "tests/homewalk_demo"))
            from import_http_peer import peer

            fixture = json.loads(
                (ROOT / "specs/homewalk-demo/v1/fixtures/verified-responses.json").read_text()
            )
            wire = bytes.fromhex(
                next(case["wire_hex"] for case in fixture["cases"] if not case["error"])
            )
            (outside / "command.pb").write_bytes(bytes.fromhex(fixture["request_wire_hex"]))
            (outside / "scope.pb").write_bytes(bytes.fromhex(fixture["scope_wire_hex"]))
            (outside / "receipt.pb").write_bytes(wire)
            expected = json.loads(
                run(
                    str(python),
                    "-I",
                    "-c",
                    "import json,sys; from pathlib import Path; from uuid import UUID; "
                    "from engram.v1.homewalk_demo_pb2 import HomewalkImportReceipt,HomewalkImportPhase; "
                    "r=HomewalkImportReceipt.FromString(Path(sys.argv[1]).read_bytes()); "
                    "print(json.dumps({'id':str(UUID(bytes=r.import_id)),'phase':HomewalkImportPhase.Name(r.phase)}))",
                    str(outside / "receipt.pb"),
                ).stdout
            )
            with peer(wire) as (base, requests):
                status = run(
                    str(venv / "bin/engram-import"),
                    "status",
                    "--api",
                    base,
                    "--command",
                    str(outside / "command.pb"),
                    "--scope",
                    str(outside / "scope.pb"),
                    "--import",
                    expected["id"],
                    input="synthetic-import-capability-for-tests\n",
                )
            self.assertEqual(json.loads(status.stdout)["phase"], expected["phase"])
            self.assertEqual(status.stderr, "")
            self.assertEqual(len(requests), 1)
            self.assertEqual(requests[0][0], "GET")
            from source_evidence_peer import peer as memory_peer
            from test_image_teaching_client import MEMORY_VARY, reply, sample

            scope, report, _, _ = sample()
            (outside / "scope.pb").write_bytes(scope.SerializeToString(deterministic=True))
            with memory_peer([reply(report)], vary=MEMORY_VARY) as (base, requests):
                facts = run(
                    str(venv / "bin/engram-memory"),
                    "query",
                    "--api",
                    base,
                    "--scope",
                    str(outside / "scope.pb"),
                    "--object-name",
                    "camera / α",
                    input=json.dumps(
                        {"memory_capability": "synthetic-memory-capability-for-tests"}
                    ),
                )
            self.assertEqual(json.loads(facts.stdout), report)
            self.assertEqual(facts.stderr, "")
            self.assertEqual(len(requests), 1)

    def test_in_repository_destination_is_refused_before_creation(self):
        destination = ROOT / ".cache/native-import-forbidden-package"
        self.assertFalse(destination.exists())
        with self.assertRaises(ValueError):
            BUILDER.stage_project(ROOT, destination)
        self.assertFalse(destination.exists())


if __name__ == "__main__":
    unittest.main()
