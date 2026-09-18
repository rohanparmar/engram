"""Public native presentation: observed workers, never invented diagnostics."""

import hashlib
from pathlib import Path
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from tests.swarm.gateway import test_transport as transport
from tests.swarm.full_material import test_gateway as full


class WorkerPresentationTests(unittest.TestCase):
    def test_installed_energy_and_empty_custody_are_read_only_at_a_frozen_cut(self):
        with tempfile.TemporaryDirectory(prefix="worker-energy-", dir="/tmp") as directory:
            host = transport.NativeHost(directory)
            try:
                config = full.native_material()
                with host.client() as owner:
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    cut = owner.request(
                        "freeze",
                        wire.GatewayFreeze(
                            checkpoint_id=transport.uuid7().bytes,
                            configuration_sha256=hashlib.sha256(
                                config.SerializeToString(deterministic=True)
                            ).digest(),
                            expected_generation=config.coordinator_generation,
                        ),
                    )
                    self.assertEqual(cut.WhichOneof("result"), "frozen_cut", str(cut))
                    with host.client("presentation") as viewer:
                        journal = Path(directory, "gateway.sqlite3").read_bytes()
                        frames = [
                            viewer.request("presentation", wire.GatewayPresentation())
                            for _ in range(3)
                        ]
                        for reply in frames:
                            self.assertEqual(reply.WhichOneof("result"), "presentation", str(reply))
                            self.assertEqual(reply.presentation, frames[0].presentation)
                            self.assertEqual(reply.presentation.time, reply.status.time)
                            self.assertEqual(len(reply.presentation.workers), 7)
                            for worker in reply.presentation.workers:
                                self.assertTrue(worker.HasField("energy"), worker.robot_name)
                                self.assertEqual(worker.energy.pack_name, "pack-" + worker.robot_name)
                                self.assertAlmostEqual(worker.energy.soc_fraction, 0.6, delta=0.001)
                                self.assertEqual(worker.energy.soc_error_fraction, 0.02)
                                self.assertGreater(worker.energy.voltage_v, 0)
                                if worker.HasField("custody"):
                                    self.assertEqual(worker.custody.attached_part_name, "")
                                    self.assertEqual(worker.custody.supported_part_name, "")
                                self.assertFalse(worker.HasField("service"))
                        self.assertTrue(
                            next(w for w in frames[0].presentation.workers if w.robot_name == "A1")
                            .HasField("custody")
                        )
                        self.assertEqual(Path(directory, "gateway.sqlite3").read_bytes(), journal)
            finally:
                host.stop()

    def test_initialized_roster_retains_parked_worker_and_disabled_sensor_absence(self):
        with tempfile.TemporaryDirectory(prefix="worker-view-", dir="/tmp") as directory:
            host = transport.NativeHost(directory)
            try:
                config = host.configuration()
                with host.client() as owner, host.client("presentation") as viewer:
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    reply = viewer.request("presentation", wire.GatewayPresentation())
                    self.assertEqual(reply.WhichOneof("result"), "presentation", str(reply))
                    self.assertEqual(reply.status.time, reply.presentation.time)
                    workers = {worker.robot_name: worker for worker in reply.presentation.workers}
                    self.assertEqual(set(workers), {"C1", "C2", "C3", "A1", "L1", "I1", "S1"})
                    self.assertEqual(len(reply.presentation.workers), 7)
                    for robot in config.robots:
                        worker = workers[robot.robot_name]
                        self.assertEqual(worker.robot_id, robot.robot_id)
                        self.assertTrue(worker.role)
                        self.assertEqual(worker.parked_replacement, robot.robot_name == "C3")
                        self.assertFalse(worker.HasField("energy"))
                        self.assertFalse(worker.HasField("custody"))
                        self.assertFalse(worker.HasField("service"))
            finally:
                host.stop()


if __name__ == "__main__":
    unittest.main()
