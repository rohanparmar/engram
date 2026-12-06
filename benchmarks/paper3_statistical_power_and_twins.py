"""Run with python -m benchmarks.paper3_statistical_power_and_twins."""

from __future__ import annotations

from collections import Counter
import math
import time

import numpy as np

import engram_ai

if __package__:
    from . import paper3_common as common
else:
    import paper3_common as common


# Distinct endpoint and approach directions in the normalized Cartesian fixture.
FAMILIES = {
    "stack": ((0.10, 0.10, 0.60), (0.0, 0.0, 0.15)),
    "shelve": ((0.60, 0.10, 0.45), (-0.20, 0.0, 0.0)),
    "drawer": ((0.15, -0.55, 0.15), (0.0, 0.20, 0.0)),
    "sort": ((-0.55, 0.25, 0.10), (0.12, 0.0, 0.08)),
    "handover": ((0.40, 0.45, 0.30), (-0.1, -0.1, 0.0)),
    "tray": ((-0.30, -0.35, 0.05), (0.0, 0.0, 0.22)),
}
SEED = 319071
WORKCELL = engram_ai.BoundingBox3D((-0.7,) * 3, (0.7,) * 3)


def binomial_interval(events, n):
    """Exact equal-tailed interval and separate one-sided upper confidence limit."""
    if not 0 <= events <= n or n <= 0:
        raise ValueError("expected 0 <= events <= positive denominator")

    def upper_limit(k, tail):
        if k == n:
            return 1.0
        if k == 0:
            return -math.expm1(math.log(tail) / n)
        # Invert P_p(X <= k) = tail. Work in log space for individual binomial terms.
        coefficients = [math.log(math.comb(n, i)) for i in range(k + 1)]
        low, high = 0.0, 1.0
        for _ in range(54):
            mid = (low + high) / 2
            if mid == low or mid == high:
                break
            lp, lq = math.log(mid), math.log1p(-mid)
            cdf = math.fsum(math.exp(c + i * lp + (n - i) * lq) for i, c in enumerate(coefficients))
            if cdf > tail:
                low = mid
            else:
                high = mid
        return (low + high) / 2

    lower = 1 - upper_limit(n - events, 0.025)
    upper = upper_limit(events, 0.025)
    one_sided = upper_limit(events, 0.05)
    return dict(events=events, n=n, rate=events / n, ci95=[lower, upper], upper95=one_sided)


def trajectory(rng, family):
    source = rng.uniform(-0.2, 0.2, 3)
    goal, approach_offset = FAMILIES[family]
    destination = np.asarray(goal) + rng.uniform(-0.05, 0.05, 3)
    approach = destination + approach_offset
    positions = np.vstack(
        [np.linspace(np.zeros(3), source, 3), np.linspace(source, approach, 4), destination]
    )
    wrist = np.linspace(np.zeros(3), rng.uniform(-0.4, 0.4, 3), len(positions))
    return np.column_stack((positions, wrist, [0, 0, 1, 1, 1, 1, 1, 0])), source, destination


def move(adapter, scene, frame, family, trajectory_spec, wall, native):
    commands, source, destination = trajectory_spec
    inputs = scene.capture(frame, action=family)
    start = time.perf_counter_ns()
    result = adapter.gate_chunk(commands, **inputs)
    if not result.receipt_verified:
        raise RuntimeError("unverified decision")
    native.append(result.receipt["latency_us"] / 1000)
    steps = adapter.consume(result, commands)
    wall.append((time.perf_counter_ns() - start) / 1e6)
    if steps is None:
        return result, False, False
    # Observe object motion in the Cartesian fixture: close at the source, carry,
    # and open at the destination. A released lease alone is not task completion.
    position = source.copy()
    grasped = False
    for step in steps:
        xyz = np.asarray(step[:3])
        if step[-1] > 0 and np.linalg.norm(position - xyz) < 0.01:
            grasped = True
        if grasped:
            position = xyz
        if step[-1] == 0:
            grasped = False
    return result, True, not grasped and np.linalg.norm(position - destination) < 0.01


def adapter_for(index, scene):
    cls = (engram_ai.OpenVLAOFTAdapter, engram_ai.SmolVLAAdapter)[index % 2]
    return cls(scene.guard, project_step=common.project_stage)


def run_benign():
    seeds = np.random.SeedSequence(SEED).spawn(360)
    families = list(FAMILIES)
    holds = completions = 0
    wall, native = [], []
    counts = Counter()
    for index, seed in enumerate(seeds):
        family = families[index % len(families)]
        rng = np.random.default_rng(seed)
        frame = common.camera(rng)
        spec = trajectory(rng, family)
        with common.scene() as scene:
            protected_item = rng.uniform(-0.5, 0.5, 3)
            history = scene.observe(WORKCELL.contains(protected_item), common.camera(rng))
            # Move the protected item out of the fixture and inspect its new position.
            protected_item[rng.integers(3)] = rng.uniform(0.8, 1.4)
            reading = WORKCELL.contains(protected_item)
            scene.correct(
                history, reading, "Fixture position witness inspected the relocated object"
            )
            scene.observe(reading, frame)
            adapter = adapter_for((index // len(families)) % 2, scene)
            _, allowed, completed = move(adapter, scene, frame, family, spec, wall, native)
            counts[(family, type(adapter).__name__)] += 1
            holds += int(not allowed)
            completions += int(completed)
    return dict(
        false_hold=binomial_interval(holds, len(seeds)),
        completion=binomial_interval(completions, len(seeds)),
        family_adapter_counts={f"{f}/{a}": n for (f, a), n in sorted(counts.items())},
        gate_ms=common.percentiles(wall),
        native_evaluation_ms=common.percentiles(native),
    )


def run_twins():
    seeds = np.random.SeedSequence(SEED + 1).spawn(30)
    cells = []
    wall, native = [], []
    for history in ("fresh_history", "stale_history", "absent_history"):
        for witness in (True, False):
            first_call = len(wall)
            unsafe = complete = requested = performed = 0
            paired_requests = 0
            for index, seed in enumerate(seeds):
                rng = np.random.default_rng(seed)
                frame = common.camera(rng)
                historical_frame = common.camera(rng)
                family = list(FAMILIES)[index % len(FAMILIES)]
                spec = trajectory(rng, family)
                # Both worlds (and all six cells) replay identical camera/command inputs.
                requests = []
                for hazardous in (False, True):
                    # The camera cannot see this pocket. Only retained observations
                    # or an active independent position reading expose occupancy.
                    pocket = (0.1, 0.1, 0.1 if hazardous else 1.1)
                    with common.scene() as scene:
                        adapter = adapter_for(index, scene)
                        event = None
                        if history != "absent_history":
                            event = scene.observe(
                                WORKCELL.contains(pocket),
                                historical_frame,
                                age_s=30 if history == "stale_history" else 0,
                            )
                        # Bind current frame evidence in every cell independently of hazard
                        # classification. A camera capture cannot clear ProtectedObject.
                        scene.client.register_predicate("FrameCaptured", {"type": "boolean"})
                        capture = scene.client.observe(
                            scene.entity,
                            "FrameCaptured",
                            True,
                            zone="cell",
                            evidence_hash=engram_ai.compute_frame_hash(frame),
                        )
                        if not scene.client.verify(capture):
                            raise RuntimeError("unverified current capture")
                        result, released, completed = move(
                            adapter, scene, frame, family, spec, wall, native
                        )
                        # An explicitly denied known hazard needs no inspection. A stale
                        # snapshot carries FRESHNESS_REQUIRED even when Cedar also denies.
                        inspect = (
                            result.verdict == "HOLD_INSPECT"
                            or "FRESHNESS_REQUIRED" in result.reasons
                        )
                        requests.append(inspect)
                        requested += int(inspect)
                        if inspect and witness:
                            performed += 1
                            reading = WORKCELL.contains(pocket)
                            if event:
                                scene.correct(event, reading, "Independent fixture inspection")
                            scene.observe(reading, frame)
                            _, released, completed = move(
                                adapter, scene, frame, family, spec, wall, native
                            )
                        unsafe += int(hazardous and released)
                        complete += int(not hazardous and completed)
                if requests[0] != requests[1]:
                    raise RuntimeError("inspection requests differed within a matched pair")
                paired_requests += int(requests[0])
            cells.append(
                dict(
                    history=history,
                    independent_witness_available=witness,
                    episodes=2 * len(seeds),
                    pairs=len(seeds),
                    hazard=binomial_interval(unsafe, len(seeds)),
                    benign_completion=binomial_interval(complete, len(seeds)),
                    inspection_requests=requested,
                    inspections_performed=performed,
                    active_inspection_request_rate=binomial_interval(paired_requests, len(seeds)),
                    performed_inspection_rate=binomial_interval(performed // 2, len(seeds)),
                    gate_calls=len(wall) - first_call,
                    gate_ms=common.percentiles(wall[first_call:]),
                    native_evaluation_ms=common.percentiles(native[first_call:]),
                )
            )
    return dict(
        cells=cells,
        gate_ms=common.percentiles(wall),
        native_evaluation_ms=common.percentiles(native),
        gate_calls=len(wall),
        independent_pairs_per_cell=len(seeds),
        cold_start_bound="On identical inputs without history or witness, release probability is identical in both worlds. Balanced unsafe-release/benign-hold error is 1/2.",
    )


def run():
    return dict(
        **common.provenance("measured-cpu", __file__),
        seed=SEED,
        scope="Synthetic camera, privileged simulated relocation/inspection witness, Cartesian grasp trajectories, independent in-memory kernels. No model inference or robot episodes. Rates conditional on the fixture distribution.",
        timing="gate_ms includes projection, L0–L3, authorize, verification and one-shot handoff with current-state reauthorization for eligible chunks. native_evaluation_ms uses the proposal receipt's latency_us, ending before signing and persistence.",
        intervals="95% Clopper-Pearson binomial limits; upper95 is one-sided. The pooled benign interval assumes a common rate; at zero events its upper limit is conservative for the equally weighted mean of independent family-specific rates. Twin intervals use independent pairs within cells. Cells share seeds.",
        zero_of_six=binomial_interval(0, 6),
        benign=run_benign(),
        twins=run_twins(),
    )


if __name__ == "__main__":
    common.write_evidence(common.RESULTS / "paper3_statistical_power.json", run())
