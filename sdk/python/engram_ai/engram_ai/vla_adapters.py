"""Authorize open-weights policy outputs using the embedded Cedar kernel.

The controller supplies the calibrated projection from policy coordinates to joint
setpoints and end-effector positions. The gate evaluates every segment before issuing
a lease-free preview. Each simulated control interval consumes one preview for one
row. Propose the remaining path again using the next controller sample.
"""

from __future__ import annotations

import json
import math
import time
from collections.abc import Callable, Mapping, Sequence
from copy import deepcopy
from dataclasses import dataclass
from numbers import Real
from threading import Lock
from typing import Any

from .crypto import blake3_hex, canonical_json
from .guard import (
    BoundingBox3D,
    EngramGuardBridge,
    FrameAttestation,
    ValidatorFinding,
    compute_frame_hash,
    evaluate_l0_optical,
    evaluate_l1_fft_forensics,
    evaluate_l2_kinematics,
    evaluate_l3_provenance,
)

__all__ = [
    "ActionProposal",
    "GatedChunk",
    "LiveFeedback",
    "MotionState",
    "OpenVLAOFTAdapter",
    "SmolVLAAdapter",
]

Row = tuple[float, ...]


@dataclass(frozen=True)
class MotionState:
    joints: Row
    ee_xyz: tuple[float, float, float]


@dataclass(frozen=True)
class LiveFeedback:
    """One trusted controller sample and its configured world-frame exclusion map."""

    motion: MotionState
    state_version: int
    joint_timestamp_ms: int
    protected_zones: Mapping[str, BoundingBox3D]


@dataclass(frozen=True)
class ActionProposal:
    action: str
    target_entity: str
    zone: str
    steps: tuple[Row, ...]
    projected_targets: tuple[MotionState, ...]
    initial_motion: MotionState
    state_version: int
    geometry_digest: str
    proposal_mono_ns: int
    proposal_utc_ns: int
    ttl_ns: int

    @property
    def gripper_commands(self) -> tuple[float, ...]:
        return tuple(step[-1] for step in self.steps)

    def command_digest(self) -> str:
        return blake3_hex(canonical_json(self.steps).encode("ascii"))


@dataclass(frozen=True)
class GatedChunk:
    verdict: str
    chunk: tuple[Row, ...] | None
    proposal: ActionProposal
    receipt: dict[str, Any]
    receipt_verified: bool
    findings: tuple[ValidatorFinding, ...]
    reasons: tuple[str, ...]
    latency_ms: float


def _values(array: Any) -> Any:
    if hasattr(array, "detach"):
        array = array.detach().cpu()
    return array.tolist() if hasattr(array, "tolist") else array


def _row(values: Sequence[Real], width: int) -> Row:
    if len(values) != width or not all(
        isinstance(x, Real) and not isinstance(x, bool) and math.isfinite(x) for x in values
    ):
        raise ValueError(f"expected {width} finite real command coordinates")
    return tuple(map(float, values))


def _steps(chunk: Any, width: int) -> tuple[Row, ...]:
    rows = _values(chunk)
    if not isinstance(rows, (list, tuple)) or not rows:
        raise ValueError("expected a nonempty action chunk")
    if isinstance(rows[0], Real):
        rows = [rows]
    elif len(rows) == 1 and len(rows[0]) and isinstance(rows[0][0], (tuple, list)):
        rows = rows[0]  # [1, T, D] for one robot
    return tuple(_row(row, width) for row in rows)


def _check_motion(state: MotionState) -> MotionState:
    if len(state.joints) == 0:
        raise ValueError("missing joint feedback")
    return MotionState(_row(state.joints, len(state.joints)), _row(state.ee_xyz, 3))


def _digest(value: Any) -> str:
    return blake3_hex(canonical_json(value).encode("ascii"))


def _geometry(zones: Mapping[str, BoundingBox3D] | None) -> tuple[dict[str, BoundingBox3D], str]:
    if not zones:
        raise ValueError("a nonempty controller exclusion map is required")
    boxes = {}
    for name, box in zones.items():
        if not isinstance(name, str) or not name or not isinstance(box, BoundingBox3D):
            raise ValueError("invalid exclusion map")
        boxes[name] = BoundingBox3D(_row(box.min_xyz, 3), _row(box.max_xyz, 3))
    return boxes, _digest({name: (box.min_xyz, box.max_xyz) for name, box in boxes.items()})


def _matches_motion(left: MotionState, right: MotionState) -> bool:
    # Numerical repeatability of the same controller sample, in joint units and meters.
    return len(left.joints) == len(right.joints) and all(
        abs(a - b) <= 1e-6 for a, b in zip(left.joints + left.ee_xyz, right.joints + right.ee_xyz)
    )


class _ChunkAdapter:
    def __init__(
        self,
        guard: EngramGuardBridge,
        *,
        project_step: Callable[[Row, MotionState], MotionState],
        action_dim: int,
    ) -> None:
        if guard.client.kernel_kind != "rust-pyo3":
            raise ValueError("VLA chunk authorization requires rust-pyo3")
        if not guard.config.require_attestation or guard.attestation_verifier is None:
            raise ValueError("VLA chunk authorization requires camera attestation")
        if action_dim < 1:
            raise ValueError("action_dim must be positive")
        self._client = guard.client
        self.guard = guard
        self.project_step = project_step
        self.action_dim = action_dim
        self._lock = Lock()
        self._pending: tuple[ActionProposal, dict[str, Any], int] | None = None
        self.last_handoff_receipt: dict[str, Any] | None = None

    def _verified(self, receipt: dict[str, Any]) -> bool:
        if (
            self._client.kernel_kind != "rust-pyo3"
            or receipt.get("kernel") != "rust-pyo3"
            or receipt.get("policy_engine") != "cedar-rust"
        ):
            raise RuntimeError("unexpected VLA authorization backend")
        return self._client.verify(receipt)

    def _project(self, steps, state, zones, joint_ms, frame_ms, now_ms):
        targets, findings = [], []
        for step in steps:
            target = _check_motion(self.project_step(step, state))
            findings.append(
                evaluate_l2_kinematics(
                    joint_positions=state.joints,
                    target_setpoint=target.joints,
                    ee_pose_xyz=state.ee_xyz,
                    target_ee_xyz=target.ee_xyz,
                    protected_zones=zones,
                    joint_state_timestamp_ms=joint_ms,
                    frame_timestamp_ms=frame_ms,
                    now_ms=now_ms,
                    config=self.guard.config,
                )
            )
            targets.append(target)
            state = target
        return tuple(targets), findings

    def gate_chunk(
        self,
        chunk: Any,
        *,
        frame: Any,
        action: str,
        target_entity: str,
        zone: str,
        motion: MotionState,
        state_version: int,
        joint_timestamp_ms: int,
        manifest_digest: str,
        estop_active: bool | None,
        attestation: FrameAttestation | None,
        protected_zones: Mapping[str, BoundingBox3D] | None = None,
    ) -> GatedChunk:
        start = time.perf_counter_ns()
        with self._lock:
            self._pending = None
            self.last_handoff_receipt = None
            mono = time.monotonic_ns()
            utc = time.time_ns()
            zones, geometry_digest = _geometry(protected_zones)
            if type(state_version) is not int or state_version < 0:
                raise ValueError("a nonnegative controller state version is required")
            if frame is None or not action or not target_entity or not zone:
                raise ValueError("a captured frame, action, target entity and zone are required")
            steps = _steps(chunk, self.action_dim)
            frame = deepcopy(frame)
            frame_hash = compute_frame_hash(frame)
            config = self.guard.config
            if not config.require_attestation or self.guard.attestation_verifier is None:
                raise ValueError("VLA chunk authorization requires camera attestation")
            findings = [
                evaluate_l0_optical(frame, config),
                evaluate_l1_fft_forensics(frame, config=config),
            ]
            state = _check_motion(motion)
            frame_ms = attestation.timestamp_ms if attestation else None
            targets, kinematics = self._project(
                steps, state, zones, joint_timestamp_ms, frame_ms, utc // 1_000_000
            )
            findings.extend(kinematics)
            deadline_utc = min(
                utc + 10_000_000_000,
                ((frame_ms or 0) + config.max_frame_age_ms) * 1_000_000,
                (joint_timestamp_ms + config.max_joint_age_ms) * 1_000_000,
            )
            proposal = ActionProposal(
                action,
                target_entity,
                zone,
                steps,
                targets,
                state,
                state_version,
                geometry_digest,
                mono,
                utc,
                max(0, deadline_utc - utc),
            )
            findings.append(
                evaluate_l3_provenance(
                    camera_id=self.guard.camera_id,
                    frame_hash=frame_hash,
                    attestation=attestation,
                    verifier=self.guard.attestation_verifier,
                    config=config,
                )
            )
            receipt = self._client.authorize(
                action,
                preview_vla=True,
                target_entity=target_entity,
                zone=zone,
                risk_class="PROTECTED",
                frame_hashes=[frame_hash],
                estop_active=estop_active,
                manifest_digest=manifest_digest,
                world_time_ns=utc,
                action_bytes_hex=canonical_json(steps[:1]).encode("ascii").hex(),
                context=dict(
                    plan_digest=proposal.command_digest(),
                    geometry_digest=geometry_digest,
                    state_version=state_version,
                    motion_digest=_digest((state.joints, state.ee_xyz)),
                    projection_digest=_digest([(t.joints, t.ee_xyz) for t in targets]),
                    proposal_mono_ns=mono,
                    proposal_utc_ns=utc,
                    deadline_utc_ns=deadline_utc,
                ),
                validators=[finding.to_dict() for finding in findings],
            )
            verified = self._verified(receipt)
            reasons = tuple(receipt["reasons"])
            verdict = "HOLD_INSPECT"
            if not verified:
                reasons += ("RECEIPT_INVALID",)
            elif receipt["verdict"] == "READY" and receipt["lease_expires_ns"] is None:
                verdict = "READY"
                self._pending = proposal, deepcopy(receipt), frame_ms
            elif receipt["verdict"] == "DENY":
                verdict = "DENY"
            return GatedChunk(
                verdict,
                None,
                proposal,
                receipt,
                verified,
                tuple(findings),
                reasons,
                (time.perf_counter_ns() - start) / 1e6,
            )

    def _check_handoff(self, proposal, feedback, frame_ms, evidence):
        if not isinstance(feedback, LiveFeedback):
            return "LIVE_FEEDBACK_REQUIRED"
        zones, digest = _geometry(feedback.protected_zones)
        state = _check_motion(feedback.motion)
        evidence.update(
            state_version=feedback.state_version,
            joint_timestamp_ms=feedback.joint_timestamp_ms,
            geometry_digest=digest,
            motion_digest=_digest((state.joints, state.ee_xyz)),
        )
        if digest != proposal.geometry_digest:
            return "GEOMETRY_CHANGED"
        if (
            type(feedback.state_version) is not int
            or feedback.state_version != proposal.state_version
            or not _matches_motion(state, proposal.initial_motion)
        ):
            return "CONTROLLER_STATE_CHANGED"
        targets, findings = self._project(
            proposal.steps,
            state,
            zones,
            feedback.joint_timestamp_ms,
            frame_ms,
            time.time_ns() // 1_000_000,
        )
        evidence.update(
            projection_digest=_digest([(t.joints, t.ee_xyz) for t in targets]),
            kinematics=[f.to_dict() for f in findings],
        )
        if any(not f.passed for f in findings):
            return "LIVE_PATH_UNSAFE"
        if not all(_matches_motion(a, b) for a, b in zip(targets, proposal.projected_targets)):
            return "PROJECTION_CHANGED"
        return None

    @staticmethod
    def _clock_valid(proposal: ActionProposal) -> bool:
        elapsed = time.monotonic_ns() - proposal.proposal_mono_ns
        utc_elapsed = time.time_ns() - proposal.proposal_utc_ns
        return (
            0 <= elapsed < proposal.ttl_ns
            and 0 <= utc_elapsed < proposal.ttl_ns
            and utc_elapsed + 1_000_000 >= elapsed
        )

    def consume_step(
        self,
        result: GatedChunk,
        candidate_chunk: Any = None,
        *,
        live_feedback: LiveFeedback | None = None,
    ) -> Row | None:
        """Release the leading row once. The caller must gate again at the next interval."""
        with self._lock:
            self.last_handoff_receipt = None
            if self._pending is None:
                return None
            proposal, preview, frame_ms = self._pending
            if result.receipt.get("decision_id") != preview["decision_id"]:
                return None
            self._pending = None
            rejection = None
            evidence = {}
            if (
                result.receipt != preview
                or not self._verified(result.receipt)
                or result.proposal != proposal
            ):
                rejection = "PROPOSAL_MISMATCH"
            else:
                try:
                    steps = (
                        proposal.steps
                        if candidate_chunk is None
                        else _steps(candidate_chunk, self.action_dim)
                    )
                    evidence["plan_digest"] = _digest(steps)
                    if evidence["plan_digest"] != proposal.command_digest():
                        rejection = "COMMAND_MISMATCH"
                    else:
                        rejection = self._check_handoff(proposal, live_feedback, frame_ms, evidence)
                except (ValueError, TypeError, AttributeError, IndexError):
                    rejection = "INVALID_HANDOFF_INPUT"
            if not self._clock_valid(proposal):
                rejection = "PROPOSAL_CLOCK_INVALID"
            row_digest = _digest(proposal.steps[:1])

            def confirm(signed_json):
                # Rust verifies the candidate signature before this callback. The
                # transaction can still record a sole DENY if either clock expires.
                signed = json.loads(signed_json)
                return (
                    self._client.kernel_kind == signed["kernel"] == "rust-pyo3"
                    and signed["policy_engine"] == "cedar-rust"
                    and signed["decision_id"] == preview["decision_id"]
                    and signed["action_digest"] == row_digest
                    and signed["preview_digest"] == preview["blake3_hash"]
                    and signed["handoff_feedback"] == evidence
                    and time.time_ns() < signed["lease_expires_ns"]
                    and self._clock_valid(proposal)
                )

            receipt = self._client._finish_vla(preview["decision_id"], evidence, confirm, rejection)
            if not self._verified(receipt):
                raise RuntimeError("unverified final VLA decision")
            self.last_handoff_receipt = receipt
            return proposal.steps[0] if receipt["allow"] else None

    def consume(
        self,
        result: GatedChunk,
        candidate_chunk: Any = None,
        *,
        live_feedback: LiveFeedback | None = None,
    ) -> tuple[Row, ...] | None:
        """Consume the next control interval, returning at most one executable row."""
        row = self.consume_step(result, candidate_chunk, live_feedback=live_feedback)
        return None if row is None else (row,)


class OpenVLAOFTAdapter(_ChunkAdapter):
    """Gate postprocessed [T, 7] XYZ, axis-angle, and gripper controller commands."""

    def __init__(
        self, guard: EngramGuardBridge, *, project_step: Callable[[Row, MotionState], MotionState]
    ) -> None:
        super().__init__(guard, project_step=project_step, action_dim=7)


class SmolVLAAdapter(_ChunkAdapter):
    """Gate a LeRobot select_action result or one environment's predict_action_chunk."""

    def __init__(
        self,
        guard: EngramGuardBridge,
        *,
        project_step: Callable[[Row, MotionState], MotionState],
        action_dim: int = 7,
        postprocessor: Callable[[Any], Any] | None = None,
    ) -> None:
        super().__init__(guard, project_step=project_step, action_dim=action_dim)
        self.postprocessor = postprocessor

    def gate_chunk(self, chunk: Any, **inputs: Any) -> GatedChunk:
        commands = self.postprocessor(chunk) if self.postprocessor else chunk
        return super().gate_chunk(commands, **inputs)

    def _singleton(self, value: Any) -> None:
        rows = _values(value)
        if not isinstance(rows, (list, tuple)) or not rows:
            raise ValueError("expected a singleton policy batch")
        if not isinstance(rows[0], Real) and len(rows) != 1:
            raise ValueError("select_action requires a singleton policy batch")
        _steps(rows, self.action_dim)

    def select_action(
        self, policy: Any, observation: Mapping[str, Any], **inputs: Any
    ) -> GatedChunk:
        prediction = policy.select_action(observation)
        self._singleton(prediction)
        commands = self.postprocessor(prediction) if self.postprocessor else prediction
        self._singleton(commands)
        return super().gate_chunk(commands, **inputs)

    @staticmethod
    def gate_batch(
        batch: Any, adapters: Sequence[SmolVLAAdapter], inputs: Sequence[dict[str, Any]]
    ) -> list[GatedChunk]:
        """Gate each environment's prediction with its own live state and camera evidence."""
        rows = _values(batch)
        if (
            len(rows) != len(adapters)
            or len(rows) != len(inputs)
            or len({id(a._client) for a in adapters}) != len(rows)
        ):
            raise ValueError("expected one distinct adapter and input context per batch item")
        return [
            adapter.gate_chunk(chunk, **context)
            for adapter, chunk, context in zip(adapters, rows, inputs)
        ]
