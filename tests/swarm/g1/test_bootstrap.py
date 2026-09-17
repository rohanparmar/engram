"""Production native bootstrap with original assets and synthetic private identities."""

from __future__ import annotations

import asyncio
import hashlib
import json
import os
from pathlib import Path
import secrets
import selectors
import subprocess
import sys
import tempfile
import time
import unittest
from uuid import UUID

from google.protobuf import json_format

from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import skill_ir_pb2
from engram_swarm.contracts import ContractError
from engram_swarm.sim.gateway_wire import GatewayClient, canonical, uuid7

ROOT = Path(__file__).resolve().parents[3]
SCENE = "9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3"
PROFILE = "652557cecd867388de21a7b643735a9b4299c20373e9b873630c3af5690a3973"
MODEL = "5e7fd0423c35a5eb4970b5a16b657b1cf63d93e3a79a38a5ffb154fac402ee98"


class NativeBootstrapTests(unittest.TestCase):
    def setUp(self):
        parent = ROOT / ".cache/gw"
        parent.mkdir(parents=True, exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(prefix="boot-", dir=parent)
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name).resolve()
        self.runtime = self.root / "runtime"
        self.runtime.mkdir(mode=0o700)
        self.launches = 0
        self.environment = {
            name: os.environ[name]
            for name in ("PATH", "LANG", "LC_ALL", "TMPDIR")
            if name in os.environ
        }
        self.environment.update(
            PYTHONPATH=f"{ROOT}:{ROOT / 'python'}:{ROOT / 'gen/python'}",
            PYTHONDONTWRITEBYTECODE="1",
        )
        source = ROOT / "demo/swarm/assets/authored-worksite-v1"
        settings = self.root / "import.json"
        settings.write_text(
            json.dumps(
                {
                    "workspace": str(self.root / "cache"),
                    "scene_root": str(source),
                    "allow_dependency_download": False,
                    "max_asset_bytes": 16_000_000,
                    "max_total_asset_bytes": 20_000_000,
                    "max_scene_extent_m": 100,
                }
            )
        )
        command = [
            sys.executable,
            str(ROOT / "tools/swarm/import_assets.py"),
            str(source / "scene-package.json"),
            str(settings),
        ]
        imported = subprocess.run(command, env=self.environment, capture_output=True, timeout=10)
        self.retain("import-command.json", (json.dumps(command) + "\n").encode())
        self.retain("import-settings.json", settings.read_bytes())
        self.retain("import.stdout", imported.stdout)
        self.retain("import.stderr", imported.stderr)
        self.retain(
            "import-exit.json", (json.dumps({"exit_code": imported.returncode}) + "\n").encode()
        )
        self.assertEqual(imported.returncode, 0, imported.stdout + imported.stderr)
        self.scene = Path(json.loads(imported.stdout)["asset_root"])
        self.assertEqual(self.scene.name, SCENE)
        self.keys = {
            role: secrets.token_bytes(32) for role in ("operator", "driver", "presentation")
        }
        self.credentials = {
            "schema_version": "engram.swarm-demo/gateway-bootstrap.v1",
            "private_dir": str(self.runtime),
            "credentials": [
                {
                    "name": role,
                    "role": role.upper(),
                    "actor_id": str(uuid7()),
                    "secret_hex": secret.hex(),
                }
                for role, secret in self.keys.items()
            ],
        }
        self.config = wire.GatewayInitialize(
            scope=wire.Scope(
                tenant_id=uuid7().bytes,
                site_id=uuid7().bytes,
                mission_id=uuid7().bytes,
                run_id=uuid7().bytes,
                purpose="native-bootstrap-fixture",
            ),
            run_epoch=1,
            scene_sha256=bytes.fromhex(SCENE),
            source_profile_sha256=bytes.fromhex(PROFILE),
            model_sha256=bytes.fromhex(MODEL),
            static_scene_mjcf=(self.scene / "scene.xml").read_bytes(),
            coordinator_generation=1,
            policy_epoch=1,
            max_lease_duration_ns=10_000_000_000,
        )
        self.config.static_scene_sha256 = hashlib.sha256(self.config.static_scene_mjcf).digest()
        for name in ("C1", "C2", "C3", "A1", "L1", "I1", "S1"):
            self.config.robots.add(robot_id=uuid7().bytes, robot_name=name, assignment_fence=1)
        self.robot = self.config.robots[0].robot_id
        procedure = skill_ir_pb2.ProcedureVersion(
            procedure_id=uuid7().bytes,
            version="fixture.v1",
            goal="Synthetic native bootstrap binding",
        )
        binding = wire.SimulationSkillBinding(
            task_name="move-c1",
            robot_id=self.robot,
            request=wire.SkillRequest(navigate=wire.Navigate(destination_zone="work-c1")),
            procedure=procedure,
            procedure_sha256=hashlib.sha256(canonical(procedure)).digest(),
            manifest_version="fixture.v1",
            manifest_activation_generation=1,
            manifest_sha256=hashlib.sha256(b"explicit synthetic bootstrap manifest").digest(),
            max_duration_ticks=5000,
            max_speed_m_s=0.65,
            target_pose=wire.Pose(x_m=1, y_m=-2, qw=1),
        )
        binding.binding_sha256 = hashlib.sha256(canonical(binding)).digest()
        self.config.skills.add(
            binding=binding,
            resources=sorted(["task.move-c1", "zone.work-c1", f"robot.{UUID(bytes=self.robot)}"]),
        )

    def retain(self, name, raw):
        if root := os.environ.get("ENGRAM_BOOTSTRAP_EVIDENCE_DIR"):
            target = Path(root) / self._testMethodName / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(raw)

    def launch(self, expected_sha256=None, encoded=None):
        self.launches += 1
        evidence_name = f"launch-{self.launches}"
        encoded = canonical(self.config) if encoded is None else encoded
        path = self.root / "initialize.pb"
        path.write_bytes(encoded)
        self.retain(f"{evidence_name}/initialize.pb", encoded)
        read_fd, write_fd = os.pipe()
        command = [
            sys.executable,
            "-B",
            "-m",
            "engram_swarm.sim.bootstrap",
            "--bootstrap-fd",
            str(read_fd),
            "--scene-root",
            str(self.scene),
            "--initialize",
            str(path),
            "--configuration-sha256",
            expected_sha256 or hashlib.sha256(encoded).hexdigest(),
        ]
        try:
            child = subprocess.Popen(
                command,
                cwd=ROOT,
                env=self.environment,
                pass_fds=(read_fd,),
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            child.evidence_name = evidence_name
            self.addCleanup(self.stop, child)
            descriptor, write_fd = write_fd, None
            with os.fdopen(descriptor, "wb") as stream:
                stream.write(json.dumps(self.credentials).encode())
        finally:
            os.close(read_fd)
            if write_fd is not None:
                os.close(write_fd)
        self.retain(f"{evidence_name}/command.json", (json.dumps(command) + "\n").encode())
        return child

    def stop(self, child):
        if child.poll() is None:
            child.terminate()
        try:
            stdout, stderr = child.communicate(timeout=10)
        except subprocess.TimeoutExpired:
            child.kill()
            stdout, stderr = child.communicate(timeout=3)
        self.retain(f"{child.evidence_name}/child.stdout", stdout)
        self.retain(f"{child.evidence_name}/child.stderr", stderr)
        self.retain(
            f"{child.evidence_name}/child-exit.json",
            (json.dumps({"exit_code": child.returncode}) + "\n").encode(),
        )

    def test_imported_authored_world_is_ready_and_advances_on_one_authenticated_host(self):
        child = self.launch()
        with selectors.DefaultSelector() as ready:
            ready.register(child.stdout, selectors.EVENT_READ)
            self.assertTrue(ready.select(10), "native readiness timed out")
        raw = child.stdout.readline(8193)
        self.assertTrue(raw, "native process exited before readiness")
        self.retain("ready.json", raw)
        metadata = json.loads(raw)
        self.assertEqual(metadata["schema_version"], "engram.swarm-demo/native-ready.v1")
        reply = json_format.ParseDict(metadata["reply"], wire.GatewayReply())
        self.assertEqual(
            reply.ready.configuration_sha256, hashlib.sha256(canonical(self.config)).digest()
        )
        self.assertTrue(reply.HasField("status"))
        self.assertFalse(reply.status.dispatch_fault)
        self.assertGreater(reply.gateway_monotonic_ns, 0)
        for secret in self.keys.values():
            self.assertNotIn(secret.hex().encode(), raw)
        self.assertNotIn(str(self.runtime).encode(), raw)
        with GatewayClient(self.runtime / "gateway.sock", "driver", self.keys["driver"]) as driver:
            self.assertEqual(driver.boot_id.hex(), metadata["gateway_boot_id"])
            self.assertTrue(driver.hello.hello.initialized)
            first = driver.request("observe", wire.GatewayObserve(robot_ids=[self.robot]))
            time.sleep(0.12)
            later = driver.request("observe", wire.GatewayObserve(robot_ids=[self.robot]))
            self.assertGreater(later.status.time.tick, first.status.time.tick)
            self.assertGreater(later.gateway_monotonic_ns, first.gateway_monotonic_ns)
            self.retain("first-observations.pb", canonical(first))
            for observation in (*first.observations.observations, *later.observations.observations):
                digest = observation.evidence_sha256
                artifact = (self.runtime / "evidence" / f"{digest.hex()}.pb").read_bytes()
                self.assertEqual(hashlib.sha256(artifact).digest(), digest)
                self.retain(f"public-evidence/{digest.hex()}.pb", artifact)
            sensors = {
                "C1.odometry",
                *("C1.proximity." + s for s in ("front-left", "front", "front-right")),
            }
            self.assertEqual({s.sensor_name for s in later.observations.observations}, sensors)
            for sample in later.observations.observations:
                self.assertEqual(sample.scope, self.config.scope)
                self.assertEqual(sample.sample_time, later.status.time)
                self.assertEqual(sample.source_profile_sha256.hex(), PROFILE)
                self.assertFalse(sample.execution_id)
            self.retain("observations.pb", canonical(later))
            self.assertEqual(
                driver.request("presentation", wire.GatewayPresentation()).WhichOneof("result"),
                "error",
            )
        with GatewayClient(
            self.runtime / "gateway.sock", "presentation", self.keys["presentation"]
        ) as viewer:
            frame = viewer.request("presentation", wire.GatewayPresentation()).presentation
            self.assertEqual(len(frame.bodies), 21)
            self.retain("presentation.pb", canonical(frame))
        with GatewayClient(
            self.runtime / "gateway.sock", "operator", self.keys["operator"]
        ) as operator:
            operator.request("shutdown", wire.GatewayShutdown())
        stdout, stderr = child.communicate(timeout=10)
        self.assertEqual(child.returncode, 0, stderr)
        self.assertEqual(stdout, b"")
        self.assertEqual(stderr, b"")
        self.assertFalse((self.runtime / "gateway.sock").exists())

    def test_callable_refuses_unknown_config_fields_before_native_start(self):
        from engram_swarm.sim.bootstrap import serve_native

        encoded = canonical(self.config) + b"\xa0\x06\x01"
        unknown = wire.GatewayInitialize.FromString(encoded)
        read_fd, write_fd = os.pipe()
        with os.fdopen(write_fd, "wb") as stream:
            stream.write(json.dumps(self.credentials).encode())

        def unexpected_ready(_boot, _reply):
            raise RuntimeError("unknown configuration produced native readiness")

        with self.assertRaises(ContractError):
            asyncio.run(
                serve_native(
                    read_fd, self.scene, unknown, hashlib.sha256(encoded).digest(), unexpected_ready
                )
            )
        self.assertEqual(list(self.runtime.iterdir()), [])
        with self.assertRaises(OSError):
            os.fstat(read_fd)

    def assert_blocked(self, **options):
        child = self.launch(**options)
        stdout, stderr = child.communicate(timeout=10)
        self.retain(f"{child.evidence_name}/blocked.json", stdout)
        self.assertEqual(child.returncode, 1, stdout + stderr)
        self.assertEqual(stderr, b"")
        self.assertEqual(
            json.loads(stdout), {"status": "BLOCKED", "reason": "NATIVE_BOOTSTRAP_FAILED"}
        )
        for secret in self.keys.values():
            self.assertNotIn(secret.hex().encode(), stdout)

    def test_existing_socket_path_is_preserved_without_starting_another_world(self):
        sentinel = self.runtime / "gateway.sock"
        sentinel.write_bytes(b"owned-stale-path")
        self.assert_blocked()
        self.assertEqual(sentinel.read_bytes(), b"owned-stale-path")
        self.assertEqual(list(self.runtime.iterdir()), [sentinel])

    def test_missing_or_corrupt_cached_recipe_refuses_readiness(self):
        recipe = self.scene / "scene.xml"
        original = recipe.read_bytes()
        recipe.unlink()
        self.assert_blocked()
        self.assertEqual(list(self.runtime.iterdir()), [])
        recipe.write_bytes(original.replace(b"mujoco", b"xujoco", 1))
        self.assertEqual(recipe.stat().st_size, len(original))
        self.assert_blocked()
        self.assertEqual(list(self.runtime.iterdir()), [])

    def test_config_digest_profile_and_recipe_bindings_refuse_mismatch(self):
        original = canonical(self.config)
        self.assert_blocked(expected_sha256="00" * 32)
        self.config.source_profile_sha256 = bytes(32)
        self.assert_blocked()
        self.config.ParseFromString(original)
        self.config.static_scene_mjcf += b"\n"
        self.config.static_scene_sha256 = hashlib.sha256(self.config.static_scene_mjcf).digest()
        self.assert_blocked()
        self.assertEqual(list(self.runtime.iterdir()), [])

    def test_native_owner_refuses_wrong_compiled_model(self):
        self.config.model_sha256 = bytes(32)
        self.assert_blocked()
        self.assertFalse((self.runtime / "gateway.sock").exists())

    def test_private_directory_and_bootstrap_operator_are_required(self):
        self.runtime.chmod(0o755)
        self.assert_blocked()
        self.runtime.chmod(0o700)
        original = self.runtime
        self.runtime = self.root / "runtime-link"
        self.runtime.symlink_to(original, target_is_directory=True)
        self.credentials["private_dir"] = str(self.runtime)
        self.assert_blocked()
        self.runtime = original
        self.credentials["private_dir"] = str(original)
        self.credentials["credentials"] = [
            c for c in self.credentials["credentials"] if c["role"] != "OPERATOR"
        ]
        self.assert_blocked()
        self.assertEqual(list(original.iterdir()), [])

    def test_restart_keeps_original_journal_and_refuses_a_fresh_world(self):
        child = self.launch()
        with selectors.DefaultSelector() as ready:
            ready.register(child.stdout, selectors.EVENT_READ)
            self.assertTrue(ready.select(10), "native readiness timed out")
        raw = child.stdout.readline(8193)
        self.retain("ready.json", raw)
        self.assertEqual(json.loads(raw)["schema_version"], "engram.swarm-demo/native-ready.v1")
        with GatewayClient(
            self.runtime / "gateway.sock", "operator", self.keys["operator"]
        ) as operator:
            operator.request("shutdown", wire.GatewayShutdown())
        _, stderr = child.communicate(timeout=10)
        self.assertEqual(child.returncode, 0, stderr)
        original = (self.runtime / "gateway.sqlite3").read_bytes()
        self.assert_blocked()
        self.assertEqual((self.runtime / "gateway.sqlite3").read_bytes(), original)
        self.assertFalse((self.runtime / "gateway.sock").exists())


if __name__ == "__main__":
    unittest.main()
