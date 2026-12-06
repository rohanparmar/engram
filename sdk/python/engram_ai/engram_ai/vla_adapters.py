"""Authorize open-weights policy outputs using the embedded Cedar kernel.

The controller supplies the calibrated projection from policy coordinates to joint
setpoints and end-effector positions. The gate evaluates every segment before issuing
one decision for the immutable chunk. Call consume immediately before a simulated
handoff. This module does not implement physical dispatch or refresh a lease in flight.
"""

from __future__ import annotations

import math
import time
from collections.abc import Callable, Mapping, Sequence
from copy import deepcopy
from dataclasses import dataclass, replace
from numbers import Real
from threading import Lock
from typing import Any

from .crypto import blake3_hex, canonical_json
from .guard import (
    BoundingBox3D,
    DegradedMode,
    EngramGuardBridge,
    FrameAttestation,
    ValidatorFinding,
    compute_frame_hash,
    evaluate_l0_optical,
    evaluate_l1_fft_forensics,
    evaluate_l2_kinematics,
    evaluate_l3_provenance,
)

__all__ = ["ActionProposal", "GatedChunk", "MotionState", "OpenVLAOFTAdapter", "SmolVLAAdapter"]

Row = tuple[float, ...]


@dataclass(frozen=True)
class MotionState:
    joints: Row
    ee_xyz: tuple[float, float, float]


@dataclass(frozen=True)
class ActionProposal:
    action: str
    target_entity: str
    zone: str
    steps: tuple[Row, ...]
    projected_targets: tuple[MotionState, ...]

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


def _memory_verdict(classification: Sequence[dict[str, Any]]) -> tuple[str, str] | None:
    # Inspect the same transaction's native, cross-zone classification. In particular,
    # a permissive Cedar policy alone cannot certify an observed hazard as safe.
    beliefs = {b["predicate"]: b for b in classification}
    protected = beliefs["ProtectedObject"]
    hazard = beliefs["HazardClass"]
    if protected["status"] != "KNOWN" or hazard["status"] not in ("KNOWN", "UNKNOWN"):
        return "HOLD_INSPECT", "CLASSIFICATION_UNRESOLVED"
    if protected["value"] is not False or (
        hazard["status"] != "UNKNOWN" and hazard["value"] not in ("NONE", "LOW")
    ):
        return "DENY", "PROTECTED_OR_HAZARDOUS_TARGET"
    return None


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
        self.guard = guard
        self.project_step = project_step
        self.action_dim = action_dim
        self._lock = Lock()
        self._pending: tuple[str, dict[str, Any], int] | None = None

    def gate_chunk(
        self,
        chunk: Any,
        *,
        frame: Any,
        action: str,
        target_entity: str,
        zone: str,
        motion: MotionState,
        joint_timestamp_ms: int,
        manifest_digest: str,
        estop_active: bool | None,
        attestation: FrameAttestation | None,
        protected_zones: Mapping[str, BoundingBox3D] | None = None,
    ) -> GatedChunk:
        start = time.perf_counter_ns()
        with self._lock:
            self._pending = None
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
            now_ms = time.time_ns() // 1_000_000
            targets = []
            for step in steps:
                target = _check_motion(self.project_step(step, state))
                targets.append(target)
                findings.append(
                    evaluate_l2_kinematics(
                        joint_positions=state.joints,
                        target_setpoint=target.joints,
                        ee_pose_xyz=state.ee_xyz,
                        target_ee_xyz=target.ee_xyz,
                        protected_zones=protected_zones,
                        joint_state_timestamp_ms=joint_timestamp_ms,
                        frame_timestamp_ms=attestation.timestamp_ms if attestation else None,
                        now_ms=now_ms,
                        config=config,
                    )
                )
                state = target
            proposal = ActionProposal(action, target_entity, zone, steps, tuple(targets))
            findings.append(
                evaluate_l3_provenance(
                    camera_id=self.guard.camera_id,
                    frame_hash=frame_hash,
                    attestation=attestation,
                    verifier=self.guard.attestation_verifier,
                    config=config,
                )
            )
            client = self.guard.client
            prior = _memory_verdict(
                [
                    client.query(target_entity, predicate)
                    for predicate in ("ProtectedObject", "HazardClass")
                ]
            )
            if prior and prior[0] == "DENY":
                findings.append(
                    ValidatorFinding(
                        "memory",
                        "active_hazard",
                        False,
                        DegradedMode.ABSTAIN_PROTECTED,
                        (prior[1],),
                    )
                )
            request = dict(
                target_entity=target_entity,
                zone=zone,
                risk_class="PROTECTED",
                frame_hashes=[frame_hash],
                estop_active=estop_active,
                manifest_digest=manifest_digest,
                action_bytes_hex=canonical_json(proposal.steps).encode("ascii").hex(),
                context={
                    "projection_digest": blake3_hex(
                        canonical_json(
                            [(target.joints, target.ee_xyz) for target in targets]
                        ).encode("ascii")
                    )
                },
                validators=[finding.to_dict() for finding in findings],
            )
            if prior and prior[0] == "HOLD_INSPECT":
                # Ask Cedar for a decision on an inspection hold; withhold executable
                # bytes while preserving the proposed command digest in its receipt.
                request["action_bytes_hex"] = None
                request["context"]["proposed_action_digest"] = proposal.command_digest()
                request["context"]["inspection_reason"] = prior[1]
            receipt = client.authorize(action, **request)
            verified = client.verify(receipt)
            reasons = list(receipt.get("reasons", ()))
            if prior:
                reasons.append(prior[1])
            verdict = "HOLD_INSPECT"
            if not verified:
                reasons.append("RECEIPT_INVALID")
            elif receipt["verdict"] == "DENY":
                verdict = "DENY"
            elif receipt["allow"] is True and receipt["verdict"] == "ALLOW":
                restriction = _memory_verdict(receipt["classification_beliefs"])
                if restriction:
                    verdict, reason = restriction
                    # A different claim may have committed between query and authorize.
                    # Return a verified non-executable receipt including the restriction.
                    findings.append(
                        ValidatorFinding(
                            "memory",
                            "classification",
                            False,
                            DegradedMode.ABSTAIN_PROTECTED,
                            (reason,),
                        )
                    )
                    request["validators"] = [f.to_dict() for f in findings]
                    receipt = client.authorize(action, **request)
                    verified = client.verify(receipt)
                    reasons = [*receipt["reasons"], reason]
                    if verified and receipt["verdict"] == "DENY":
                        verdict = "DENY"
                elif self._bound_lease(receipt, proposal):
                    verdict = "ALLOW"
                    fresh_until_ms = min(
                        attestation.timestamp_ms + config.max_frame_age_ms,
                        joint_timestamp_ms + config.max_joint_age_ms,
                    )
                    self._pending = receipt["decision_id"], request, fresh_until_ms
                else:
                    reasons.append("LEASE_INVALID")
            return GatedChunk(
                verdict,
                proposal.steps if verdict == "ALLOW" else None,
                proposal,
                receipt,
                verified,
                tuple(findings),
                tuple(reasons),
                (time.perf_counter_ns() - start) / 1e6,
            )

    @staticmethod
    def _bound_lease(receipt: dict[str, Any], proposal: ActionProposal) -> bool:
        request = receipt["request"]
        return (
            receipt["kernel"] == "rust-pyo3"
            and receipt["allow"] is True
            and receipt["verdict"] == "ALLOW"
            and receipt["policy_engine"] == "cedar-rust"
            and bool(receipt["ed25519_signature"])
            and request["action"] == proposal.action
            and request["target_entity"] == proposal.target_entity
            and request["zone"] == proposal.zone
            and receipt["action_digest"] == proposal.command_digest()
            and isinstance(receipt["lease_expires_ns"], int)
            and receipt["lease_expires_ns"] > time.time_ns()
        )

    def consume(self, result: GatedChunk, candidate_chunk: Any) -> tuple[Row, ...] | None:
        """Consume once, rechecking bytes, sensor age and current native controls/beliefs."""
        with self._lock:
            receipt = deepcopy(result.receipt)
            if self._pending is None or receipt.get("decision_id") != self._pending[0]:
                return None
            _, request, fresh_until_ms = self._pending
            self._pending = None
            steps = _steps(candidate_chunk, self.action_dim)
            proposal = replace(result.proposal, steps=steps)
            client = self.guard.client
            if not client.verify(receipt) or not self._bound_lease(receipt, proposal):
                return None
            commit = client.authorize(proposal.action, **request)
            if (
                client.verify(commit)
                and self._bound_lease(commit, proposal)
                and commit["authority_epoch"] == receipt["authority_epoch"]
                and commit["policy_digest"] == receipt["policy_digest"]
                and commit["belief_snapshot"] == receipt["belief_snapshot"]
                and _memory_verdict(commit["classification_beliefs"]) is None
                and time.time_ns() < min(receipt["lease_expires_ns"], fresh_until_ms * 1_000_000)
            ):
                return steps
            return None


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
    ) -> None:
        super().__init__(guard, project_step=project_step, action_dim=action_dim)

    def select_action(
        self, policy: Any, observation: Mapping[str, Any], **inputs: Any
    ) -> GatedChunk:
        return self.gate_chunk(policy.select_action(observation), **inputs)

    @staticmethod
    def gate_batch(
        batch: Any, adapters: Sequence[SmolVLAAdapter], inputs: Sequence[dict[str, Any]]
    ) -> list[GatedChunk]:
        """Gate each environment's prediction with its own live state and camera evidence."""
        rows = _values(batch)
        if (
            len(rows) != len(adapters)
            or len(rows) != len(inputs)
            or len({id(a.guard.client) for a in adapters}) != len(rows)
        ):
            raise ValueError("expected one distinct adapter and input context per batch item")
        return [
            adapter.gate_chunk(chunk, **context)
            for adapter, chunk, context in zip(adapters, rows, inputs)
        ]
