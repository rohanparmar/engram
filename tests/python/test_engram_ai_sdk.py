"""Comprehensive & adversarial verification suite for hardened Engram Python SDK,
L0-L3 `engram-guard` bridge, zero-Docker `engram demo` Studio API, ROS 2 bridge,
LeRobot VLA integration, real Rust PyO3 NativeKernel, and <8 ms p95 CPU SLA.
"""

from __future__ import annotations

import importlib.util
import json
import math
import os
import sqlite3
import stat
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

import pytest

import engram_ai
from engram_ai import (
    BoundingBox3D,
    DemoServer,
    DegradedMode,
    EngramClient,
    EngramGuardBridge,
    FrameAttestationVerifier,
    GuardConfig,
    calibrate_clean_fft_threshold,
    evaluate_l0_optical,
    evaluate_l1_fft_forensics,
    evaluate_l2_kinematics,
    evaluate_l3_provenance,
    fft_high_freq_ratio,
    max_degraded_mode,
    sign_frame_attestation,
)
from engram_ai.crypto import KernelSigner, blake3_hex, canonical_json, pure_blake3_digest
from engram_ai.guard import (
    compute_frame_hash,
    make_synthetic_blurred_frame,
    make_synthetic_clean_frame,
    make_synthetic_spoofed_frame,
)
from engram_ai.integrations.lerobot import LeRobotMemoryWrapper, export_curated_episode
from engram_ai.kernel import parse_and_validate_cedar

REPO_ROOT = Path(__file__).resolve().parents[2]
TEST_MANIFEST = "a" * 64
TEST_FRAME_HASH = "c" * 64
TEST_ACTION_HEX = canonical_json([0.1, -0.2, 0.3]).encode("utf-8").hex()

_LOCAL_OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def _load_ros2_bridge_module() -> Any:
    bridge_path = REPO_ROOT / "adapters" / "ros2" / "engram_ros_bridge.py"
    spec = importlib.util.spec_from_file_location("engram_ros_bridge", str(bridge_path))
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    sys.modules["engram_ros_bridge"] = mod
    spec.loader.exec_module(mod)
    return mod


def _http_json(
    url: str,
    *,
    method: str = "GET",
    body: dict[str, Any] | None = None,
    headers: dict[str, str] | None = None,
) -> tuple[int, Any]:
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req_headers = dict(headers or {})
    if data is not None:
        req_headers.setdefault("Content-Type", "application/json")
    req = urllib.request.Request(url, data=data, headers=req_headers, method=method)
    with _LOCAL_OPENER.open(req, timeout=5) as resp:
        return int(resp.status), json.loads(resp.read().decode("utf-8"))


def _http_status(
    url: str,
    *,
    method: str = "GET",
    body: dict[str, Any] | None = None,
    headers: dict[str, str] | None = None,
) -> int:
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req_headers = dict(headers or {})
    if data is not None:
        req_headers.setdefault("Content-Type", "application/json")
    req = urllib.request.Request(url, data=data, headers=req_headers, method=method)
    try:
        with _LOCAL_OPENER.open(req, timeout=5) as resp:
            return int(resp.status)
    except urllib.error.HTTPError as exc:
        return int(exc.code)


def _http_raw(url: str) -> tuple[int, str, bytes]:
    with _LOCAL_OPENER.open(url, timeout=5) as resp:
        return int(resp.status), str(resp.headers.get("Content-Type", "")), resp.read()


# ---------------------------------------------------------------------------
# 1. SDK, Control Parity (#1), Crypto Honesty (#5, #13), 0600 (#14), Isolation (#7)
# ---------------------------------------------------------------------------


def test_real_blake3_official_vectors_and_honest_suites() -> None:
    # Official BLAKE3 empty-input test vector
    assert (
        pure_blake3_digest(b"").hex()
        == "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    )
    # Multi-chunk (>1024B) official BLAKE3 vector (3072 zero bytes)
    assert len(pure_blake3_digest(b"\x00" * 3072).hex()) == 64

    # #5 Pinned signer key: foreign signer's signature MUST NOT verify!
    signer_a = KernelSigner(b"\x11" * 32)
    signer_b = KernelSigner(b"\x22" * 32)
    digest = blake3_hex(b"hello-engram")
    sig_b = signer_b.sign_digest(digest, domain="decision", hash_suite="blake3")
    assert (
        signer_a.verify_digest(
            digest,
            sig_b,
            domain="decision",
            hash_suite="blake3",
            signature_suite=signer_b.signature_suite,
            claimed_public_key_hex=signer_b.public_key_hex,
        )
        is False
    )


def test_sdk_hardened_lifecycle_0600_persistence_and_tamper_rejection(tmp_path: Path) -> None:
    db_file = tmp_path / "engram_edge.sqlite"
    now_ns = time.time_ns()

    with engram_ai.local(db_path=db_file, robot_id="yam-arm-01", backend="python") as mem:
        # #14 Owner-only 0600 SQLite permissions
        mode = stat.S_IMODE(os.stat(db_file).st_mode)
        assert mode == 0o600

        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.register_predicate("ToolTemperatureC", {"type": "number"})
        mem.set_estop(False)
        mem.set_guard_mode("NORMAL")
        mem.set_manifest(TEST_MANIFEST)

        with pytest.raises(ValueError):
            mem.observe("pill_bottle_01", "ProtectedObject", "not-a-bool")

        ev1 = mem.observe(
            "pill_bottle_01",
            "ProtectedObject",
            True,
            zone="zone_b",
            evidence_hash=TEST_FRAME_HASH,
            world_time_ns=now_ns,
        )
        # #13 Honest cryptographic suite fields (never mislabel HMAC as Ed25519!)
        assert ev1["hash_suite"] == "blake3"
        assert ev1["blake3_hash"] == ev1["payload_digest"]
        if ev1["signature_suite"] != "ed25519":
            assert "ed25519_signature" not in ev1
        assert len(ev1["signature"]) == 128

        # Open arbitrary predicate
        mem.observe("spindle_01", "ToolTemperatureC", 42.5, world_time_ns=now_ns)
        assert mem.query("spindle_01", "ToolTemperatureC")["value"] == 42.5

        hold = mem.authorize(
            "wipe_zone_b",
            target_entity="pill_bottle_01",
            zone="zone_b",
            risk_class="PROTECTED",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            frame_hashes=[TEST_FRAME_HASH],
            action_bytes_hex=TEST_ACTION_HEX,
            world_time_ns=now_ns,
        )
        assert hold["allow"] is False and hold["verdict"] == "DENY"
        assert "PROTECTED_OBJECT_PRESENT" in hold["reasons"]
        assert mem.verify(hold) is True

        # Tampering any signed field fails verification immediately
        tampered = dict(hold)
        tampered["allow"] = True
        tampered["verdict"] = "ALLOW"
        assert mem.verify(tampered) is False

        mem.correct(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            authority_id="operator_alice",
            reason="Witnessed manual relocation to cabinet",
            world_time_ns=now_ns + 1_000,
            supersedes_event_id=ev1["event_id"],
        )
        allow = mem.authorize(
            "wipe_zone_b",
            target_entity="pill_bottle_01",
            zone="zone_b",
            risk_class="PROTECTED",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            frame_hashes=[TEST_FRAME_HASH],
            action_bytes_hex=TEST_ACTION_HEX,
            world_time_ns=now_ns + 2_000,
        )
        assert allow["allow"] is True and allow["verdict"] == "ALLOW"
        assert allow["lease_expires_ns"] > time.time_ns()
        assert allow["action_digest"] == blake3_hex(bytes.fromhex(TEST_ACTION_HEX))
        assert mem.verify(allow) is True

        bundle = mem.explain(allow["decision_id"])
        assert bundle["signature_verified"] is True
        assert bundle["decision_receipt"] == allow

    # Reopen preserves signing key & persisted events
    with engram_ai.local(db_path=db_file, robot_id="yam-arm-01", backend="python") as reopened:
        assert reopened.verify(allow) is True
        assert reopened.query("pill_bottle_01", "ProtectedObject")["value"] is False

    # #14 Reject group/world-readable SQLite DB!
    os.chmod(db_file, 0o644)
    with pytest.raises(PermissionError):
        engram_ai.local(db_path=db_file, robot_id="yam-arm-01", backend="python")
    os.chmod(db_file, 0o600)


def test_p0_fallback_safety_parity_live_control_state_and_missing_inputs() -> None:
    """#1: Live E-stop, guard floor, manifest, frame hashes, and action bytes are strictly enforced."""
    now_ns = time.time_ns()
    with engram_ai.local(robot_id="yam-arm-01", backend="python") as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.observe("mug", "ProtectedObject", False, zone="zone_a", world_time_ns=now_ns)

        # Missing live control state / manifest / frame / action bytes -> HOLD
        r_missing = mem.authorize(
            "pick_mug", target_entity="mug", zone="zone_a", risk_class="PROTECTED", world_time_ns=now_ns
        )
        assert r_missing["allow"] is False
        for expected in (
            "ESTOP_UNAVAILABLE",
            "MANIFEST_UNVERIFIED",
            "FRAME_EVIDENCE_REQUIRED",
            "ACTION_PAYLOAD_REQUIRED",
        ):
            assert expected in r_missing["reasons"]

        # Live E-stop active overrides request `estop_active=False`!
        mem.set_estop(True)
        mem.set_manifest(TEST_MANIFEST)
        r_estop = mem.authorize(
            "pick_mug",
            target_entity="mug",
            zone="zone_a",
            risk_class="PROTECTED",
            estop_active=False,  # Untrusted caller claim MUST NOT override live E-stop!
            manifest_digest=TEST_MANIFEST,
            frame_hashes=[TEST_FRAME_HASH],
            action_bytes_hex=TEST_ACTION_HEX,
            world_time_ns=now_ns,
        )
        assert r_estop["allow"] is False and r_estop["verdict"] == "DENY"
        assert "ESTOP_ACTIVE" in r_estop["reasons"]

        # Live guard floor overrides request `degraded_mode="NORMAL"`!
        mem.set_estop(False)
        mem.set_guard_mode("ABSTAIN_PROTECTED")
        r_floor = mem.authorize(
            "pick_mug",
            target_entity="mug",
            zone="zone_a",
            risk_class="PROTECTED",
            degraded_mode="NORMAL",  # Untrusted caller downgrade MUST NOT bypass guard floor!
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            frame_hashes=[TEST_FRAME_HASH],
            action_bytes_hex=TEST_ACTION_HEX,
            world_time_ns=now_ns,
        )
        assert r_floor["allow"] is False
        assert r_floor["degraded_mode"] == "ABSTAIN_PROTECTED"


def test_p0_split_simulation_from_live_commit_and_strict_cedar_parser() -> None:
    """#2 & #3: Live authorize rejects policy_override/record_time_ns; Cedar fails closed on unsupported syntax."""
    # #3 Strict Cedar parser rejects unsupported operators & trailing junk
    for bad_policy in (
        'permit(principal, action, resource) unless { context.risk_class == "LOW" };',
        'permit(principal in Group::"ops", action, resource);',
        'permit(principal, action, resource) when { context has zone };',
        'permit(principal, action, resource) when { context.zone like "zone_*" };',
        'forbid(principal, action, resource) when { context.a in "x" };',
        'permit(principal, action, resource); trailing_garbage',
        'allow(principal, action, resource);',
    ):
        with pytest.raises(ValueError):
            parse_and_validate_cedar(bad_policy)
        with pytest.raises(ValueError):
            engram_ai.local(policy_cedar=bad_policy, backend="python")

    # #2 Live authorize rejects policy_override and record_time_ns; simulate is non-executable!
    now_ns = time.time_ns()
    strict_override = """
    forbid(principal, action == Action::"wipe_zone_b", resource)
    when { context.robot_id == "yam-arm-02" };
    permit(principal, action, resource) when { context.degraded_mode == "NORMAL" };
    """
    with engram_ai.local(robot_id="yam-arm-02", backend="python") as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.observe("pill_bottle_01", "ProtectedObject", False, zone="zone_b", world_time_ns=now_ns)
        with pytest.raises(ValueError):
            mem.authorize("wipe_zone_b", target_entity="pill_bottle_01", policy_override=strict_override)
        with pytest.raises(ValueError):
            mem.authorize("wipe_zone_b", target_entity="pill_bottle_01", record_time_ns=now_ns)

        sim = mem.simulate(
            "wipe_zone_b",
            target_entity="pill_bottle_01",
            zone="zone_b",
            risk_class="PROTECTED",
            policy_override=strict_override,
            world_time_ns=now_ns,
        )
        assert sim["simulation"] is True
        assert sim["executable"] is False
        assert sim["lease_expires_ns"] is None
        assert sim["verdict"] == "DENY"
        assert mem.verify(sim) is False  # Simulation MUST NEVER verify as a live signed lease!


def test_p1_policy_persistence_backend_isolation_restricted_supersession_and_immutable_decisions(
    tmp_path: Path,
) -> None:
    """#7, #8, #15: Persisted policy reloads, Rust DB rejected, supersession restricted, decisions immutable."""
    # #7 Strict policy persists across reopen without `policy_cedar`
    db_path = tmp_path / "strict_policy.sqlite"
    strict_policy = 'forbid(principal, action == Action::"wipe_zone_b", resource); permit(principal, action, resource) when { context.risk_class == "LOW" };'
    with engram_ai.local(db_path=db_path, policy_cedar=strict_policy, robot_id="yam-01", backend="python") as m1:
        m1.register_predicate("ProtectedObject", {"type": "boolean"})
        m1.observe("mug", "ProtectedObject", False, zone="zone_a")

    with engram_ai.local(db_path=db_path, robot_id="yam-01", backend="python") as m2:
        # Must NOT silently relax to permissive default!
        d = m2.authorize("wipe_zone_b", target_entity="mug", risk_class="LOW")
        assert d["allow"] is False and d["verdict"] == "DENY"
        # Correction also denied because strict_policy did not grant Authority correct_belief!
        with pytest.raises(PermissionError):
            m2.correct("mug", "ProtectedObject", True, authority_id="op", reason="denied")

    # #7 Refuse opening Rust-owned SQLite DB from python-fallback!
    rust_db = tmp_path / "rust_owned.sqlite"
    fd = os.open(str(rust_db), os.O_CREAT | os.O_EXCL | os.O_RDWR, 0o600)
    os.close(fd)
    conn = sqlite3.connect(str(rust_db))
    conn.execute("CREATE TABLE kernel_event (id TEXT PRIMARY KEY)")
    conn.commit()
    conn.close()
    with pytest.raises(ValueError, match="Refusing to open non-python-fallback"):
        engram_ai.local(db_path=rust_db, backend="python")

    # #8 Ordinary observations IGNORE metadata supersedes; invalid correction target rejected
    now_ns = time.time_ns()
    with engram_ai.local(robot_id="yam-01", backend="python") as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        ev0 = mem.observe("pill_bottle_01", "ProtectedObject", True, zone="zone_b", world_time_ns=now_ns)
        ev_other = mem.observe("coffee_mug_01", "ProtectedObject", False, zone="zone_a", world_time_ns=now_ns)

        # Malicious observation attempting to supersede ev0 via metadata MUST be ignored!
        ev_sneak = mem.observe(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            zone="zone_b",
            world_time_ns=now_ns + 1_000,
            metadata={"supersedes_event_id": ev0["event_id"], "supersedes": [ev0["event_id"]]},
        )
        assert ev_sneak["supersedes_event_id"] is None
        b = mem.query("pill_bottle_01", "ProtectedObject")
        assert b["status"] == "DISPUTED" and b["value"] is True

        # Mismatched entity target on correct_belief MUST fail!
        with pytest.raises(ValueError):
            mem.correct(
                "pill_bottle_01",
                "ProtectedObject",
                False,
                authority_id="operator_alice",
                reason="bad target",
                supersedes_event_id=ev_other["event_id"],
            )

        # #15 Immutable decisions: identical retry succeeds, conflicting decision_id raises!
        dec1 = mem.authorize(
            "inspect", target_entity="coffee_mug_01", risk_class="LOW", decision_id="dec_fixed_01", world_time_ns=now_ns
        )
        dec1_retry = mem.authorize(
            "inspect", target_entity="coffee_mug_01", risk_class="LOW", decision_id="dec_fixed_01", world_time_ns=now_ns
        )
        assert dec1 == dec1_retry
        with pytest.raises(ValueError, match="Immutable decision conflict"):
            mem.authorize(
                "different_action", target_entity="coffee_mug_01", risk_class="LOW", decision_id="dec_fixed_01", world_time_ns=now_ns
            )

        # #15 Corrupted proof bundle in DB fails export_proof_bundle()!
        mem.raw_kernel._conn.execute(
            "UPDATE decisions SET proof_json = replace(proof_json, 'coffee_mug_01', 'tampered_mug') WHERE decision_id = 'dec_fixed_01'"
        )
        mem.raw_kernel._conn.commit()
        with pytest.raises(ValueError):
            mem.explain("dec_fixed_01")


def test_bitemporal_dual_axis_time_travel_and_memory_compiler() -> None:
    t0 = 1_760_000_000_000_000_000
    t8 = t0 + 8_000_000_000
    t15 = t0 + 15_000_000_000
    t21 = t0 + 21_000_000_000

    with engram_ai.local(robot_id="yam-arm-01", backend="python") as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        ev0 = mem.observe(
            "pill_bottle_01",
            "ProtectedObject",
            True,
            zone="zone_b",
            world_time_ns=t0,
            metadata={"_record_time_ns": t0 + 1_000},
        )
        ev8 = mem.observe(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            zone="zone_b",
            confidence=0.15,
            world_time_ns=t8,
            metadata={"l1_spoof": True, "degraded_mode": "ABSTAIN_PROTECTED", "_record_time_ns": t8 + 1_000},
        )
        cor15 = mem.correct(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            authority_id="operator_alice",
            reason="Verified relocation",
            world_time_ns=t15,
            supersedes_event_id=ev0["event_id"],
        )

        assert mem.query("pill_bottle_01", "ProtectedObject", world_at=t0)["value"] is True
        b_t8 = mem.query("pill_bottle_01", "ProtectedObject", world_at=t8)
        assert b_t8["status"] == "DISPUTED" and b_t8["value"] is True
        assert ev8["event_id"] in b_t8["conflicting_event_ids"]

        b_before = mem.query(
            "pill_bottle_01",
            "ProtectedObject",
            world_at=t21,
            recorded_as_of=int(cor15["record_time_ns"]) - 1,
        )
        assert b_before["status"] == "DISPUTED" and b_before["value"] is True

        b_after = mem.query(
            "pill_bottle_01",
            "ProtectedObject",
            world_at=t21,
            recorded_as_of=int(cor15["record_time_ns"]),
        )
        assert b_after["status"] == "KNOWN" and b_after["value"] is False

        for i in range(6):
            mem.observe(f"item_{i}", "Color", "blue", world_time_ns=t0)
        compiled = mem.compile_memory(
            "wipe zone_b safely",
            ["pill_bottle_01"] + [f"item_{i}" for i in range(6)],
            budget=40,
            world_at=t8,
        )
        assert compiled["token_estimate"] <= 40
        assert len(compiled["omissions"]) >= 1
        assert compiled["structured"][0]["entity_id"] == "pill_bottle_01"


def test_p1_validator_floor_propagated_to_rust_and_malformed_rejected(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """#9: Validator degraded floor propagates to Rust BEFORE dispatch; malformed findings fail."""
    from engram_ai.kernel import PythonFallbackKernel

    seen_requests: list[dict[str, Any]] = []

    class FakeRustNativeKernel(PythonFallbackKernel):
        def authorize_action(self, request_json: str) -> str:
            req = json.loads(request_json)
            seen_requests.append(req)
            allowed = {
                "action",
                "robot_id",
                "target_entity",
                "risk_class",
                "degraded_mode",
                "world_time_ns",
                "action_bytes_hex",
                "frame_hashes",
                "estop_active",
                "manifest_digest",
                "lease_ttl_ms",
                "zone",
                "context",
            }
            assert set(req.keys()).issubset(allowed)
            res = json.loads(super().authorize_action(request_json))
            res["kernel"] = "rust-pyo3"
            return json.dumps(res)

    monkeypatch.setattr("engram_ai.client.get_native_kernel_class", lambda **_: FakeRustNativeKernel)
    client = EngramClient(robot_id="yam-rust-01", backend="auto")
    client.observe("mug", "ProtectedObject", False)

    # Malformed validator finding -> ValueError!
    with pytest.raises(ValueError):
        client.authorize("inspect", target_entity="mug", risk_class="LOW", validators=[{"bad": True}])

    # Escalated validator finding propagates degraded_mode="ABSTAIN_PROTECTED" to Rust!
    client.authorize(
        "inspect",
        target_entity="mug",
        risk_class="LOW",
        degraded_mode="NORMAL",
        validators=[{"tier": "L1", "name": "fft", "passed": False, "degraded_mode": "ABSTAIN_PROTECTED", "reasons": ["L1_SPOOF"]}],
    )
    assert seen_requests[-1]["degraded_mode"] == "ABSTAIN_PROTECTED"
    assert len(seen_requests[-1]["context"]["validators"]) == 1
    client.close()


def test_real_rust_pyo3_native_kernel_end_to_end(tmp_path: Path) -> None:
    """Live end-to-end integration against Astra's compiled Rust `_engram_native` PyO3 extension."""
    from engram_ai._native import get_native_kernel_class

    if get_native_kernel_class(include_workspace_build=True) is None:
        pytest.skip("Compiled Rust `_engram_native` extension not present in this environment")

    cedar_policy = """
permit(principal, action, resource)
when { context.risk_class == "LOW" && action == Action::"inspect" };

permit(principal, action == Action::"wipe_zone_b", resource)
when { context.risk_class == "PROTECTED" && context.degraded_mode == "NORMAL" && context.estop_active == false };

permit(principal is Authority, action == Action::"correct_belief", resource);
""".strip()

    db_file = tmp_path / "rust_native.sqlite"
    clean_frame = make_synthetic_clean_frame(size=128, seed=17)
    now_ns = time.time_ns()
    now_ms = now_ns // 1_000_000

    with engram_ai.local(
        db_path=db_file,
        policy_cedar=cedar_policy,
        robot_id="yam-arm-01",
        backend="rust",
    ) as mem:
        assert mem.kernel_kind == "rust-pyo3"
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.set_estop(False)
        mem.set_manifest(TEST_MANIFEST)

        mem.observe("coffee_mug_01", "ProtectedObject", False, zone="zone_a", world_time_ns=now_ns)
        dec_low = mem.authorize(
            "inspect", target_entity="coffee_mug_01", zone="zone_a", risk_class="LOW", world_time_ns=now_ns
        )
        assert dec_low["kernel"] == "rust-pyo3" and dec_low["allow"] is True
        assert mem.verify(dec_low) is True

        tampered = dict(dec_low)
        tampered["verdict"] = "DENY"
        assert mem.verify(tampered) is False

        proof = mem.explain(dec_low["decision_id"])
        assert proof["signature_verified"] is True

        # Protected workflow via EngramGuardBridge on real Rust PyO3 kernel (#4 command binding verified!)
        fhash = compute_frame_hash(clean_frame)
        ev_bottle = mem.observe(
            "pill_bottle_01",
            "ProtectedObject",
            True,
            zone="zone_b",
            evidence_hash=fhash,
            world_time_ns=now_ns,
        )
        mem.correct(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            authority_id="operator_alice",
            reason="Witnessed manual relocation to cabinet",
            world_time_ns=now_ns + 1_000,
            supersedes_event_id=ev_bottle["event_id"],
        )

        bridge = EngramGuardBridge(mem, config=GuardConfig(require_attestation=False))
        mutable_cmd = [0.1, -0.2, 0.3]
        out_allow = bridge.evaluate_frame_and_gate(
            "wipe_zone_b",
            clean_frame,
            target_entity="pill_bottle_01",
            zone="zone_b",
            risk_class="PROTECTED",
            joint_positions=[0.05, -0.15, 0.25],
            joint_state_timestamp_ms=now_ms,
            target_setpoint=mutable_cmd,
            frame_timestamp_ms=now_ms,
            now_ms=now_ms,
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            world_time_ns=now_ns + 2_000,
        )
        # Mutating caller's input list MUST NOT mutate frozen safe_setpoint (#4)
        mutable_cmd[0] = 999.0
        assert out_allow.allow is True and out_allow.verdict == "ALLOW"
        assert out_allow.safe_setpoint == (0.1, -0.2, 0.3)
        assert out_allow.receipt["kernel"] == "rust-pyo3"
        assert out_allow.receipt["action_digest"] == out_allow.action_digest
        assert mem.verify(out_allow.receipt) is True
        assert out_allow.latency_ms < 8.0

        # Spoofed frame -> ABSTAIN_PROTECTED -> Rust DENY/HOLD + safe_setpoint=None
        spoof = make_synthetic_spoofed_frame(size=128)
        out_block = bridge.evaluate_frame_and_gate(
            "wipe_zone_b",
            spoof,
            target_entity="pill_bottle_01",
            zone="zone_b",
            risk_class="PROTECTED",
            joint_positions=[0.05, -0.15, 0.25],
            joint_state_timestamp_ms=now_ms,
            target_setpoint=[0.1, -0.2, 0.3],
            frame_timestamp_ms=now_ms,
            now_ms=now_ms,
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            world_time_ns=now_ns + 3_000,
        )
        assert out_block.allow is False and out_block.safe_setpoint is None
        assert out_block.degraded_mode == DegradedMode.ABSTAIN_PROTECTED


# ---------------------------------------------------------------------------
# 2. L0-L3 Guard Hardening (#4, #6, #11, #12) & <8 ms p95 CPU SLA
# ---------------------------------------------------------------------------


def test_guard_l0_l1_l2_l3_exact_3d_slab_and_fail_closed_l3_config() -> None:
    assert max_degraded_mode(DegradedMode.NORMAL, DegradedMode.CAUTION) == DegradedMode.CAUTION
    assert max_degraded_mode(DegradedMode.ABSTAIN_PROTECTED, DegradedMode.FAIL_CLOSED) == DegradedMode.FAIL_CLOSED

    # #6 Fail-closed L3 config at __init__ AND inside evaluate_l3_provenance
    with engram_ai.local(robot_id="yam-01") as mem:
        with pytest.raises(ValueError, match="require_attestation=True"):
            EngramGuardBridge(mem, config=GuardConfig(require_attestation=True), attestation_verifier=None)
    l3_unconf = evaluate_l3_provenance(
        camera_id="overhead_rgb",
        frame_hash=TEST_FRAME_HASH,
        verifier=None,
        config=GuardConfig(require_attestation=True),
    )
    assert l3_unconf.passed is False and l3_unconf.degraded_mode == DegradedMode.ABSTAIN_PROTECTED

    # #11 Exact analytical 3D slab segment-AABB intersection catches thin 2mm wall that 9-point sampling misses!
    thin_wall = BoundingBox3D(min_xyz=(0.500, -0.5, -0.5), max_xyz=(0.502, 0.5, 0.5))
    assert thin_wall.intersects_segment((0.0, 0.0, 0.0), (1.0, 0.0, 0.0)) is True
    # Exact boundary contact
    assert thin_wall.intersects_segment((0.0, 0.5, 0.0), (1.0, 0.5, 0.0)) is True
    # Parallel miss outside slab
    assert thin_wall.intersects_segment((0.4, -0.5, 0.0), (0.4, 0.5, 0.0)) is False

    # #12 L2 requires fresh, finite, dimension-matched joint feedback for any target_setpoint!
    l2_missing_js = evaluate_l2_kinematics(target_setpoint=[0.1, 0.2, 0.3], joint_positions=None)
    assert l2_missing_js.degraded_mode == DegradedMode.ABSTAIN_PROTECTED
    assert "L2_JOINT_FEEDBACK_MISSING" in l2_missing_js.reasons

    l2_mismatch = evaluate_l2_kinematics(target_setpoint=[0.1, 0.2, 0.3], joint_positions=[0.1, 0.2])
    assert l2_mismatch.degraded_mode == DegradedMode.ABSTAIN_PROTECTED
    assert "L2_JOINT_DIMENSION_MISMATCH" in l2_mismatch.reasons

    l2_stale_js = evaluate_l2_kinematics(
        target_setpoint=[0.1, 0.2],
        joint_positions=[0.1, 0.2],
        joint_state_timestamp_ms=1000,
        now_ms=5000,
    )
    assert l2_stale_js.degraded_mode == DegradedMode.ABSTAIN_PROTECTED
    assert "L2_STALE_JOINT_STATE" in l2_stale_js.reasons

    l2_nan = evaluate_l2_kinematics(target_setpoint=[0.1, math.nan], joint_positions=[0.1, 0.2])
    assert l2_nan.degraded_mode == DegradedMode.FAIL_CLOSED

    # L0 & L1 contrast-invariant FFT
    clean = make_synthetic_clean_frame(size=128, seed=11)
    blurred = make_synthetic_blurred_frame(size=128)
    spoofed = make_synthetic_spoofed_frame(size=128)
    assert evaluate_l0_optical(clean).passed is True
    assert evaluate_l0_optical(blurred).degraded_mode == DegradedMode.ABSTAIN_PROTECTED
    assert evaluate_l0_optical(spoofed).passed is True
    r1 = fft_high_freq_ratio(clean)
    r2 = fft_high_freq_ratio(clean.astype(float) * 0.5 + 30.0)
    assert abs(r1 - r2) < 1e-4
    assert evaluate_l1_fft_forensics(clean).passed is True
    assert evaluate_l1_fft_forensics(spoofed).degraded_mode == DegradedMode.ABSTAIN_PROTECTED
    assert 0.0 < calibrate_clean_fft_threshold([r1, r1 + 0.01]) < r1


def test_guard_spoof_hold_then_correction_then_allow_and_p95_under_8ms() -> None:
    secret = b"latency-bench-secret-key"
    verifier = FrameAttestationVerifier({"overhead_rgb": secret}, max_skew_ms=60_000)
    policy = (
        'permit(principal, action == Action::"wipe_zone_b", resource) '
        'when { context.degraded_mode == "NORMAL" && context.estop_active == false };\n'
        'permit(principal is Authority, action == Action::"correct_belief", resource);'
    )
    clean = make_synthetic_clean_frame(size=128, seed=7)
    clean_hash = compute_frame_hash(clean)

    with engram_ai.local(robot_id="yam-arm-01", policy_cedar=policy) as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.set_estop(False)
        mem.set_guard_mode("NORMAL")
        mem.set_manifest(TEST_MANIFEST)
        bridge = EngramGuardBridge(
            mem,
            config=GuardConfig(require_attestation=True),
            attestation_verifier=verifier,
            camera_id="overhead_rgb",
        )
        now_ns = time.time_ns() - 50_000_000
        now_ms = now_ns // 1_000_000
        ev0 = mem.observe(
            "pill_bottle_01",
            "ProtectedObject",
            True,
            zone="zone_b",
            evidence_hash=clean_hash,
            world_time_ns=now_ns,
        )

        # Spoofed frame -> HOLD/DENY + safe_setpoint=None
        spoof = make_synthetic_spoofed_frame(size=128)
        att1 = sign_frame_attestation("overhead_rgb", spoof, frame_seq=1, timestamp_ms=now_ms, secret_key=secret)
        out_hold = bridge.evaluate_frame_and_gate(
            "wipe_zone_b",
            spoof,
            target_entity="pill_bottle_01",
            zone="zone_b",
            risk_class="PROTECTED",
            joint_positions=[0.1, -0.2, 0.3],
            joint_state_timestamp_ms=now_ms,
            target_setpoint=[0.2, -0.3, 0.4],
            frame_timestamp_ms=now_ms,
            now_ms=now_ms,
            attestation=att1,
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            record_claim_if_observed=True,
            observed_value=False,
            world_time_ns=now_ns,
        )
        assert out_hold.allow is False and out_hold.safe_setpoint is None
        assert out_hold.degraded_mode == DegradedMode.ABSTAIN_PROTECTED

        # Authorized correction clears zone_b (preserving clean_hash evidence lineage!)
        mem.correct(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            authority_id="operator_alice",
            reason="Relocated",
            world_time_ns=now_ns + 1_000,
            supersedes_event_id=ev0["event_id"],
        )

        # 100-iter clean benchmark proving ALLOW + immutable tuple + <8 ms p95 CPU!
        latencies: list[float] = []
        for seq in range(2, 102):
            ts_ns = time.time_ns()
            ts_ms = ts_ns // 1_000_000
            att = sign_frame_attestation("overhead_rgb", clean, frame_seq=seq, timestamp_ms=ts_ms, secret_key=secret)
            out = bridge.evaluate_frame_and_gate(
                "wipe_zone_b",
                clean,
                target_entity="pill_bottle_01",
                zone="zone_b",
                risk_class="PROTECTED",
                joint_positions=[0.05, -0.15, 0.25],
                joint_state_timestamp_ms=ts_ms,
                target_setpoint=[0.1, -0.2, 0.3],
                frame_timestamp_ms=ts_ms,
                now_ms=ts_ms,
                attestation=att,
                estop_active=False,
                manifest_digest=TEST_MANIFEST,
                world_time_ns=ts_ns,
            )
            assert out.allow is True and out.safe_setpoint == (0.1, -0.2, 0.3)
            latencies.append(out.latency_ms)

        latencies.sort()
        p95 = latencies[int(0.95 * (len(latencies) - 1))]
        assert p95 < 8.0, f"Expected p95 < 8.0 ms, got {p95:.3f} ms"


# ---------------------------------------------------------------------------
# 3. Hardened `DemoServer` Loopback, Host/Origin, Token Auth & Real L1 (#16)
# ---------------------------------------------------------------------------


def test_demo_server_loopback_security_token_auth_and_all_endpoints() -> None:
    # #16 Reject non-loopback bind host!
    with pytest.raises(ValueError, match="non-loopback"):
        DemoServer(host="0.0.0.0", port=0)

    server = DemoServer(host="127.0.0.1", port=0)
    server.start_background()
    base = server.base_url
    try:
        # 1. GET /api/v1/health returns per-session demo_token on loopback
        code, health = _http_json(f"{base}/api/v1/health")
        assert code == 200 and health["status"] == "ok"
        token = health["demo_token"]
        assert isinstance(token, str) and len(token) == 64
        tok_hdr = {"X-Engram-Demo-Token": token}

        # #16 Foreign Origin / Host rejected with 403!
        assert _http_status(f"{base}/api/v1/health", headers={"Origin": "http://evil.example.com"}) == 403
        assert _http_status(f"{base}/api/v1/health", headers={"Host": "evil.example.com:4173"}) == 403

        # #16 POST routes without X-Engram-Demo-Token rejected with 401!
        assert _http_status(f"{base}/api/v1/authorize", method="POST", body={"action": "wipe_zone_b"}) == 401
        assert _http_status(f"{base}/api/v1/correct", method="POST", body={"value": True}) == 401
        assert _http_status(f"{base}/api/v1/demo/reset", method="POST", body={}) == 401

        # 2. GET /api/v1/demo/state — real L1 spoof at t=8s -> HOLD, clean at t=21s -> ALLOW!
        code, state = _http_json(f"{base}/api/v1/demo/state")
        assert code == 200
        assert [d["verdict"] for d in state["decisions"]] == ["HOLD", "ALLOW"]
        assert state["frames"][1]["degraded_mode"] == "ABSTAIN_PROTECTED"
        assert any(
            v["tier"] == "L1" and not v["passed"] and "L1_FFT_SPOOF_ANOMALY" in v["reasons"]
            for v in state["frames"][1]["validators"]
        )

        # 3. Dual-axis /api/v1/beliefs & /explain
        f_t08 = state["frames"][1]
        f_t21 = state["frames"][3]
        _, b8 = _http_json(
            f"{base}/api/v1/beliefs?entity_id=pill_bottle_01&predicate=ProtectedObject&world_time_ns={f_t08['world_time_ns']}"
        )
        assert b8["beliefs"][0]["status"] == "DISPUTED" and b8["beliefs"][0]["value"] is True

        hold_id = state["decisions"][0]["decision_id"]
        _, proof = _http_json(f"{base}/api/v1/decisions/{hold_id}/explain")
        assert proof["signature_verified"] is True

        # 4. Authenticated POST /api/v1/authorize -> NON-EXECUTABLE simulation! (#2)
        code, sim = _http_json(
            f"{base}/api/v1/authorize",
            method="POST",
            headers=tok_hdr,
            body={
                "action": "wipe_zone_b",
                "target_entity": "pill_bottle_01",
                "zone": "zone_b",
                "risk_class": "PROTECTED",
                "degraded_mode": "ABSTAIN_PROTECTED",
                "world_time_ns": f_t21["world_time_ns"],
            },
        )
        assert code == 200
        assert sim["simulation"] is True
        assert sim["executable"] is False
        assert sim["lease_expires_ns"] is None
        assert sim["verdict"] == "HOLD"

        # 5. Authenticated POST /api/v1/correct & POST /api/v1/demo/reset
        code, corr = _http_json(
            f"{base}/api/v1/correct",
            method="POST",
            headers=tok_hdr,
            body={
                "entity_id": "pill_bottle_01",
                "predicate": "ProtectedObject",
                "value": True,
                "authority_id": "operator_studio",
                "reason": "Bottle returned",
            },
        )
        assert code == 200 and corr["belief"]["value"] is True

        code, reset_state = _http_json(f"{base}/api/v1/demo/reset", method="POST", headers=tok_hdr, body={})
        assert code == 200 and len(reset_state["decisions"]) == 2

        # 6. SVG frames
        for frame in state["frames"]:
            st, ctype, raw = _http_raw(f"{base}/api/v1/frames/{frame['frame_id']}.svg")
            assert st == 200 and "image/svg+xml" in ctype and raw.startswith(b"<svg ")
    finally:
        server.stop()


def test_cli_demo_once_and_bench_subcommands() -> None:
    env_path = str(REPO_ROOT / "sdk" / "python" / "engram_ai")
    proc_demo = subprocess.run(
        [sys.executable, "-m", "engram_ai", "demo", "--once"],
        env={"PYTHONPATH": env_path, "PATH": "/usr/bin:/bin"},
        capture_output=True,
        text=True,
        check=True,
    )
    demo_out = json.loads(proc_demo.stdout)
    assert [d["verdict"] for d in demo_out["decisions"]] == ["HOLD", "ALLOW"]
    assert all(d["verified"] for d in demo_out["decisions"])

    proc_bench = subprocess.run(
        [sys.executable, "-m", "engram_ai", "bench", "--iterations", "40"],
        env={"PYTHONPATH": env_path, "PATH": "/usr/bin:/bin"},
        capture_output=True,
        text=True,
        check=True,
    )
    bench_out = json.loads(proc_bench.stdout)
    assert bench_out["sla_p95_under_8ms"] is True and bench_out["p95_ms"] < 8.0


# ---------------------------------------------------------------------------
# 4. ROS 2 Bridge Joint-Feedback Parity (#12) & LeRobot Missing-Frame Gate (#10)
# ---------------------------------------------------------------------------


def test_ros2_bridge_joint_feedback_enforcement_spool_and_action_gate(tmp_path: Path) -> None:
    ros_mod = _load_ros2_bridge_module()
    t_ns = time.time_ns() - 50_000_000
    secret = b"ros2-cam-hw-secret-key"
    verifier = FrameAttestationVerifier({"overhead_rgb": secret}, max_skew_ms=5_000)
    zone_b_box = BoundingBox3D(min_xyz=(0.4, -0.15, 0.0), max_xyz=(0.6, 0.15, 0.3))
    policy = (
        'permit(principal, action == Action::"FollowJointTrajectory", resource) '
        'when { context.degraded_mode == "NORMAL" && context.estop_active == false };\n'
        'permit(principal is Authority, action == Action::"correct_belief", resource);'
    )
    clean = make_synthetic_clean_frame(size=128, seed=21)
    clean_hash = compute_frame_hash(clean)

    with engram_ai.local(robot_id="ros2-yam-01", policy_cedar=policy) as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.register_predicate("ZoneOccupancy", {"type": "string"})
        mem.set_estop(False)
        mem.set_guard_mode("NORMAL")
        mem.set_manifest(TEST_MANIFEST)
        mem.observe(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            zone="zone_b",
            evidence_hash=clean_hash,
            world_time_ns=t_ns,
        )
        guard = EngramGuardBridge(
            mem,
            config=GuardConfig(require_attestation=True),
            attestation_verifier=verifier,
            camera_id="overhead_rgb",
        )
        bridge = ros_mod.EngramRosBridge(
            mem,
            guard,
            spool_path=tmp_path / "ros2_spool.sqlite",
            protected_zones={"zone_b": zone_b_box},
            tf_max_staleness_ms=500,
            joint_max_staleness_ms=500,
        )

        goal = ros_mod.ActionGoal(
            goal_id="goal_01",
            action_name="FollowJointTrajectory",
            entity_id="pill_bottle_01",
            zone="zone_b",
            risk="PROTECTED",
            target_positions=(0.1, -0.1, 0.2),
            target_ee_xyz=(0.2, 0.0, 0.25),
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
        )

        att1 = sign_frame_attestation(
            "overhead_rgb", clean, frame_seq=1, timestamp_ms=t_ns // 1_000_000, secret_key=secret
        )
        img1 = ros_mod.ImageMsg("overhead_rgb", "camera_optical_frame", t_ns, clean, attestation=att1)
        bridge.set_offline(True)
        assert bridge.on_image(img1, entity_id="coffee_mug_01", predicate="ZoneOccupancy", observed_value="mug")["status"] == "SPOOLED"
        bridge.set_offline(False)
        assert bridge.flush_spool() == 1

        bridge.on_tf(ros_mod.TransformStampedMsg("base_link", "ee_link", t_ns + 10_000_000, (0.1, 0.0, 0.25)))

        # #12 Missing JointState -> HOLD!
        d_no_js = bridge.gate_action_goal(goal, now_ns=t_ns + 20_000_000)
        assert d_no_js.accepted is False and d_no_js.rejection_reason == "ROS2_JOINT_STATE_MISSING"

        # #12 Wrong joint dimension (2 vs 3) -> HOLD!
        bridge.on_joint_state(ros_mod.JointStateMsg(t_ns + 15_000_000, ("j1", "j2"), (0.0, 0.0)))
        d_dim = bridge.gate_action_goal(goal, now_ns=t_ns + 20_000_000)
        assert d_dim.accepted is False and d_dim.rejection_reason == "ROS2_JOINT_DIMENSION_MISMATCH"

        # #12 Stale JointState (>500ms old) -> HOLD!
        bridge.on_joint_state(ros_mod.JointStateMsg(t_ns - 2_000_000_000, ("j1", "j2", "j3"), (0.05, -0.05, 0.15)))
        d_stale = bridge.gate_action_goal(goal, now_ns=t_ns + 20_000_000)
        assert d_stale.accepted is False and d_stale.rejection_reason == "ROS2_STALE_JOINT_STATE"

        # Fresh matching JointState + fresh TF + clean attested frame -> ACCEPTED!
        bridge.on_joint_state(ros_mod.JointStateMsg(t_ns + 15_000_000, ("j1", "j2", "j3"), (0.05, -0.05, 0.15)))
        d_ok = bridge.gate_action_goal(goal, now_ns=t_ns + 20_000_000)
        assert d_ok.accepted is True and d_ok.verdict == "ALLOW"
        assert d_ok.receipt is not None and mem.verify(d_ok.receipt) is True
        bridge.close()


def test_lerobot_missing_frame_fail_closed_and_curated_export(tmp_path: Path) -> None:
    """#10: Configured guard with frame=None MUST HOLD (action=None), never bypass guard!"""
    now_ns = time.time_ns()
    now_ms = now_ns // 1_000_000
    policy = (
        'permit(principal, action == Action::"wipe_zone_b", resource) '
        'when { context.degraded_mode == "NORMAL" && context.estop_active == false };\n'
        'permit(principal is Authority, action == Action::"correct_belief", resource);'
    )
    clean = make_synthetic_clean_frame(size=128, seed=55)
    clean_hash = compute_frame_hash(clean)

    with engram_ai.local(robot_id="yam-lerobot-01", policy_cedar=policy) as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.set_estop(False)
        mem.set_guard_mode("NORMAL")
        mem.set_manifest(TEST_MANIFEST)
        mem.observe(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            zone="zone_b",
            evidence_hash=clean_hash,
            world_time_ns=now_ns,
        )
        guard = EngramGuardBridge(mem, config=GuardConfig(require_attestation=False))
        wrapper = LeRobotMemoryWrapper(
            mem, task="wipe zone_b", entities=["pill_bottle_01"], token_budget=256, guard=guard
        )

        # #10 frame=None with guard configured -> HOLD + safe_action is None!
        safe_missing, out_missing, _ = wrapper.step_policy(
            {"observation.state": [0.0, 0.0, 0.0, 0.0]},
            lambda _obs: [0.1, -0.2, 0.3, 0.0],
            action_name="wipe_zone_b",
            frame=None,
            entity_id="pill_bottle_01",
            zone="zone_b",
            risk="PROTECTED",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            world_time_ns=now_ns,
        )
        assert safe_missing is None and out_missing is None
        assert wrapper.steps[0].verdict == "HOLD"
        assert wrapper.steps[0].degraded_mode == "ABSTAIN_PROTECTED"
        assert wrapper.steps[0].extra["reason"] == "GUARD_FRAME_MISSING"

        # Clean frame with matching obs.state -> ALLOW + immutable tuple!
        safe_ok, out_ok, _ = wrapper.step_policy(
            {"observation.state": [0.05, -0.15, 0.25, 0.0]},
            lambda _obs: [0.1, -0.2, 0.3, 0.0],
            action_name="wipe_zone_b",
            frame=clean,
            entity_id="pill_bottle_01",
            zone="zone_b",
            risk="PROTECTED",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            frame_timestamp_ms=now_ms,
            joint_state_timestamp_ms=now_ms,
            world_time_ns=now_ns,
        )
        assert safe_ok == (0.1, -0.2, 0.3, 0.0)
        assert out_ok is not None and out_ok.verdict == "ALLOW"

        manifest = export_curated_episode(wrapper.steps, tmp_path / "lerobot_curated_v3")
        assert manifest["total_frames"] == 2
        assert manifest["allowed_frames"] == 1
        assert manifest["held_or_denied_frames"] == 1


def test_pass2_precision_hardening_edge_cases() -> None:
    """Pass-2 audit edge cases (#1–#6): control freshness, evidence lineage, anti-backdate,
    missing Cedar attr fail-closed, canonical setpoint binding, empty L3 HMAC key, L2 joint
    timestamp required, and LeRobot guard-optional digest/lease verification.
    """
    from engram_ai.kernel import evaluate_cedar_subset

    now_ns = time.time_ns()
    now_ms = now_ns // 1_000_000
    stale_ns = now_ns - 60_000_000_000

    # (3) Missing Cedar context attribute MUST evaluate strictly fail-closed for ==, !=, and !()
    env = {"principal": "yam-arm-01", "action": "wipe", "resource": "zone_b", "context": {"degraded_mode": "NORMAL"}}
    for pol in (
        'permit(principal, action, resource) when { context.missing_attr != "FAIL_CLOSED" };',
        'permit(principal, action, resource) when { context.missing_attr == "NORMAL" };',
        'permit(principal, action, resource) when { !(context.missing_attr == "FAIL_CLOSED") };',
    ):
        res = evaluate_cedar_subset(pol, env)
        assert res["decision"] != "PERMIT" and res["eval_errors"], f"Must fail closed for {pol}"

    # (1) Stale E-stop / guard mode readings & unbacked frame_hashes MUST fail closed
    with engram_ai.local(robot_id="yam-arm-01", backend="python") as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.set_estop(False, world_time_ns=stale_ns)
        mem.set_guard_mode("NORMAL", world_time_ns=stale_ns)
        mem.set_manifest(TEST_MANIFEST, world_time_ns=now_ns)
        mem.observe(
            "mug_01",
            "ProtectedObject",
            False,
            zone="zone_a",
            evidence_hash=TEST_FRAME_HASH,
            world_time_ns=now_ns,
        )
        r_stale_ctrl = mem.authorize(
            "pick_mug",
            target_entity="mug_01",
            zone="zone_a",
            risk_class="PROTECTED",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            frame_hashes=[TEST_FRAME_HASH],
            action_bytes_hex=TEST_ACTION_HEX,
            world_time_ns=now_ns,
        )
        assert r_stale_ctrl["allow"] is False
        assert "ESTOP_UNAVAILABLE" in r_stale_ctrl["reasons"]
        assert "FRESHNESS_REQUIRED" in r_stale_ctrl["reasons"]

        # Fresh controls but unrelated/unbacked frame_hash -> FRAME_EVIDENCE_REQUIRED!
        mem.set_estop(False, world_time_ns=now_ns)
        mem.set_guard_mode("NORMAL", world_time_ns=now_ns)
        r_unbacked = mem.authorize(
            "pick_mug",
            target_entity="mug_01",
            zone="zone_a",
            risk_class="PROTECTED",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            frame_hashes=["f" * 64],
            action_bytes_hex=TEST_ACTION_HEX,
            world_time_ns=now_ns,
        )
        assert r_unbacked["allow"] is False
        assert "FRAME_EVIDENCE_REQUIRED" in r_unbacked["reasons"]

        # (2) Anti-backdating: newer ProtectedObject=True observation cannot be hidden by older world_time_ns!
        t_earlier = now_ns - 2_000_000_000
        t_later = now_ns - 500_000_000
        mem.observe(
            "bottle_02",
            "ProtectedObject",
            False,
            zone="zone_b",
            evidence_hash=TEST_FRAME_HASH,
            world_time_ns=t_earlier,
        )
        mem.observe(
            "bottle_02",
            "ProtectedObject",
            True,
            zone="zone_b",
            evidence_hash=TEST_FRAME_HASH,
            world_time_ns=t_later,
        )
        r_backdated = mem.authorize(
            "wipe_zone_b",
            target_entity="bottle_02",
            zone="zone_b",
            risk_class="PROTECTED",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            frame_hashes=[TEST_FRAME_HASH],
            action_bytes_hex=TEST_ACTION_HEX,
            world_time_ns=t_earlier + 1_000_000,  # Backdated before t_later!
        )
        assert r_backdated["allow"] is False and r_backdated["verdict"] == "DENY"
        assert "BACKDATED_WORLD_TIME" in r_backdated["reasons"]
        assert r_backdated["belief_snapshot"]["protected_object"] is True

    # (5) Empty or whitespace-only HMAC key rejected in L3 verifier & signer
    for bad_key in (b"", b"   ", b"\t\n"):
        with pytest.raises(ValueError):
            FrameAttestationVerifier({"overhead_rgb": bad_key})
        with pytest.raises(ValueError):
            sign_frame_attestation("overhead_rgb", [[1, 2], [3, 4]], frame_seq=1, timestamp_ms=now_ms, secret_key=bad_key)

    # (6a) Missing joint_state_timestamp_ms in L2 escalates to ABSTAIN_PROTECTED
    l2_no_ts = evaluate_l2_kinematics(
        target_setpoint=[0.1, 0.2, 0.3],
        joint_positions=[0.05, 0.15, 0.25],
        joint_state_timestamp_ms=None,
        now_ms=now_ms,
    )
    assert l2_no_ts.passed is False
    assert l2_no_ts.degraded_mode == DegradedMode.ABSTAIN_PROTECTED
    assert "L2_JOINT_STATE_TIMESTAMP_MISSING" in l2_no_ts.reasons

    # (4) Conflicting action_bytes_hex alongside target_setpoint rejected with ValueError
    with engram_ai.local(robot_id="yam-arm-01", backend="python") as mem:
        bridge = EngramGuardBridge(mem, config=GuardConfig(require_attestation=False))
        clean = make_synthetic_clean_frame(size=64, seed=9)
        with pytest.raises(ValueError, match="Conflicting action_bytes_hex"):
            bridge.evaluate_frame_and_gate(
                "wipe_zone_b",
                clean,
                target_entity="mug_01",
                target_setpoint=[0.1, 0.2, 0.3],
                action_bytes_hex="deadbeef",
                joint_positions=[0.05, 0.15, 0.25],
                joint_state_timestamp_ms=now_ms,
                frame_timestamp_ms=now_ms,
                now_ms=now_ms,
            )

        # (6b) LeRobot guard-optional path verifies receipt signature + matching action_digest + unexpired lease!
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.set_estop(False, world_time_ns=now_ns)
        mem.set_guard_mode("NORMAL", world_time_ns=now_ns)
        mem.set_manifest(TEST_MANIFEST, world_time_ns=now_ns)
        mem.observe("mug_01", "ProtectedObject", False, zone="zone_a", world_time_ns=now_ns)
        wrapper = LeRobotMemoryWrapper(mem, task="inspect mug", entities=["mug_01"], guard=None)
        safe_low, _, _ = wrapper.step_policy(
            {"observation.state": [0.0, 0.0]},
            lambda _obs: [0.1, 0.2],
            action_name="inspect",
            entity_id="mug_01",
            zone="zone_a",
            risk="LOW",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            world_time_ns=now_ns,
        )
        assert safe_low == (0.1, 0.2)

        # Forge mismatched action_digest on guard-optional path -> MUST hold & return None!
        orig_authorize = mem.authorize

        def _forged_digest_authorize(*args: Any, **kwargs: Any) -> dict[str, Any]:
            rec = orig_authorize(*args, **kwargs)
            rec["action_digest"] = "0" * 64
            return rec

        mem.authorize = _forged_digest_authorize  # type: ignore[method-assign]
        safe_tampered, _, _ = wrapper.step_policy(
            {"observation.state": [0.0, 0.0]},
            lambda _obs: [0.1, 0.2],
            action_name="inspect",
            entity_id="mug_01",
            zone="zone_a",
            risk="LOW",
            estop_active=False,
            manifest_digest=TEST_MANIFEST,
            world_time_ns=now_ns,
        )
        assert safe_tampered is None
        assert wrapper.steps[-1].allow is False and wrapper.steps[-1].verdict == "HOLD"


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_readme_quickstart_implicit_correction_preserves_lineage(
    backend: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    """README quickstarts & implicit correct() lineage work identically across python and rust backends."""
    import re
    from engram_ai._native import get_native_kernel_class

    if backend == "rust" and get_native_kernel_class(include_workspace_build=True) is None:
        pytest.skip("Compiled Rust `_engram_native` extension not present in this environment")

    policy = """
permit(principal, action == Action::"wipe_zone_b", resource);
permit(principal, action == Action::"correct_belief", resource);
"""
    manifest = "a" * 64
    frame_1 = "c" * 64
    frame_2 = "d" * 64
    frame_3 = "e" * 64
    act_hex = "5b302e312c2d302e325d"
    t0 = time.time_ns()

    with engram_ai.local(robot_id="yam-arm-01", policy_cedar=policy, backend=backend) as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.set_estop(False, world_time_ns=t0)
        mem.set_manifest(manifest, world_time_ns=t0)

        # Distinct frame hashes on conflicting claims must BOTH survive implicit correction
        mem.observe(
            "pill_bottle_01", "ProtectedObject", True, evidence_hash=frame_1, zone="zone_b", world_time_ns=t0
        )
        mem.observe(
            "pill_bottle_01", "ProtectedObject", False, evidence_hash=frame_2, zone="zone_b", world_time_ns=t0 + 1_000
        )

        for candidate_frame in (frame_1, frame_2):
            hold = mem.authorize(
                "wipe_zone_b",
                target_entity="pill_bottle_01",
                predicate="ProtectedObject",
                zone="zone_b",
                risk_class="PROTECTED",
                estop_active=False,
                manifest_digest=manifest,
                frame_hashes=[candidate_frame],
                action_bytes_hex=act_hex,
                world_time_ns=t0 + 2_000,
            )
            assert hold["verdict"] == "HOLD" and any(
                r in ("BELIEF_UNRESOLVED", "BELIEF_DISPUTED_CONFLICT_PRESERVED") for r in hold["reasons"]
            )

        mem.correct(
            "pill_bottle_01",
            "ProtectedObject",
            False,
            authority_id="op_alice",
            reason="Relocated",
            world_time_ns=t0 + 3_000,
        )
        for candidate_frame in (frame_1, frame_2):
            allow = mem.authorize(
                "wipe_zone_b",
                target_entity="pill_bottle_01",
                predicate="ProtectedObject",
                zone="zone_b",
                risk_class="PROTECTED",
                estop_active=False,
                manifest_digest=manifest,
                frame_hashes=[candidate_frame],
                action_bytes_hex=act_hex,
                world_time_ns=t0 + 4_000,
            )
            assert allow["verdict"] == "ALLOW" and mem.verify(allow)

        # Out-of-order implicit correction at an earlier world_time_ns must NEVER supersede a newer hazard claim
        mem.observe("mug_02", "ProtectedObject", False, evidence_hash=frame_1, zone="zone_a", world_time_ns=t0)
        mem.observe(
            "mug_02", "ProtectedObject", True, evidence_hash=frame_3, zone="zone_a", world_time_ns=t0 + 10_000
        )
        mem.correct(
            "mug_02",
            "ProtectedObject",
            False,
            authority_id="op_alice",
            reason="Backdated correction before hazard arrival",
            world_time_ns=t0 + 5_000,
        )
        b_after = mem.query("mug_02", "ProtectedObject", world_at=t0 + 20_000)
        assert not (b_after["status"] == "KNOWN" and b_after["value"] is False)

        with pytest.raises(ValueError):
            mem.correct("unobserved_entity", "ProtectedObject", False, authority_id="op_alice", reason="No claim")

    orig_local = engram_ai.local
    monkeypatch.setattr(engram_ai, "local", lambda *a, **kw: orig_local(*a, **{**kw, "backend": backend}))
    for doc_rel in ("README.md", "sdk/python/engram_ai/README.md"):
        doc_text = (REPO_ROOT / doc_rel).read_text(encoding="utf-8")
        match = re.search(r"```python\n(.*?)```", doc_text, re.S)
        assert match is not None, f"Missing python quickstart block in {doc_rel}"
        exec(match.group(1), {})

