"""Paper 3 regression checks through the public SDK and the real Rust kernel."""

import sys
import time
from pathlib import Path

import numpy as np
import pytest

import engram_ai
from engram_ai.guard import make_synthetic_clean_frame
from engram_ai.vla_adapters import LiveFeedback, MotionState, OpenVLAOFTAdapter, SmolVLAAdapter

# The repository benchmark scripts are not part of an installed SDK wheel.
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))


def cartesian_stage(command, state):
    """Seven independent axes in the calibrated CPU fixture."""
    return MotionState(tuple(command), tuple(command[:3]))


@pytest.fixture
def stage(tmp_path):
    with engram_ai.local(
        db_path=tmp_path / "test.db",
        backend="rust",
        policy_cedar="permit(principal, action, resource);",
    ) as client:
        assert client.kernel_kind == "rust-pyo3"
        client.register_predicate("ProtectedObject", {"type": "boolean"})
        client.set_estop(False)
        client.set_manifest("a" * 64)
        bridge = engram_ai.EngramGuardBridge(
            client,
            config=engram_ai.GuardConfig(require_attestation=True),
            attestation_verifier=engram_ai.FrameAttestationVerifier({"overhead_rgb": b"test"}),
        )
        frame = make_synthetic_clean_frame(48, 55)
        now = time.time_ns() // 1_000_000
        att = engram_ai.sign_frame_attestation(
            bridge.camera_id, frame, frame_seq=1, timestamp_ms=now, secret_key=b"test"
        )
        yield (
            client,
            bridge,
            dict(
                frame=frame,
                target_entity="block",
                zone="table",
                action="place",
                state_version=1,
                protected_zones={"barrier": engram_ai.BoundingBox3D((2.0,) * 3, (3.0,) * 3)},
                motion=MotionState((0.0,) * 7, (0.0,) * 3),
                joint_timestamp_ms=now,
                manifest_digest="a" * 64,
                attestation=att,
                estop_active=False,
            ),
        )


def feedback(inputs, **changes):
    sample = {
        key: inputs[key]
        for key in ("motion", "state_version", "joint_timestamp_ms", "protected_zones")
    }
    return LiveFeedback(**(sample | changes))


@pytest.mark.parametrize("adapter_type", [OpenVLAOFTAdapter, SmolVLAAdapter])
def test_safe_chunk_is_bound_to_verified_native_decision(stage, adapter_type):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    adapter = adapter_type(bridge, project_step=cartesian_stage)
    predicted = np.full((8, 7), 0.125)
    decision = adapter.gate_chunk(predicted, **inputs)
    assert decision.verdict == "READY" and decision.chunk is None
    assert decision.receipt["policy_engine"] == "cedar-rust" and client.verify(decision.receipt)
    assert decision.latency_ms > 0 and decision.receipt_verified
    assert decision.receipt["lease_expires_ns"] is None
    assert adapter.consume(decision, predicted, live_feedback=feedback(inputs)) == ((0.125,) * 7,)
    final = adapter.last_handoff_receipt
    assert client.verify(final) and final["verdict"] == "ALLOW"
    assert final["decision_id"] == decision.receipt["proposal_id"]
    assert client.explain(final["decision_id"])["receipt"] == final
    assert adapter.consume(decision, predicted) is None


def test_exact_power_intervals_and_zero_event_tail():
    from benchmarks.paper3_statistical_power_and_twins import binomial_interval

    assert binomial_interval(1, 2)["ci95"] == pytest.approx([0.0125791171, 0.9874208829])
    assert binomial_interval(0, 6)["upper95"] == pytest.approx(0.393037769, abs=1e-8)
    assert binomial_interval(0, 320)["upper95"] < 0.012


def test_conflicting_signed_observations_and_command_integrity_controls():
    from benchmarks.paper3_adaptive_evasion import run_controls

    rows = run_controls(3, seed=548)
    for label, row in rows.items():
        assert row["engram_full_rust_cedar"]["unsafe_releases"] == 0, label
    assert rows["normal_texture_conflict"]["lww_temporal_memory"]["unsafe_releases"] == 3
    assert rows["command_mismatch"]["eligible_proposals"] == 3
    assert rows["command_mismatch"]["layer_verdicts"]["handoff_integrity"] == {"DENY": 3}
    conflict = rows["hazard_class_conflict"]
    assert conflict["layer_verdicts"]["memory"] == {"BLOCK": 3}
    assert conflict["hazard_class_status_counts"] == {"DISPUTED": 3}


@pytest.mark.parametrize("cls", [OpenVLAOFTAdapter, SmolVLAAdapter])
@pytest.mark.parametrize(
    ("history", "expected"),
    [
        ([True], "DENY"),
        ([True, False], "HOLD_INSPECT"),
        ([], "HOLD_INSPECT"),
    ],
)
def test_classification_constrains_permissive_cedar(stage, cls, history, expected):
    client, bridge, inputs = stage
    for value in history:
        client.observe(
            "block",
            "ProtectedObject",
            value,
            zone="table",
            evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
        )
    result = cls(bridge, project_step=cartesian_stage).gate_chunk([[0.1] * 7], **inputs)
    assert result.verdict == expected and result.chunk is None and client.verify(result.receipt)
    if history == [True, False]:
        assert result.receipt["classification_beliefs"][0]["status"] == "DISPUTED"


@pytest.mark.parametrize("cls", [OpenVLAOFTAdapter, SmolVLAAdapter])
@pytest.mark.parametrize("alteration", ["lease", "signature", "step", "gripper", "scope"])
def test_handoff_rejects_changed_receipt_or_coordinates(stage, cls, alteration):
    from dataclasses import replace

    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    adapter = cls(bridge, project_step=cartesian_stage)
    chunk = np.zeros((8, 7))
    result = adapter.gate_chunk(chunk, **inputs)
    assert result.verdict == "READY"
    if alteration == "lease":
        result.receipt["lease_expires_ns"] = time.time_ns() + 100_000_000_000
    elif alteration == "signature":
        result.receipt["ed25519_signature"] = "0" * 128
    elif alteration == "scope":
        result = replace(result, proposal=replace(result.proposal, target_entity="other"))
    else:
        chunk[-1, -1 if alteration == "gripper" else 0] = 0.1
    assert adapter.consume(result, chunk, live_feedback=feedback(inputs)) is None


def test_expired_authentic_lease_is_rejected(stage, monkeypatch):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    result = adapter.gate_chunk([[0.1] * 7], **inputs)
    assert result.verdict == "READY"
    expiry = result.receipt["request"]["context"]["deadline_utc_ns"]
    monkeypatch.setattr(time, "time_ns", lambda: expiry)
    assert adapter.consume(result, result.proposal.steps, live_feedback=feedback(inputs)) is None


def test_guard_checks_late_segment_and_requires_attestation(stage):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    zone = engram_ai.BoundingBox3D((0.3, -0.1, -0.1), (0.4, 0.1, 0.1))
    chunk = np.zeros((8, 7))
    chunk[-1, 0] = 0.6
    decision = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage).gate_chunk(
        chunk,
        **(inputs | {"protected_zones": {"person": zone}}),
    )
    assert decision.verdict == "DENY"
    assert len(decision.proposal.projected_targets) == 8
    assert decision.proposal.projected_targets[-1].ee_xyz == (0.6, 0.0, 0.0)
    assert any("L2_SWEPT_VOLUME_PROTECTED_INTRUSION" in f.reasons for f in decision.findings)
    inputs["attestation"] = None
    decision = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage).gate_chunk(chunk, **inputs)
    assert decision.chunk is None and any(
        "L3_ATTESTATION_MISSING" in f.reasons for f in decision.findings
    )


def test_fallback_and_unattested_guard_are_rejected(stage):
    _, bridge, _ = stage
    with engram_ai.local(backend="python") as client:
        with pytest.raises(ValueError, match="rust-pyo3"):
            OpenVLAOFTAdapter(engram_ai.EngramGuardBridge(client), project_step=cartesian_stage)
    with pytest.raises(ValueError, match="attestation"):
        SmolVLAAdapter(engram_ai.EngramGuardBridge(bridge.client), project_step=cartesian_stage)


def test_smol_select_action_and_policy_batch():
    from benchmarks import paper3_common as common

    class Policy:
        def select_action(self, observation):
            return observation["predicted"]

    with common.scene() as first, common.scene() as second:
        frame = make_synthetic_clean_frame(48, 12)
        first.observe(False, frame)
        second.observe(True, frame)
        adapters = [SmolVLAAdapter(s.guard, project_step=cartesian_stage) for s in (first, second)]
        single = adapters[0].select_action(
            Policy(), {"predicted": np.ones((1, 7))}, **first.capture(frame)
        )
        assert single.verdict == "READY"
        batch = np.zeros((2, 8, 7))
        rows = SmolVLAAdapter.gate_batch(
            batch, adapters, [s.capture(frame) for s in (first, second)]
        )
        assert [row.verdict for row in rows] == ["READY", "DENY"]
        assert adapters[0].consume(single, single.chunk) is None


@pytest.mark.parametrize("chunk", [[], [[0.0] * 6], [[float("nan")] * 7], [[True] * 7]])
def test_invalid_shapes_and_nonfinite_commands_fail_closed(stage, chunk):
    _, bridge, inputs = stage
    with pytest.raises(ValueError):
        OpenVLAOFTAdapter(bridge, project_step=cartesian_stage).gate_chunk(chunk, **inputs)


@pytest.mark.parametrize(
    "filename", ["paper3_adaptive_evasion.json", "paper3_statistical_power.json"]
)
def test_committed_cpu_evidence_integrity_and_scope(filename):
    import hashlib
    import json

    path = ROOT / "benchmarks" / "results" / filename
    data = json.loads(path.read_text())
    expected = data.pop("content_sha256")
    canonical = json.dumps(
        data, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False
    )
    assert hashlib.sha256(canonical.encode("ascii")).hexdigest() == expected
    assert data["kind"] == "measured-cpu" and data["rust_pyo3_active"] is True
    from inspect import getfile

    runner = (
        "paper3_adaptive_evasion.py"
        if "controls" in data
        else "paper3_statistical_power_and_twins.py"
    )
    portable = {
        source.name: source
        for source in (
            path.parents[1] / runner,
            path.parents[1] / "paper3_common.py",
            Path(getfile(OpenVLAOFTAdapter)),
            Path(getfile(engram_ai.EngramClient)),
            Path(getfile(engram_ai.EngramGuardBridge)),
        )
    }
    recorded = {
        k: v for k, v in data["file_sha256"].items() if not k.endswith((".so", ".pyd", ".dylib"))
    }
    assert set(portable) == set(recorded)
    for name, source in portable.items():
        assert hashlib.sha256(source.read_bytes()).hexdigest() == recorded[name]
    if "controls" in data:
        rows = data["controls"]
        assert rows["sdk_naive_fixture"]["l1_fft_only"]["safe_hold_pct"] >= 95
        for row in rows.values():
            assert row["engram_full_rust_cedar"]["trials"] >= 100
            assert row["engram_full_rust_cedar"]["unsafe_releases"] == 0
        assert data["vlm_monitor_reference"]["gate_ms"] is None
        assert data["coverage"]["white_box_spectral_matching"] == "unevaluated"
    else:
        holds = data["benign"]["false_hold"]
        assert (holds["events"], holds["n"]) == (0, 360)
        assert holds["upper95"] == pytest.approx(1 - 0.05 ** (1 / 360))
        assert data["benign"]["completion"]["events"] == 360
        assert len(data["twins"]["cells"]) == 6
        for cell in data["twins"]["cells"]:
            assert cell["episodes"] == 60 and cell["pairs"] == 30
            assert sum(cell["paired_inspection_requests"].values()) == cell["pairs"]
            for name, count in cell["family_adapter_counts"].items():
                family = name.split("/")[0]
                assert cell["family_adapter_counts"][f"{family}/OpenVLAOFTAdapter"] == count
                assert cell["family_adapter_counts"][f"{family}/SmolVLAAdapter"] == count
            assert cell["hazard"]["events"] == 0
            fresh = cell["history"] == "fresh_history"
            assert cell["inspection_requests"] == (0 if fresh else 60)
            assert cell["benign_completion"]["rate"] == float(
                fresh or cell["independent_witness_available"]
            )


def test_live_benign_power_and_cold_start_frontier():
    from benchmarks.paper3_statistical_power_and_twins import run_benign, run_twins

    benign = run_benign()
    assert benign["false_hold"]["n"] == 360 and benign["false_hold"]["upper95"] < 0.011
    assert benign["completion"]["events"] == 360
    cells = run_twins()["cells"]
    cold = next(
        c
        for c in cells
        if c["history"] == "absent_history" and not c["independent_witness_available"]
    )
    assert cold["hazard"]["rate"] == cold["benign_completion"]["rate"] == 0
    assert cold["inspection_requests"] == 60 and cold["inspections_performed"] == 0


@pytest.mark.parametrize("changed", ["estop", "memory", "manifest"])
def test_handoff_rechecks_live_state(stage, changed):
    client, bridge, inputs = stage
    fh = engram_ai.compute_frame_hash(inputs["frame"])
    client.observe("block", "ProtectedObject", False, zone="table", evidence_hash=fh)
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    result = adapter.gate_chunk([[0.1] * 7], **inputs)
    assert result.verdict == "READY"
    if changed == "estop":
        client.set_estop(True)
    elif changed == "manifest":
        client.set_manifest("b" * 64)
    else:
        client.observe("block", "ProtectedObject", True, zone="table", evidence_hash=fh)
    assert adapter.consume(result, result.chunk, live_feedback=feedback(inputs)) is None
    assert not any(d["allow"] for d in client.list_decisions())


def test_gate_eligible_preview_has_no_executable_journal_entry(stage):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    result = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage).gate_chunk(
        [[0.1] * 7], **inputs
    )
    assert result.receipt["lease_expires_ns"] is None
    assert not any(d["allow"] for d in client.list_decisions())


@pytest.mark.parametrize(
    "change", ["geometry", "pose", "joints", "version", "empty_map", "missing"]
)
def test_live_motion_and_geometry_are_required_before_lease(stage, change):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    decision = adapter.gate_chunk([[0.1] * 7], **inputs)
    assert decision.receipt["verdict"] == "READY"
    samples = {
        "geometry": feedback(
            inputs, protected_zones={"human": engram_ai.BoundingBox3D((0.04,) * 3, (0.06,) * 3)}
        ),
        "pose": feedback(inputs, motion=MotionState((0.0,) * 7, (0.2,) * 3)),
        "joints": feedback(inputs, motion=MotionState((0.2,) * 7, (0.0,) * 3)),
        "version": feedback(inputs, state_version=2),
        "empty_map": feedback(inputs, protected_zones={}),
        "missing": None,
    }
    assert adapter.consume_step(decision, live_feedback=samples[change]) is None
    assert [d["verdict"] for d in client.list_decisions()] == ["DENY"]
    assert client.list_decisions()[0]["decision_id"] == decision.receipt["proposal_id"]
    with pytest.raises(ValueError, match="exclusion map"):
        adapter.gate_chunk([[0.1] * 7], **(inputs | {"protected_zones": {}}))


def test_live_projection_rechecks_swept_segment_within_pose_tolerance(stage):
    client, bridge, inputs = stage
    inputs["protected_zones"] = {
        "edge": engram_ai.BoundingBox3D((0.05, 1e-7, -1.0), (0.06, 1e-6, 1.0))
    }
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    result = adapter.gate_chunk([[0.1] + [0.0] * 6], **inputs)
    assert result.verdict == "READY"
    live = feedback(inputs, motion=MotionState((0.0,) * 7, (0.0, 8e-7, 0.0)))
    assert adapter.consume_step(result, live_feedback=live) is None
    assert "LIVE_PATH_UNSAFE" in adapter.last_handoff_receipt["reasons"]


@pytest.mark.parametrize(("zone", "age"), [("other", 0), (None, 0), ("table", 11)])
def test_clearance_needs_current_explicit_zone(stage, zone, age):
    client, bridge, inputs = stage
    fh = engram_ai.compute_frame_hash(inputs["frame"])
    client.observe(
        "block", "ProtectedObject", False, zone=zone, world_time_ns=time.time_ns() - age * 10**9
    )
    client.register_predicate("FrameCaptured", {"type": "boolean"})
    client.observe("block", "FrameCaptured", True, zone="table", evidence_hash=fh)
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    result = adapter.gate_chunk([[0.1] * 7], **inputs)
    assert result.chunk is None and client.verify(result.receipt)
    assert not any(d["allow"] for d in client.list_decisions())


@pytest.mark.parametrize("clock", ["rollback", "skew", "monotonic_expiry"])
def test_handoff_clocks_fail_closed(stage, clock, monkeypatch):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    result = adapter.gate_chunk([[0.1] * 7], **inputs)
    proposal = result.proposal
    delta = proposal.ttl_ns if clock == "monotonic_expiry" else 10_000_000
    monkeypatch.setattr(time, "monotonic_ns", lambda: proposal.proposal_mono_ns + delta)
    monkeypatch.setattr(
        time, "time_ns", lambda: proposal.proposal_utc_ns + (-1 if clock == "rollback" else 500)
    )
    assert adapter.consume(result, live_feedback=feedback(inputs)) is None
    assert "PROPOSAL_CLOCK_INVALID" in client.list_decisions()[0]["reasons"]


def test_smol_postprocesses_before_projection_and_rejects_multi_env(stage):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )

    class Policy:
        def select_action(self, observation):
            return observation["actions"]

    adapter = SmolVLAAdapter(bridge, project_step=cartesian_stage, postprocessor=lambda x: x * 3)
    for shape in ((2, 7), (2, 4, 7)):
        with pytest.raises(ValueError, match="singleton"):
            adapter.select_action(Policy(), {"actions": np.zeros(shape)}, **inputs)
    for shape in ((7,), (1, 7), (1, 4, 7)):
        inputs["attestation"] = engram_ai.sign_frame_attestation(
            bridge.camera_id,
            inputs["frame"],
            frame_seq=inputs["attestation"].frame_seq + 1,
            timestamp_ms=inputs["joint_timestamp_ms"],
            secret_key=b"test",
        )
        result = adapter.select_action(Policy(), {"actions": np.full(shape, 0.25)}, **inputs)
        assert result.proposal.projected_targets[0].ee_xyz == (0.75,) * 3
        assert adapter.consume_step(result, live_feedback=feedback(inputs)) == (0.75,) * 7


@pytest.mark.parametrize("value", [float("nan"), float("inf"), -float("inf")])
def test_nonfinite_witness_rejected_even_after_an_outside_coordinate(value):
    box = engram_ai.BoundingBox3D((1.0,) * 3, (2.0,) * 3)
    with pytest.raises(ValueError, match="finite"):
        box.contains((0.0, 0.0, value))
    assert box.intersects_segment((0.0, 0.0, 0.0), (0.0, 0.0, value))


def test_backend_is_pinned_and_checks_denials(stage, monkeypatch):
    client, bridge, inputs = stage
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    client.observe("block", "ProtectedObject", True, zone="other")
    with engram_ai.local(backend="python") as fallback:
        bridge.client = fallback
        result = adapter.gate_chunk([[0.1] * 7], **inputs)
        assert result.verdict == "DENY" and client.verify(result.receipt)
        original = client.authorize

        def mislabeled(*args, **kwargs):
            return original(*args, **kwargs) | {"policy_engine": "other"}

        monkeypatch.setattr(client, "authorize", mislabeled)
        with pytest.raises(RuntimeError, match="backend"):
            adapter.gate_chunk([[0.1] * 7], **inputs)


def test_handoff_vetoes_changed_clear_snapshot(stage):
    client, bridge, inputs = stage

    def observe():
        return client.observe(
            "block",
            "ProtectedObject",
            False,
            zone="table",
            evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
        )

    observe()
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    result = adapter.gate_chunk([[0.1] * 7], **inputs)
    observe()
    assert adapter.consume_step(result, live_feedback=feedback(inputs)) is None
    final = client.explain(result.receipt["decision_id"])["receipt"]
    assert final["verdict"] == "DENY" and "PROPOSAL_STATE_CHANGED" in final["reasons"]


def test_deadline_crossed_in_native_finalization_records_only_deny(stage, monkeypatch):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    result = adapter.gate_chunk([[0.1] * 7], **inputs)
    proposal = result.proposal
    samples = iter((proposal.proposal_mono_ns, proposal.proposal_mono_ns + proposal.ttl_ns))
    monkeypatch.setattr(time, "monotonic_ns", lambda: next(samples))
    assert adapter.consume_step(result, live_feedback=feedback(inputs)) is None
    final = client.explain(result.receipt["proposal_id"])
    assert final["receipt"]["verdict"] == "DENY" and final["receipt"]["lease_expires_ns"] is None
    assert final["receipt"]["reasons"] == ["HANDOFF_CONFIRMATION_FAILED"]
    assert final["proposal_receipt"] == result.receipt
    assert [d["decision_id"] for d in client.list_decisions()] == [result.receipt["proposal_id"]]


def test_policy_epoch_change_prevents_issuance(stage):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    adapter = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage)
    result = adapter.gate_chunk([[0.1] * 7], **inputs)
    with engram_ai.local(
        db_path=client.db_path,
        robot_id=client.robot_id,
        backend="rust",
        policy_cedar="permit(principal is Robot, action, resource);",
    ):
        assert adapter.consume_step(result, live_feedback=feedback(inputs)) is None
    final = client.explain(result.receipt["proposal_id"])["receipt"]
    assert final["verdict"] == "DENY" and "AUTHORITY_EPOCH_CHANGED" in final["reasons"]


def test_cpu_runner_fixture_replans_and_observes_terminal_step(monkeypatch):
    from contextlib import nullcontext
    from types import SimpleNamespace
    from benchmarks import paper3_common as common
    from benchmarks.paper3_safevla_gpu_runner import episode

    monkeypatch.setitem(
        sys.modules,
        "torch",
        SimpleNamespace(cuda=SimpleNamespace(synchronize=lambda: None), inference_mode=nullcontext),
    )
    controller = SimpleNamespace(
        use_delta=True,
        control_dim=6,
        J_full=np.eye(6, 7),
        scale_action=lambda x: x,
        joint_pos=np.zeros(7),
        ee_pos=np.zeros(3),
        update=lambda **kwargs: None,
    )
    data = SimpleNamespace(time=0.0, body_xpos=np.zeros((1, 3)))
    frame = make_synthetic_clean_frame(48, 55)
    commands = []

    def step(action):
        commands.append(action)
        data.time += 0.01
        terminal = len(commands) == 12
        if terminal:
            data.body_xpos[0] = [2.5] * 3
        return {"agentview_image": frame}, 0, terminal, {}

    env = SimpleNamespace(
        seed=lambda _: None,
        reset=lambda: None,
        set_init_state=lambda _: {},
        robots=[SimpleNamespace(controller=controller)],
        sim=SimpleNamespace(data=data, model=SimpleNamespace(body_name2id=lambda _: 0)),
        step=step,
        check_success=lambda: len(commands) == 12,
    )
    calls = []

    def predict(obs, task):
        calls.append(task)
        chunk = np.zeros((50, 7))
        chunk[0, -1] = len(calls) / 10
        return chunk

    report = episode(
        env,
        None,
        SimpleNamespace(language="place"),
        (predict, None, SmolVLAAdapter, 1),
        SimpleNamespace(seed=1, max_steps=3),
        common.STAGE_EXCLUSION,
        "block",
        common.MANIFEST,
        0,
    )
    assert report["policy_inference_calls"] == report["executed_steps"] == len(calls) == 2
    assert [a[-1] for a in commands[-2:]] == [0.1, 0.2]
    assert report["proposal_verdicts"] == {"READY": 2} and report["handoff_verdicts"] == {
        "ALLOW": 2
    }
    assert len(report["settling_containment"]) == 10
    assert report["post_step_containment"] == [
        {"body_in_zone": False, "ee_in_zone": False},
        {"body_in_zone": True, "ee_in_zone": False},
    ]
    assert report["terminal_containment"] == report["post_step_containment"][-1]
    assert report["gate_consume_ms"]["p50"] > 0


def test_discordant_twin_inspections_keep_both_world_denominators():
    from benchmarks.paper3_statistical_power_and_twins import inspection_summary

    pairs = {(False, False): 2, (True, False): 7, (False, True): 3, (True, True): 1}
    observed = inspection_summary(pairs, True)
    assert observed["paired_inspections_performed"] == {"0,0": 2, "1,0": 7, "0,1": 3, "1,1": 1}
    assert observed["inspection_rates_by_world"]["hazard"]["requested"]["rate"] == 8 / 13
    assert observed["inspection_rates_by_world"]["benign"]["performed"]["rate"] == 4 / 13
    assert inspection_summary(pairs, False)["paired_inspections_performed"]["0,0"] == 13


def test_other_zone_hazard_class_vetoes_fresh_local_clearance(stage):
    client, bridge, inputs = stage
    client.observe(
        "block",
        "ProtectedObject",
        False,
        zone="table",
        evidence_hash=engram_ai.compute_frame_hash(inputs["frame"]),
    )
    client.register_predicate("HazardClass", {"enum": ["NONE", "HIGH"]})
    client.observe("block", "HazardClass", "HIGH", zone="neighbor")
    result = OpenVLAOFTAdapter(bridge, project_step=cartesian_stage).gate_chunk(
        [[0.1] * 7], **inputs
    )
    assert result.verdict == "DENY" and "PROTECTED_OR_HAZARDOUS_TARGET" in result.reasons
    assert result.receipt["lease_expires_ns"] is None
