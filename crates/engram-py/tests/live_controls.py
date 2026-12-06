"""Public API regressions for live control ordering, replay and receipt encoding."""
import json
import os
import sqlite3
import tempfile
import time
import unittest
from pathlib import Path
from _engram_native import NativeKernel


class ControlTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.path = str(Path(directory.name) / "ledger.db")
        self.kernel = NativeKernel(self.path, 'permit(principal,action,resource);', "robot-a")
        for name, kind in [("EStopActive", "boolean"), ("GuardMode", "string")]:
            self.kernel.register_predicate(name, json.dumps({"type": kind}))
        self.start = time.time_ns() - 100_000

    def observe(self, name, value, at):
        return self.kernel.append_observation("robot-a", name, json.dumps(value), "robot-a", 1.0, at)

    def decision(self):
        return self.kernel.authorize_action(json.dumps(dict(
            action="read", robot_id="robot-a", target_entity="robot-a", risk_class="LOW",
            degraded_mode="NORMAL", world_time_ns=time.time_ns(),
            context={"z": [{"b": 125, "a": -3}], "a": "test"})))

    def test_equal_time_controls(self):
        for name, lower, higher in [("EStopActive", False, True), ("GuardMode", "CAUTION", "FAIL_CLOSED")]:
            t = self.start
            first = self.observe(name, lower, t)
            self.assertEqual(self.observe(name, lower, t), first)
            restrictive = self.observe(name, higher, t)
            self.assertEqual(self.observe(name, higher, t), restrictive)
            self.assertEqual(self.observe(name, lower, t), first)
            with self.assertRaises(ValueError):
                self.kernel.append_observation("robot-a", name, json.dumps(lower), "robot-a", 0.5, t)
            self.assertEqual(json.loads(self.kernel.query_belief("robot-a", name))["value"], higher)
            self.observe(name, lower, t + 1)
            before = json.loads(first)["record_time_ns"]
            self.assertEqual(json.loads(self.kernel.query_belief("robot-a", name, t, before))["value"], lower)
            self.assertEqual(json.loads(self.kernel.query_belief("robot-a", name, t))["value"], higher)
            self.assertEqual(self.observe(name, higher, t), restrictive)
        self.assertEqual(len(json.loads(self.kernel.list_events())), 6)

    def test_sorted_receipt(self):
        event = self.observe("EStopActive", False, self.start)
        for raw in [event, self.decision()]:
            obj = json.loads(raw)
            self.assertTrue(self.kernel.verify_receipt(json.dumps(obj, sort_keys=True)))
            fields = ["ed25519_signature"] + (["emp_hex"] if "emp_hex" in obj else [])
            for name in fields:
                alternate = dict(obj, **{name: obj[name].upper()})
                self.assertFalse(self.kernel.verify_receipt(json.dumps(alternate, sort_keys=True)))
            if "allow" in obj:
                obj["belief_snapshot"]["EStopActive"][0]["value"] = True
            else:
                obj["value"] = True
            self.assertFalse(self.kernel.verify_receipt(json.dumps(obj, sort_keys=True)))

    def test_all_degraded_mode_levels_need_newer_recovery(self):
        modes = ["NORMAL", "CAUTION", "ABSTAIN_PROTECTED", "FAIL_CLOSED"]
        for mode in modes:
            self.observe("GuardMode", mode, self.start)
            self.assertEqual(json.loads(self.decision())["degraded_mode"], mode)
        for lower in modes[:-1]:
            self.observe("GuardMode", lower, self.start)
            self.assertEqual(json.loads(self.decision())["degraded_mode"], "FAIL_CLOSED")
        self.observe("GuardMode", "NORMAL", self.start + 1)
        self.assertEqual(json.loads(self.decision())["degraded_mode"], "NORMAL")

    def test_control_lookup_ignores_ordinary_robot_history(self):
        self.kernel.register_predicate("Reading", '{"type":"integer"}')
        for i in range(10001):
            self.observe("Reading", i, self.start + i)
        self.observe("EStopActive", True, time.time_ns())
        self.assertTrue(json.loads(self.kernel.query_belief("robot-a", "EStopActive"))["value"])
        request = dict(action="read", robot_id="robot-a", target_entity="another-target",
                       risk_class="LOW", degraded_mode="NORMAL", world_time_ns=time.time_ns())
        self.assertIn("ESTOP_ACTIVE", json.loads(self.kernel.authorize_action(json.dumps(request)))["reasons"])

    def test_signed_negative_zero_is_bound_in_emp_metadata(self):
        raw = self.kernel.append_observation("robot-a", "EStopActive", "false",
                                             "robot-a", 1.0, self.start,
                                             metadata_json='{"z":-0.0,"a":[4.25]}')
        changed = json.loads(raw)
        self.assertTrue(self.kernel.verify_receipt(json.dumps(changed, sort_keys=True)))
        changed["metadata"]["z"] = 0.0
        self.assertFalse(self.kernel.verify_receipt(json.dumps(changed, sort_keys=True)))

    def test_journal_only_writer_and_checkpoint_rollback(self):
        # Fork a private copy to prepare another valid receipt from this signer.
        self.observe("EStopActive", False, self.start - 1)
        def signed_on_branch(suffix, value):
            alternate = self.path + suffix
            with sqlite3.connect(self.path) as source, sqlite3.connect(alternate) as copy:
                source.backup(copy)
            os.chmod(alternate, 0o600)
            peer = NativeKernel(alternate, None, "robot-a")
            return peer.append_observation("robot-a", "EStopActive", json.dumps(value),
                                           "robot-a", 1.0, self.start)
        stop = signed_on_branch(".stop", True)
        clear = signed_on_branch(".clear", False)
        with sqlite3.connect(self.path) as db:
            # Pre-checkpoint writers only insert into the immutable journal.
            for raw in [stop, clear]:
                rec = json.loads(raw)
                db.execute("INSERT INTO kernel_event(id,entity,predicate,world,recorded,receipt) VALUES (?,?,?,?,?,?)",
                           (rec["event_id"], rec["entity_id"], rec["predicate"], rec["world_time_ns"],
                            rec["record_time_ns"], raw))
            db.execute("CREATE TRIGGER test_fail BEFORE UPDATE ON kernel_control_head "
                       "BEGIN SELECT RAISE(ABORT,'injected checkpoint failure'); END")
        self.assertTrue(json.loads(self.kernel.query_belief("robot-a", "EStopActive"))["value"])
        with self.assertRaises(ValueError):
            self.observe("EStopActive", False, self.start + 1)
        with sqlite3.connect(self.path) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM kernel_event").fetchone()[0], 3)
            db.execute("DROP TRIGGER test_fail")
            db.execute("DELETE FROM kernel_control_head")
        # Bootstrapping from the journal also works for cross-kernel reads.
        other = NativeKernel(self.path, None, "robot-b")
        self.assertTrue(json.loads(other.query_belief("robot-a", "EStopActive"))["value"])
        self.kernel = NativeKernel(self.path, None, "robot-a")
        self.assertIn("ESTOP_ACTIVE", json.loads(self.decision())["reasons"])

    def test_long_stream_recovery_and_history(self):
        for i in range(10051):
            self.observe("EStopActive", False, self.start + i)
        stop = self.observe("EStopActive", True, time.time_ns())
        self.assertIn("ESTOP_ACTIVE", json.loads(self.decision())["reasons"])
        self.kernel = NativeKernel(self.path, None, "robot-a")
        self.assertTrue(json.loads(self.kernel.query_belief("robot-a", "EStopActive"))["value"])
        self.observe("EStopActive", False, time.time_ns())
        self.assertTrue(json.loads(self.decision())["allow"])
        self.assertTrue(json.loads(self.kernel.query_belief(
            "robot-a", "EStopActive", record_time_ns=json.loads(stop)["record_time_ns"]))["value"])
        with sqlite3.connect(self.path) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM kernel_event").fetchone()[0], 10053)


if __name__ == "__main__":
    unittest.main()
