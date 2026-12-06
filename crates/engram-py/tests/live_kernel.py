"""Exercise the release extension against a private SQLite WAL database."""
import json
import math
import sqlite3
import statistics
import tempfile
import time
from pathlib import Path
from _engram_native import NativeKernel

def run():
    with tempfile.TemporaryDirectory() as directory:
        path = str(Path(directory) / "ledger.db")
        policy = ('permit(principal == Robot::"robot-a", action == Action::"move", resource);'
                  'permit(principal == Authority::"operator", action == Action::"correct_belief", resource);')
        k = NativeKernel(path, policy, "robot-a")
        for predicate, type_ in [("ToolState", "string"), ("ManifestDigest", "string"), ("EStopActive", "boolean")]:
            k.register_predicate(predicate, json.dumps({"type": type_}))
        t = time.time_ns()
        hash_ = "sha256:" + "ab" * 32
        def observe(entity, predicate, value, zone=None):
            receipt = k.append_observation(entity, predicate, json.dumps(value), "robot-a", 0.98, t, hash_, zone)
            assert k.verify_receipt(receipt)
            return json.loads(receipt)
        observe("robot-a", "EStopActive", False)
        observe("robot-a", "ManifestDigest", hash_)
        first = observe("tool", "ToolState", "ready", "cell-1")
        late = observe("tool", "ToolState", "busy", "cell-1")
        request = json.dumps(dict(action="move", robot_id="robot-a", target_entity="tool",
                                  risk_class="PROTECTED", degraded_mode="NORMAL", world_time_ns=t,
                                  action_bytes_hex="0123", frame_hashes=[hash_], estop_active=False,
                                  manifest_digest=hash_, zone="cell-1", lease_ttl_ms=1000))
        held = json.loads(k.authorize_action(request))
        assert held["verdict"] == "HOLD", held
        assert json.loads(k.query_belief("tool", "ToolState"))["status"] == "DISPUTED"
        assert json.loads(k.compile_memory("inspect", ["tool", "missing"]))["beliefs"][0]["status"] == "UNKNOWN"
        try:
            k.correct_belief("tool", "ToolState", '"ready"', "other", "test", t)
        except ValueError:
            pass
        else:
            raise AssertionError("unauthorized correction accepted")
        corr = k.correct_belief("tool", "ToolState", '"ready"', "operator", "direct inspection", t)
        assert k.verify_receipt(corr)
        times, cpu_times = [], []
        for _ in range(100):
            start, cpu = time.perf_counter_ns(), time.thread_time_ns()
            receipt = k.authorize_action(request)
            times.append((time.perf_counter_ns() - start) / 1e6)
            cpu_times.append((time.thread_time_ns() - cpu) / 1e6)
            decision = json.loads(receipt)
            assert decision["allow"], decision
            assert k.verify_receipt(json.dumps(decision, sort_keys=True))
        changed = dict(decision, verdict="HOLD")
        assert not k.verify_receipt(json.dumps(changed))
        assert not NativeKernel().verify_receipt(receipt)
        for record, status in [(first, "KNOWN"), (late, "DISPUTED")]:
            assert json.loads(k.query_belief("tool", "ToolState", t, record["record_time_ns"]))["status"] == status
        assert json.loads(k.query_belief("tool", "ToolState", t-1))["status"] == "UNKNOWN"
        proof = json.loads(k.export_proof_bundle(decision["decision_id"]))
        assert len(proof["claims"]) == 5 and proof["receipt"] == decision and proof["policy"]["cedar"] == policy
        reopened = NativeKernel(path, policy, "robot-a")
        assert reopened.verify_receipt(receipt) and json.loads(reopened.query_belief("tool", "ToolState"))["value"] == "ready"
        for change, reason in [
            ({"lease_ttl_ms": 0}, "LEASE_EXPIRED"),
            ({"degraded_mode": "CAUTION"}, "DEGRADED_MODE"),
            ({"world_time_ns": t - 100_000_000_000}, "FRESHNESS_REQUIRED"),
            ({"frame_hashes": ["a" * 64]}, "FRAME_EVIDENCE_REQUIRED"),
            ({"robot_id": "robot-b"}, "ROBOT_SCOPE_MISMATCH"),
            ({"manifest_digest": "b" * 64}, "MANIFEST_UNVERIFIED"),
        ]:
            refusal = k.authorize_action(json.dumps(json.loads(request) | change))
            assert not json.loads(refusal)["allow"] and reason in json.loads(refusal)["reasons"]
            assert k.verify_receipt(refusal)
        with sqlite3.connect(path) as db:
            wire_robot = db.execute("SELECT robot FROM kernel_alias").fetchone()[0]
        by_wire_id = NativeKernel(path, None, wire_robot)
        wire_request = json.dumps(json.loads(request) | {"robot_id": wire_robot})
        assert json.loads(by_wire_id.authorize_action(wire_request))["allow"]
        stop_time = time.time_ns()
        k.append_observation("robot-a", "EStopActive", "true", "robot-a", 1.0, stop_time)
        stop = json.loads(k.authorize_action(request))
        assert stop["verdict"] == "DENY" and "ESTOP_ACTIVE" in stop["reasons"]
        stop_bundle = json.loads(k.export_proof_bundle(stop["decision_id"]))
        stop_parents = stop["estop_belief"]["supporting_event_ids"]
        parents = {i for c in stop_bundle["claims"] if c["event_id"] in stop_parents for i in c["supersedes"]}
        assert {c["event_id"] for c in stop_bundle["control_ancestors"]} == parents
        assert all(k.verify_receipt(json.dumps(c, sort_keys=True)) for c in stop_bundle["control_ancestors"])
        assert "ESTOP_ACTIVE" in json.loads(by_wire_id.authorize_action(wire_request))["reasons"]
        assert json.loads(by_wire_id.query_belief(wire_robot, "EStopActive"))["value"] is True
        assert not json.loads(k.query_belief("robot-a", "EStopActive", t))["value"]
        try:
            k.append_observation("robot-a", "EStopActive", "false", "robot-a", 1.0, t)
        except ValueError:
            pass
        else:
            raise AssertionError("out-of-order E-stop release accepted")
        by_wire_id.append_observation(wire_robot, "EStopActive", "false", wire_robot, 1.0, time.time_ns())
        assert json.loads(k.authorize_action(request))["allow"]
        NativeKernel(path, "forbid(principal,action,resource);", wire_robot)
        stale = json.loads(k.authorize_action(request))
        assert not stale["allow"] and "AUTHORITY_EPOCH_CHANGED" in stale["reasons"]
        assert len(json.loads(k.list_events(entity_id="tool"))) == 3
        with sqlite3.connect(path) as db:
            assert db.execute("PRAGMA journal_mode").fetchone() == ("wal",)
            db.execute("DROP TRIGGER kernel_decision_no_update")
            proof["policy"]["cedar"] = "permit(principal,action,resource);"
            db.execute("UPDATE kernel_decision SET proof=? WHERE id=?", (json.dumps(proof), decision["decision_id"]))
        try:
            reopened.export_proof_bundle(decision["decision_id"])
        except ValueError:
            pass
        else:
            raise AssertionError("tampered policy exported as signed proof")
        p95 = lambda xs: sorted(xs)[math.ceil(0.95 * len(xs)) - 1]
        print(f"100 authorize_action calls and signatures verified. Wall p50={statistics.median(times):.6f} ms p95={p95(times):.6f} ms. CPU p50={statistics.median(cpu_times):.6f} ms p95={p95(cpu_times):.6f} ms.")
        assert p95(cpu_times) <= 8

if __name__ == "__main__":
    run()
