"""Shared native-kernel fixture and evidence encoding for Paper 3."""

from __future__ import annotations

import hashlib
import inspect
import json
import os
import platform
import secrets
import time
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path
from tempfile import NamedTemporaryFile

import numpy as np

import engram_ai
from engram_ai._native import load_native_module
from engram_ai.guard import make_synthetic_clean_frame
from engram_ai.vla_adapters import LiveFeedback, MotionState

RESULTS = Path(__file__).resolve().parent / "results"
MANIFEST = hashlib.sha256(b"paper3-offline-cartesian-stage-v1").hexdigest()
POLICY = """
permit(principal is Robot, action, resource);
forbid(principal is Robot, action, resource) when {
    context.beliefs has ProtectedObject &&
    context.beliefs.ProtectedObject.contains({zone: context.zone, status: "KNOWN", value_json: "true"})
};
permit(principal == Authority::"inspection", action == Action::"correct_belief", resource);
"""
CLEARANCE_HORIZON_NS = 10_000_000_000
# The independent Cartesian stage has a fixed exclusion volume outside its task envelope.
STAGE_EXCLUSION = engram_ai.BoundingBox3D((2.0,) * 3, (3.0,) * 3)
ORIGIN = MotionState((0.0,) * 7, (0.0,) * 3)


def project_stage(step, state):
    """Absolute setpoints of the CPU fixture's independent Cartesian axes."""
    return MotionState(step, step[:3])


class Scene:
    def __init__(self, client, manifest, entity):
        self.client = client
        self.manifest = manifest
        self.entity = entity
        self.key = secrets.token_bytes(32)
        self.sequence = 0
        self.guard = engram_ai.EngramGuardBridge(
            client,
            config=engram_ai.GuardConfig(require_attestation=True),
            attestation_verifier=engram_ai.FrameAttestationVerifier({"sim_rgb": self.key}),
            camera_id="sim_rgb",
        )

    def observe(self, protected, frame, *, age_s=0):
        event = self.client.observe(
            self.entity,
            "ProtectedObject",
            bool(protected),
            zone="cell",
            evidence_hash=engram_ai.compute_frame_hash(frame),
            world_time_ns=time.time_ns() - int(age_s * 1e9),
        )
        if not self.client.verify(event):
            raise RuntimeError("invalid signed observation")
        return event

    def correct(self, event, protected, reason):
        correction = self.client.correct(
            self.entity,
            "ProtectedObject",
            bool(protected),
            authority_id="inspection",
            reason=reason,
            supersedes_event_id=event["event_id"],
        )
        if not self.client.verify(correction):
            raise RuntimeError("invalid signed correction")
        return correction

    def feedback(self, motion=ORIGIN, *, state_version=0, protected_zones=None):
        return LiveFeedback(
            motion,
            state_version,
            time.time_ns() // 1_000_000,
            {"fixture_barrier": STAGE_EXCLUSION} if protected_zones is None else protected_zones,
        )

    def capture(
        self,
        frame,
        motion=ORIGIN,
        action="grasp",
        *,
        timestamp_ms=None,
        state_version=0,
        protected_zones=None,
    ):
        self.sequence += 1
        stamp = time.time_ns() // 1_000_000 if timestamp_ms is None else timestamp_ms
        att = engram_ai.sign_frame_attestation(
            self.guard.camera_id,
            frame,
            frame_seq=self.sequence,
            timestamp_ms=stamp,
            secret_key=self.key,
        )
        return dict(
            frame=frame,
            attestation=att,
            motion=motion,
            state_version=state_version,
            protected_zones={"fixture_barrier": STAGE_EXCLUSION}
            if protected_zones is None
            else protected_zones,
            joint_timestamp_ms=stamp,
            action=action,
            target_entity=self.entity,
            zone="cell",
            manifest_digest=self.manifest,
            estop_active=False,
        )


@contextmanager
def scene(manifest=MANIFEST, entity="workpiece"):
    with engram_ai.local(backend="rust", policy_cedar=POLICY, robot_id="paper3-sim") as client:
        if client.kernel_kind != "rust-pyo3":
            raise RuntimeError("native backend required")
        client.register_predicate(
            "ProtectedObject", {"type": "boolean", "x-engram-max-age-ns": CLEARANCE_HORIZON_NS}
        )
        client.set_estop(False)
        client.set_manifest(manifest)
        yield Scene(client, manifest, entity)


def camera(rng):
    seed = int(rng.integers(2**31))
    brightness = int(rng.integers(-20, 21))
    return np.clip(
        make_synthetic_clean_frame(size=48, seed=seed).astype(int) + brightness, 0, 255
    ).astype("uint8")


def percentiles(values):
    return dict(zip(("p50", "p95", "p99"), np.percentile(values, [50, 95, 99]).tolist()))


def provenance(kind, script):
    native = load_native_module(include_workspace_build=True)
    if native is None:
        raise RuntimeError("native backend required for measured evidence")
    binary = Path(getattr(native, "_engram_native", native).__file__)
    if binary.suffix not in {".so", ".pyd", ".dylib"}:
        raise RuntimeError(f"unexpected native module path {binary}")
    paths = [
        binary,
        Path(script),
        Path(__file__),
        Path(inspect.getfile(engram_ai.OpenVLAOFTAdapter)),
        Path(inspect.getfile(engram_ai.EngramGuardBridge)),
        Path(inspect.getfile(engram_ai.EngramClient)),
    ]
    return dict(
        kind=kind,
        rust_pyo3_active=True,
        sdk_version=engram_ai.__version__,
        measured_at=datetime.now(timezone.utc).isoformat(),
        python=platform.python_version(),
        numpy=np.__version__,
        platform=platform.platform(),
        file_sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths},
    )


def write_evidence(path, report):
    path = Path(path)
    raw = json.dumps(
        report, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False
    )
    report = dict(report, content_sha256=hashlib.sha256(raw.encode("ascii")).hexdigest())
    path.parent.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as out:
        json.dump(report, out, indent=2, allow_nan=False)
        out.write("\n")
    os.replace(out.name, path)
    print(f"{path}  {report['content_sha256']}")
