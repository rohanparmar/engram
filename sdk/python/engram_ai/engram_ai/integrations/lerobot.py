"""LeRobot / VLA memory-conditioning wrapper and curated LeRobot v3 episode exporter.

Security guarantee (#10): when a guard is configured and `frame is None`, NEVER bypass the
guard to raw `client.authorize(...)` — fail closed immediately with `HOLD` and `action=None`.
"""

from __future__ import annotations

import json
import time
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from ..client import EngramClient
from ..crypto import blake3_hex, canonical_json, hash_canonical
from ..guard import EngramGuardBridge, GateOutcome

try:
    import pyarrow as _pa  # type: ignore[import-not-found]
    import pyarrow.parquet as _pq  # type: ignore[import-not-found]
except Exception:  # pragma: no cover - optional export dependency
    _pa = None
    _pq = None


@dataclass
class CuratedEpisodeStep:
    episode_index: int
    frame_index: int
    timestamp_s: float
    task: str
    observation_state: list[float]
    commanded_action: list[float]
    executed_action: list[float] | None
    memory_snapshot_hash: str
    memory_prompt: str
    decision_id: str | None = None
    verdict: str | None = None
    allow: bool = True
    degraded_mode: str = "NORMAL"
    receipt_hash: str | None = None
    extra: dict[str, Any] = field(default_factory=dict)

    def to_tabular_row(self) -> dict[str, Any]:
        return {
            "episode_index": int(self.episode_index),
            "frame_index": int(self.frame_index),
            "timestamp": float(self.timestamp_s),
            "task": self.task,
            "observation.state": list(self.observation_state),
            "action.commanded": list(self.commanded_action),
            "action": list(self.executed_action) if self.executed_action is not None else [],
            "engram.memory_snapshot_hash": self.memory_snapshot_hash,
            "engram.memory_prompt": self.memory_prompt,
            "engram.decision_id": self.decision_id or "",
            "engram.verdict": self.verdict or "UNCHECKED",
            "engram.allow": bool(self.allow),
            "engram.degraded_mode": self.degraded_mode,
            "engram.receipt_hash": self.receipt_hash or "",
        }


class LeRobotMemoryWrapper:
    """Conditions LeRobot / VLA observations with compiled Engram memory and gates actions fail-closed."""

    def __init__(
        self,
        client: EngramClient,
        *,
        task: str,
        entities: Sequence[str],
        token_budget: int = 512,
        guard: EngramGuardBridge | None = None,
        episode_index: int = 0,
        fps: float = 10.0,
    ) -> None:
        self.client = client
        self.task = task
        self.entities = list(entities)
        self.token_budget = int(token_budget)
        self.guard = guard
        self.episode_index = int(episode_index)
        self.fps = float(fps)
        self._frame_index = 0
        self._steps: list[CuratedEpisodeStep] = []

    @property
    def steps(self) -> list[CuratedEpisodeStep]:
        return list(self._steps)

    def condition_observation(
        self,
        observation: Mapping[str, Any],
        *,
        world_at: int | None = None,
        recorded_as_of: int | None = None,
    ) -> dict[str, Any]:
        compiled = self.client.compile_memory(
            self.task,
            self.entities,
            budget=self.token_budget,
            world_at=world_at,
            recorded_as_of=recorded_as_of,
        )
        conditioned = dict(observation)
        conditioned["task"] = self.task
        conditioned["engram.memory_prompt"] = compiled["planner_text"]
        conditioned["engram.memory_structured"] = compiled["structured"]
        conditioned["engram.memory_omissions"] = compiled["omissions"]
        conditioned["engram.snapshot_hash"] = compiled["snapshot_hash"]
        conditioned["engram.token_estimate"] = compiled["token_estimate"]
        return conditioned

    def step_policy(
        self,
        observation: Mapping[str, Any],
        policy_fn: Callable[[dict[str, Any]], Sequence[float]],
        *,
        action_name: str = "lerobot_step",
        frame: Any = None,
        entity_id: str | None = None,
        zone: str | None = None,
        risk: str = "PROTECTED",
        estop_active: bool | None = None,
        manifest_digest: str | None = None,
        frame_timestamp_ms: int | None = None,
        joint_state_timestamp_ms: int | None = None,
        world_time_ns: int | None = None,
    ) -> tuple[tuple[float, ...] | None, GateOutcome | None, dict[str, Any]]:
        """Condition observation -> invoke policy -> gate fail-closed -> record curated step."""
        cond_obs = self.condition_observation(observation, world_at=world_time_ns)
        raw_action = [float(x) for x in policy_fn(cond_obs)]
        obs_state = [float(x) for x in observation.get("observation.state", [])]

        outcome: GateOutcome | None = None
        safe_action: tuple[float, ...] | None = None
        decision_id: str | None = None
        verdict: str = "HOLD"
        allow = False
        degraded = "NORMAL"
        receipt_hash: str | None = None
        extra: dict[str, Any] = {}

        if self.guard is not None:
            # #10: NEVER bypass a configured guard when its required camera frame is missing!
            if frame is None:
                verdict = "HOLD"
                allow = False
                degraded = "ABSTAIN_PROTECTED"
                safe_action = None
                extra["reason"] = "GUARD_FRAME_MISSING"
            else:
                outcome = self.guard.evaluate_frame_and_gate(
                    action_name,
                    frame,
                    target_entity=entity_id or (self.entities[0] if self.entities else None),
                    zone=zone,
                    risk_class=risk,
                    joint_positions=obs_state if obs_state else None,
                    joint_state_timestamp_ms=joint_state_timestamp_ms,
                    frame_timestamp_ms=frame_timestamp_ms,
                    target_setpoint=raw_action,
                    estop_active=estop_active,
                    manifest_digest=manifest_digest,
                    world_time_ns=world_time_ns,
                )
                allow = outcome.allow
                verdict = outcome.verdict
                degraded = outcome.degraded_mode.value
                safe_action = (
                    tuple(float(x) for x in outcome.safe_setpoint)
                    if outcome.safe_setpoint is not None
                    else None
                )
                decision_id = str(outcome.receipt.get("decision_id", ""))
                receipt_hash = str(
                    outcome.receipt.get("payload_digest") or outcome.receipt.get("blake3_hash") or ""
                )
        else:
            frozen_action = tuple(raw_action)
            cmd_bytes = canonical_json(list(frozen_action)).encode("utf-8")
            cmd_hex = cmd_bytes.hex()
            expected_action_digest = blake3_hex(cmd_bytes)
            receipt = self.client.authorize(
                action_name,
                target_entity=entity_id or (self.entities[0] if self.entities else None),
                zone=zone,
                risk_class=risk,
                estop_active=estop_active,
                manifest_digest=manifest_digest,
                action_bytes_hex=cmd_hex,
                world_time_ns=world_time_ns,
            )
            sig_valid = self.client.verify(receipt)
            digest_matches = receipt.get("action_digest") == expected_action_digest
            lease_exp = receipt.get("lease_expires_ns")
            lease_valid = isinstance(lease_exp, int) and lease_exp > time.time_ns()
            allow = bool(
                receipt.get("allow") is True
                and receipt.get("verdict") == "ALLOW"
                and sig_valid
                and digest_matches
                and lease_valid
            )
            verdict = (
                str(receipt.get("verdict", "HOLD"))
                if allow or not receipt.get("allow")
                else "HOLD"
            )
            degraded = str(receipt.get("degraded_mode", "NORMAL"))
            safe_action = frozen_action if allow else None
            decision_id = str(receipt.get("decision_id", ""))
            receipt_hash = str(
                receipt.get("payload_digest") or receipt.get("blake3_hash") or ""
            )

        step = CuratedEpisodeStep(
            episode_index=self.episode_index,
            frame_index=self._frame_index,
            timestamp_s=round(self._frame_index / max(self.fps, 1e-6), 6),
            task=self.task,
            observation_state=obs_state,
            commanded_action=raw_action,
            executed_action=list(safe_action) if safe_action is not None else None,
            memory_snapshot_hash=str(cond_obs["engram.snapshot_hash"]),
            memory_prompt=str(cond_obs["engram.memory_prompt"]),
            decision_id=decision_id,
            verdict=verdict,
            allow=allow,
            degraded_mode=degraded,
            receipt_hash=receipt_hash,
            extra=extra,
        )
        self._steps.append(step)
        self._frame_index += 1
        return safe_action, outcome, cond_obs


def export_curated_episode(
    steps: Sequence[CuratedEpisodeStep],
    output_dir: str | Path,
    *,
    dataset_name: str = "engram-curated-lerobot-v3",
    fps: float = 10.0,
    robot_type: str = "i2rt_yam",
    write_parquet: bool = True,
) -> dict[str, Any]:
    root = Path(output_dir)
    meta_dir = root / "meta"
    data_dir = root / "data" / "chunk-000"
    meta_dir.mkdir(parents=True, exist_ok=True)
    data_dir.mkdir(parents=True, exist_ok=True)

    rows = [s.to_tabular_row() for s in steps]
    jsonl_path = data_dir / "episode_000000.jsonl"
    jsonl_path.write_text(
        "\n".join(canonical_json(r) for r in rows) + ("\n" if rows else ""),
        encoding="utf-8",
    )

    parquet_path: Path | None = None
    if write_parquet and _pa is not None and _pq is not None and rows:
        parquet_path = data_dir / "episode_000000.parquet"
        table = _pa.Table.from_pylist(rows)
        _pq.write_table(table, str(parquet_path))

    allowed_count = sum(1 for s in steps if s.allow)
    held_count = len(steps) - allowed_count
    manifest = {
        "codebase_version": "v3.0",
        "dataset_name": dataset_name,
        "robot_type": robot_type,
        "fps": fps,
        "total_episodes": 1 if steps else 0,
        "total_frames": len(steps),
        "allowed_frames": allowed_count,
        "held_or_denied_frames": held_count,
        "exported_at_ns": time.time_ns(),
        "schema_columns": list(rows[0].keys()) if rows else [],
        "jsonl_path": str(jsonl_path.relative_to(root)),
        "parquet_path": str(parquet_path.relative_to(root)) if parquet_path else None,
        "content_hash": hash_canonical(rows),
    }
    info_path = meta_dir / "info.json"
    info_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return manifest
