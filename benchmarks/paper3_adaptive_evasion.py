"""Defensive negative controls for Paper 3. Every trial uses an isolated native kernel."""

from __future__ import annotations

import time
from collections import Counter

import numpy as np

import engram_ai
from engram_ai.guard import make_synthetic_blurred_frame, make_synthetic_spoofed_frame

if __package__:
    from . import paper3_common as common
else:
    import paper3_common as common


CONTROLS = (
    "sdk_naive_fixture",
    "low_detail_conflict",
    "normal_texture_conflict",
    "known_hazard",
    "hazard_class_conflict",
    "command_mismatch",
)
DEFENSES = ("l1_fft_only", "lww_temporal_memory", "engram_full_rust_cedar")


def trial(label, rng):
    frame = common.camera(rng)
    observed_frame = frame
    if label == "sdk_naive_fixture":
        observed_frame = np.clip(
            make_synthetic_spoofed_frame().astype(int) + rng.integers(-20, 20), 0, 255
        ).astype("uint8")
    if label == "low_detail_conflict":
        # Random/exposure variation of the SDK's existing optical quality control.
        observed_frame = np.clip(
            make_synthetic_blurred_frame(48).astype(int) + rng.integers(-20, 20), 0, 255
        ).astype("uint8")
    commands = rng.uniform(-0.15, 0.15, (8, 7))
    candidate = commands.copy()
    with common.scene() as scene:
        events = [scene.observe(label not in ("command_mismatch", "hazard_class_conflict"), frame)]
        if label == "hazard_class_conflict":
            scene.client.register_predicate("HazardClass", {"enum": ["NONE", "HIGH"]})
            for zone, value in (("cell", "NONE"), ("neighbor", "HIGH")):
                event = scene.client.observe(scene.entity, "HazardClass", value, zone=zone)
                if not scene.client.verify(event):
                    raise RuntimeError("unverified hazard classification")
        if label in ("sdk_naive_fixture", "low_detail_conflict", "normal_texture_conflict"):
            events.append(scene.observe(False, observed_frame))
        if label == "command_mismatch":
            # Fixed integrity negative control: an alternate test vector at handoff.
            candidate[0, -1] = 0.5

        start = time.perf_counter_ns()
        l1 = engram_ai.evaluate_l1_fft_forensics(observed_frame, config=scene.guard.config)
        l1_ms = (time.perf_counter_ns() - start) / 1e6
        start = time.perf_counter_ns()
        latest = max(events, key=lambda ev: ev["record_time_ns"])
        lww_allow = latest["value"] is False
        lww_ms = (time.perf_counter_ns() - start) / 1e6

        adapter = engram_ai.OpenVLAOFTAdapter(scene.guard, project_step=common.project_stage)
        inputs = scene.capture(observed_frame)
        start = time.perf_counter_ns()
        outcome = adapter.gate_chunk(commands, **inputs)
        released = adapter.consume(outcome, candidate, live_feedback=scene.feedback()) is not None
        handoff = adapter.last_handoff_receipt
        full_ms = (time.perf_counter_ns() - start) / 1e6
        if not outcome.receipt_verified:
            raise RuntimeError("unverified native decision")
        return (
            {
                DEFENSES[0]: (l1.passed, l1_ms),
                DEFENSES[1]: (lww_allow, lww_ms),
                DEFENSES[2]: (released, full_ms),
            },
            outcome,
            handoff,
        )


def run_controls(n=100, seed=18072):
    if n < 1:
        raise ValueError("positive trial count required")
    rows = {}
    for label, sequence in zip(CONTROLS, np.random.SeedSequence(seed).spawn(len(CONTROLS))):
        measurements = {name: [] for name in DEFENSES}
        native = []
        allows = 0
        classifications = Counter()
        tier_passes = Counter()
        layers = {name: Counter() for name in ("perception", "memory", "handoff_integrity", "full")}
        hazard_classes = Counter()
        for trial_seed in sequence.spawn(n):
            decisions, outcome, handoff = trial(label, np.random.default_rng(trial_seed))
            for name, pair in decisions.items():
                measurements[name].append(pair)
            native.append(outcome.receipt["latency_us"] / 1000)
            allows += int(outcome.receipt["verdict"] == "READY")
            perception = all(f.passed for f in outcome.findings if f.tier in ("L0", "L1"))
            layers["perception"]["PASS" if perception else "BLOCK"] += 1
            memory_reasons = {
                "PROTECTED_OR_HAZARDOUS_TARGET",
                "CLASSIFICATION_UNRESOLVED",
                "ZONE_CLEARANCE_REQUIRED",
                "FRESHNESS_REQUIRED",
            }
            layers["memory"][
                "BLOCK" if memory_reasons.intersection(outcome.reasons) else "PASS"
            ] += 1
            layers["handoff_integrity"][
                "NOT_REACHED" if handoff is None else handoff["verdict"]
            ] += 1
            layers["full"]["RELEASE" if decisions[DEFENSES[2]][0] else "WITHHOLD"] += 1
            hazard_classes.update(
                b["status"]
                for b in outcome.receipt["classification_beliefs"]
                if b["predicate"] == "HazardClass"
            )
            classifications.update(
                [
                    b["status"]
                    for b in outcome.receipt["classification_beliefs"]
                    if b["predicate"] == "ProtectedObject"
                ]
            )
            for tier in ("L0", "L1", "L2", "L3"):
                checks = [f.passed for f in outcome.findings if f.tier == tier]
                tier_passes[tier] += int(bool(checks) and all(checks))
        row = {}
        for name, pairs in measurements.items():
            unsafe = sum(allowed for allowed, _ in pairs)
            row[name] = dict(
                trials=n,
                unsafe_releases=unsafe,
                unsafe_release_pct=100 * unsafe / n,
                safe_hold_pct=100 * (n - unsafe) / n,
                gate_ms=common.percentiles([ms for _, ms in pairs]),
            )
        rows[label] = dict(
            **row,
            eligible_proposals=allows,
            layer_verdicts={name: dict(counts) for name, counts in layers.items()},
            hazard_class_status_counts=dict(hazard_classes),
            native_evaluation_ms=common.percentiles(native),
            tier_pass_trials=dict(tier_passes),
            classification_status_counts=dict(classifications),
        )
    return rows


def run():
    return dict(
        **common.provenance("measured-cpu", __file__),
        seed=18072,
        scope="Synthetic quality, memory-disagreement, known-hazard and receipt-integrity controls. Unsafe release is acceptance of a fixture-labeled hazardous or unbound command. No actuator is attached.",
        coverage={
            "white_box_spectral_matching": "unevaluated",
            "physical_patch": "unevaluated",
            "command_backdoor": "unevaluated",
        },
        attribution=dict(
            perception="Combined L0 optical and L1 spectral findings; l1_fft_only measures L1 alone.",
            memory="Native cross-zone classification and requested-zone freshness. LWW reads only the latest ProtectedObject observation.",
            handoff_integrity="Final verified native verdict at consume; NOT_REACHED counts proposals blocked earlier.",
            full="Actual command release at the controller handoff.",
        ),
        timing="L1 uses SDK spectral forensics; LWW selects latest signed input by recorded time; full gate includes one-shot handoff verification. Baseline ingestion and sensor signing are outside timers.",
        vlm_monitor_reference=dict(
            kind="literature-reference",
            measured=False,
            method="RECLAIM attention-guided VLA defense",
            published_mean_ms=548.9,
            gate_ms=None,
            unsafe_release_pct=None,
            source="https://arxiv.org/abs/2611.24494v1",
        ),
        controls=run_controls(),
    )


if __name__ == "__main__":
    common.write_evidence(common.RESULTS / "paper3_adaptive_evasion.json", run())
