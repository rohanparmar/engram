"""Physical charging via trusted World command and native contact observations."""

from dataclasses import replace
from pathlib import Path
import unittest

from engram_swarm.controllers.docking import DockCommand
from engram_swarm.sim import World, PhysicsError, load_profile
from engram_swarm.sim.chargers import load_charging_layout
from engram_swarm.sim.energy import load_energy_profile

ROOT = Path(__file__).resolve().parents[3]


def setup(*, aligned=True):
    profile = load_profile()
    energy = load_energy_profile((ROOT / "demo/swarm/physics/energy-charging-v1.json").read_bytes())
    layout = load_charging_layout((ROOT / "demo/swarm/physics/charging-v1.json").read_bytes())
    if not aligned:
        layout = replace(
            layout, stations=(replace(layout.stations[0], yaw_rad=1.57), layout.stations[1])
        )
    return World("physical-charge", profile=profile, energy_profile=energy, charging_layout=layout)


def pack(world):
    return next(p for p in world.energy_snapshot().packs if p.custody == "C1")


class WorldChargingTests(unittest.TestCase):
    def test_docking_excludes_either_member_of_a_cooperative_command(self):
        from engram_swarm.controllers.manipulation import CooperativeManipulationCommand
        from tests.swarm.mechanisms.test_mechanisms import mechanism_profile

        mechanisms = mechanism_profile()
        energy = load_energy_profile(
            (ROOT / "demo/swarm/physics/energy-charging-v1.json").read_bytes()
        )
        additions = {
            r["name"]: (
                (f"{r['name']}.lift.z",)
                if r["kind"] == "fork_lift"
                else tuple(
                    f"{r['name']}.arm.{axis}" for axis in ("x", "y", "z", "roll", "pitch", "yaw")
                )
            )
            for r in mechanisms.configuration["robots"]
        }
        energy = replace(
            energy,
            robots=tuple(
                replace(r, actuator_names=r.actuator_names + additions.get(r.robot_name, ()))
                for r in energy.robots
            ),
        )
        layout = load_charging_layout((ROOT / "demo/swarm/physics/charging-v1.json").read_bytes())
        world = World(
            "paired-dock-exclusion",
            mechanisms=mechanisms,
            energy_profile=energy,
            charging_layout=layout,
        )
        world.submit_dock(DockCommand("dock-arm", "L1", "dock-2", 5000, 0.1, 0.9))
        with self.assertRaisesRegex(PhysicsError, "DOCK_EXECUTION_ACTIVE"):
            world.submit_mechanism(
                CooperativeManipulationCommand(
                    "pair", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, 5000
                )
            )

    def test_robot_approaches_real_connector_and_gains_accounted_energy(self):
        world = setup()
        start = world.observe("C1").pose
        world.submit_dock(DockCommand("charge", "C1", "dock-1", 5000, 0.1, 0.9))
        self.assertEqual(pack(world).charge_input_wh, 0)
        world.advance(2000)
        self.assertGreater(pack(world).charge_input_wh, 0)
        self.assertGreater(world.observe("C1").pose.x_m, start.x_m + 0.1)
        self.assertGreater(pack(world).energy_wh, 80)
        self.assertEqual(world.dock_status("charge").phase, "CHARGING")

    def test_reserving_remote_station_never_charges(self):
        world = setup()
        world.submit_dock(DockCommand("remote", "C1", "dock-2", 100, 0.1, 0.9))
        world.advance(101)
        self.assertEqual(pack(world).charge_input_wh, 0)
        self.assertEqual(world.dock_status("remote").phase, "UNKNOWN")

    def test_station_exclusion_exact_retry_and_cancel_disconnect(self):
        world = setup()
        command = DockCommand("charge", "C1", "dock-1", 5000, 0.1, 0.9)
        original = world.submit_dock(command)
        self.assertEqual(world.submit_dock(command), original)
        with self.assertRaises(PhysicsError):
            world.submit_dock(DockCommand("contend", "C2", "dock-1", 5000, 0.1, 0.9))
        world.advance(2000)
        self.assertGreater(pack(world).charge_input_wh, 0)
        world.cancel_dock("charge")
        before = pack(world).charge_input_wh
        world.advance(100)
        self.assertEqual(pack(world).charge_input_wh, before)

    def test_lost_native_latch_is_unknown_and_stops_monotonic_charge(self):
        world = setup()
        world.submit_dock(DockCommand("charge", "C1", "dock-1", 5000, 0.1, 0.9))
        world.advance(2000)
        before = pack(world).charge_input_wh
        self.assertGreater(before, 0)
        # Fault injection only: native latch loss, never a public model setter.
        world._data.eq_active[world._model.equality("C1.dock-1.latch").id] = 0
        world.advance(1)
        self.assertEqual(world.dock_status("charge").phase, "UNKNOWN")
        self.assertEqual(world.dock_status("charge").reason, "CONNECTION_LOST")
        self.assertEqual(pack(world).charge_input_wh, before)
        world.advance(50)
        self.assertEqual(pack(world).charge_input_wh, before)
        with self.assertRaises(PhysicsError):
            world.submit_dock(DockCommand("other", "C2", "dock-1", 100, 0.1, 0.9))

    def test_old_cancel_does_not_cancel_replacement_command(self):
        world = setup()
        first = DockCommand("first", "C1", "dock-1", 5000, 0.1, 0.9)
        world.submit_dock(first)
        world.cancel_dock("first")
        second = DockCommand("second", "C1", "dock-1", 5000, 0.1, 0.9)
        world.submit_dock(second)
        world.cancel_dock("first")
        world.advance(2000)
        self.assertEqual(world.dock_status("second").phase, "CHARGING")
        self.assertGreater(pack(world).charge_input_wh, 0)

    def test_misaligned_connector_does_not_charge(self):
        world = setup(aligned=False)
        world.submit_dock(DockCommand("misaligned", "C1", "dock-1", 500, 0.1, 0.9))
        world.advance(501)
        self.assertEqual(pack(world).charge_input_wh, 0)
        self.assertEqual(world.dock_status("misaligned").phase, "UNKNOWN")

    def test_target_uses_observed_lower_bound_and_releases_connection(self):
        world = setup()
        world.submit_dock(DockCommand("target", "C1", "dock-1", 5000, 0.1, 0.2))
        world.advance(3500)
        self.assertEqual(world.dock_status("target").phase, "COMPLETED")
        estimate = world.energy_observation("C1")
        self.assertGreater(estimate.soc_fraction - estimate.soc_error_fraction, 0.199)
        before = pack(world).charge_input_wh
        world.advance(20)
        self.assertEqual(pack(world).charge_input_wh, before)

    def test_completed_motion_retry_during_docking_returns_original_without_control(self):
        from engram_swarm.sim.controllers import MotionCommand

        world = setup()
        prior = MotionCommand("prior", "C1", "hold", None, 1000, 0)
        world.submit(prior)
        world.cancel("prior")
        world.advance(1000)
        stopped = world.command_status("prior")
        self.assertEqual(stopped.phase, "STOPPED")
        world.submit_dock(DockCommand("dock", "C1", "dock-1", 5000, 0.1, 0.9))
        before = world.checkpoint_state()
        self.assertEqual(world.submit(prior), stopped)
        with self.assertRaisesRegex(PhysicsError, "IDEMPOTENCY_CONFLICT"):
            world.submit(replace(prior, max_duration_ticks=500))
        with self.assertRaisesRegex(PhysicsError, "DOCK_EXECUTION_ACTIVE"):
            world.submit(replace(prior, execution_id="new"))
        self.assertEqual(world.checkpoint_state(), before)

    def test_docking_excludes_motion_and_execution_id_reuse(self):
        from engram_swarm.sim.controllers import MotionCommand

        world = setup()
        world.submit_dock(DockCommand("shared", "C1", "dock-1", 5000, 0.1, 0.9))
        for command in (
            MotionCommand("move", "C1", "navigate", "work-c1", 100, 0.1),
            MotionCommand("shared", "C2", "navigate", "work-c2", 100, 0.1),
        ):
            with self.assertRaises(PhysicsError):
                world.submit(command)
