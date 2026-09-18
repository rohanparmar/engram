"""Trusted launcher projection exposes only explicitly versioned carrier peers."""

import base64
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from tools.swarm.launch import BackendRun, new_identity


class CarrierLauncherTests(unittest.TestCase):
    def test_v7_carrier_peer_has_staged_consent_but_v6_does_not(self):
        for version in (7, 6):
            with self.subTest(version=version), tempfile.TemporaryDirectory() as directory:
                identity = new_identity("carrier-launch-projection", valid_for_seconds=1800)
                ids = {r["name"]: UUID(r["robot_id"]).bytes for r in identity["robots"]}
                native = wire.GatewayInitialize(
                    execution_profile_version=f"engram.swarm-demo/execution-profile.v{version}",
                    scope=wire.Scope(
                        tenant_id=UUID(identity["tenant_id"]).bytes,
                        site_id=UUID(identity["site_id"]).bytes,
                        mission_id=UUID(identity["mission_id"]).bytes,
                        run_id=UUID(identity["run_id"]).bytes,
                        purpose=identity["purpose"],
                    ),
                )
                primary = native.skills.add().binding
                primary.robot_id = ids["A1"]
                primary.request.pickup.part_name = "solar-04.base"
                primary.carrier.carrier_robot_id = ids["C2"]
                approach = native.skills.add().binding
                approach.robot_id = ids["C2"]
                approach.request.navigate.destination_zone = "carrier-load"
                backend = BackendRun(
                    SimpleNamespace(
                        identity=identity,
                        initialize=native.SerializeToString(),
                        workspace=Path(directory).resolve(),
                    ),
                    database_url="unused",
                    setup_url="unused",
                )
                backend.ready = {"origin": "http://127.0.0.1:43219", "coordinator_generation": 1}
                backend._sessions = {"supervisor": "5" * 64, "workers": ["5" * 64] * 7}
                peer = {t.name: t for t in backend.mission_tools("worker", robot_name="C2").tools()}
                if version == 7:
                    self.assertIn("consent_cooperative", peer)
                    properties = peer["consent_cooperative"].input_schema["properties"]
                    self.assertIn("stageName", properties)
                    self.assertEqual(
                        properties["primaryRobotId"]["enum"], [base64.b64encode(ids["A1"]).decode()]
                    )
                    self.assertIn("stageName", peer["request_skill"].input_schema["properties"])
                    supervisor = {t.name for t in backend.mission_tools("supervisor").tools()}
                    self.assertIn("propose_plan", supervisor)
                else:
                    self.assertNotIn("consent_cooperative", peer)
