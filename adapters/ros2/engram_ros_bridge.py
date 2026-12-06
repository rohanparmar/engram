"""Hardened native ROS 2 bridge for Engram: Image, JointState, tf2 stamping, durable spool & Action gate.

Security guarantees:
- Fail-closed Action-Server pre-dispatch gate requiring fresh camera frame, fresh `tf2`
  transform, AND fresh finite `JointState` matching commanded joint dimensions (#12)
- Exact analytical 3D slab AABB swept-volume protection via `EngramGuardBridge` (#11)
- Owner-only `0600` SQLite WAL `DurableLocalSpool` for offline link outages (#14)
- Clean dependency injection (runs headlessly in unit tests without `rclpy` installed).
"""

from __future__ import annotations

import json
import math
import os
import sqlite3
import stat
import threading
import time
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from engram_ai.client import EngramClient
from engram_ai.crypto import canonical_json
from engram_ai.guard import (
    BoundingBox3D,
    DegradedMode,
    EngramGuardBridge,
    FrameAttestation,
    GateOutcome,
    OOBWitness,
    compute_frame_hash,
)


@dataclass(frozen=True)
class ImageMsg:
    camera_id: str
    frame_id: str
    stamp_ns: int
    data: Any
    encoding: str = "rgb8"
    attestation: FrameAttestation | None = None


@dataclass(frozen=True)
class JointStateMsg:
    stamp_ns: int
    names: tuple[str, ...]
    positions: tuple[float, ...]
    velocities: tuple[float, ...] = ()
    efforts: tuple[float, ...] = ()


@dataclass(frozen=True)
class TransformStampedMsg:
    parent_frame: str
    child_frame: str
    stamp_ns: int
    translation_xyz: tuple[float, float, float]
    rotation_xyzw: tuple[float, float, float, float] = (0.0, 0.0, 0.0, 1.0)


@dataclass(frozen=True)
class ActionGoal:
    goal_id: str
    action_name: str
    entity_id: str | None = None
    zone: str | None = None
    risk: str = "PROTECTED"
    target_positions: tuple[float, ...] | None = None
    target_ee_xyz: tuple[float, float, float] | None = None
    rgb_claims_empty: bool = False
    tactile_contact_force_n: float | None = None
    oob_witness: OOBWitness | None = None
    estop_active: bool | None = None
    manifest_digest: str | None = None


@dataclass(frozen=True)
class ActionGateDecision:
    accepted: bool
    goal_id: str
    verdict: str
    degraded_mode: DegradedMode
    rejection_reason: str | None
    receipt: dict[str, Any] | None
    tf_stamped_ee_xyz: tuple[float, float, float] | None
    latency_ms: float


class Tf2TransformBuffer:
    """Bounded in-memory `tf2` transform buffer with exact staleness verification."""

    def __init__(self, *, max_staleness_ms: int = 500) -> None:
        self.max_staleness_ms = int(max_staleness_ms)
        self._transforms: dict[tuple[str, str], TransformStampedMsg] = {}
        self._lock = threading.RLock()

    def update(self, tf_msg: TransformStampedMsg) -> None:
        if any(not math.isfinite(v) for v in tf_msg.translation_xyz) or any(
            not math.isfinite(v) for v in tf_msg.rotation_xyzw
        ):
            raise ValueError("Non-finite tf2 transform rejected")
        with self._lock:
            self._transforms[(tf_msg.parent_frame, tf_msg.child_frame)] = tf_msg

    def lookup(
        self,
        parent_frame: str,
        child_frame: str,
        *,
        now_ns: int | None = None,
    ) -> TransformStampedMsg | None:
        with self._lock:
            tf = self._transforms.get((parent_frame, child_frame))
        if tf is None:
            return None
        if now_ns is not None:
            age_ms = abs(int(now_ns) - int(tf.stamp_ns)) / 1_000_000.0
            if age_ms > self.max_staleness_ms:
                return None
        return tf


class DurableLocalSpool:
    """Crash-safe owner-only (0600) SQLite WAL spool for ROS 2 observations during link outages."""

    def __init__(self, spool_path: str | Path | None = None) -> None:
        self._path = str(spool_path) if spool_path is not None else ":memory:"
        if self._path != ":memory:":
            p = Path(self._path)
            if p.is_symlink():
                raise PermissionError(f"Refusing symlink spool path: {self._path}")
            if p.exists():
                st = os.stat(p)
                if (st.st_mode & 0o077) != 0:
                    raise PermissionError("Spool database must be owner-only (mode 0600)")
            else:
                p.parent.mkdir(parents=True, exist_ok=True)
                fd = os.open(str(p), os.O_CREAT | os.O_EXCL | os.O_RDWR, 0o600)
                os.close(fd)

        self._lock = threading.RLock()
        self._conn = sqlite3.connect(self._path, check_same_thread=False)
        self._conn.row_factory = sqlite3.Row
        with self._lock:
            if self._path != ":memory:":
                self._conn.execute("PRAGMA journal_mode = WAL;")
            self._conn.execute(
                """
                CREATE TABLE IF NOT EXISTS spool (
                    seq INTEGER PRIMARY KEY AUTOINCREMENT,
                    dedup_key TEXT UNIQUE NOT NULL,
                    payload_json TEXT NOT NULL,
                    created_at_ns INTEGER NOT NULL,
                    flushed INTEGER NOT NULL DEFAULT 0
                )
                """
            )
            self._conn.commit()

    def enqueue(self, dedup_key: str, payload: dict[str, Any]) -> bool:
        with self._lock:
            cur = self._conn.execute(
                """
                INSERT OR IGNORE INTO spool (dedup_key, payload_json, created_at_ns, flushed)
                VALUES (?, ?, ?, 0)
                """,
                (dedup_key, canonical_json(payload), time.time_ns()),
            )
            self._conn.commit()
            return cur.rowcount == 1

    def pending_count(self) -> int:
        with self._lock:
            row = self._conn.execute("SELECT COUNT(*) AS c FROM spool WHERE flushed = 0").fetchone()
            return int(row["c"]) if row else 0

    def flush(self, sink: Callable[[dict[str, Any]], None], *, batch_size: int = 128) -> int:
        flushed = 0
        with self._lock:
            rows = self._conn.execute(
                "SELECT seq, payload_json FROM spool WHERE flushed = 0 ORDER BY seq ASC LIMIT ?",
                (int(batch_size),),
            ).fetchall()
            for r in rows:
                payload = json.loads(str(r["payload_json"]))
                sink(payload)
                self._conn.execute("UPDATE spool SET flushed = 1 WHERE seq = ?", (int(r["seq"]),))
                self._conn.commit()
                flushed += 1
        return flushed

    def close(self) -> None:
        with self._lock:
            self._conn.close()


class EngramRosBridge:
    """ROS 2 intake + tf2 stamping + durable spool + fail-closed Action-Server pre-dispatch gate."""

    def __init__(
        self,
        client: EngramClient,
        guard: EngramGuardBridge,
        *,
        robot_id: str | None = None,
        base_frame: str = "base_link",
        ee_frame: str = "ee_link",
        spool_path: str | Path | None = None,
        tf_max_staleness_ms: int = 500,
        joint_max_staleness_ms: int = 500,
        protected_zones: Mapping[str, BoundingBox3D] | None = None,
        require_tf_for_protected: bool = True,
    ) -> None:
        self.client = client
        self.guard = guard
        self.robot_id = robot_id or client.robot_id
        self.base_frame = base_frame
        self.ee_frame = ee_frame
        self.tf_buffer = Tf2TransformBuffer(max_staleness_ms=tf_max_staleness_ms)
        self.joint_max_staleness_ms = int(joint_max_staleness_ms)
        self.spool = DurableLocalSpool(spool_path=spool_path)
        self.protected_zones: dict[str, BoundingBox3D] = dict(protected_zones or {})
        self.require_tf_for_protected = bool(require_tf_for_protected)

        self._lock = threading.RLock()
        self._latest_images: dict[str, ImageMsg] = {}
        self._prev_images: dict[str, ImageMsg] = {}
        self._latest_joint_state: JointStateMsg | None = None
        self._link_offline: bool = False

    def set_offline(self, offline: bool) -> None:
        with self._lock:
            self._link_offline = bool(offline)

    def on_tf(self, tf_msg: TransformStampedMsg) -> None:
        self.tf_buffer.update(tf_msg)

    def on_joint_state(self, js: JointStateMsg) -> None:
        with self._lock:
            self._latest_joint_state = js

    def on_image(
        self,
        img: ImageMsg,
        *,
        entity_id: str | None = None,
        predicate: str = "ProtectedObject",
        observed_value: Any = None,
        zone: str | None = None,
    ) -> dict[str, Any]:
        with self._lock:
            if img.camera_id in self._latest_images:
                self._prev_images[img.camera_id] = self._latest_images[img.camera_id]
            self._latest_images[img.camera_id] = img
            offline = self._link_offline

        tf = self.tf_buffer.lookup(self.base_frame, self.ee_frame, now_ns=img.stamp_ns)
        meta: dict[str, Any] = {
            "ros_frame_id": img.frame_id,
            "camera_id": img.camera_id,
            "encoding": img.encoding,
            "tf_pose_xyz": list(tf.translation_xyz) if tf else None,
        }
        fhash = compute_frame_hash(img.data)
        record = {
            "entity_id": entity_id or f"camera:{img.camera_id}",
            "predicate": predicate,
            "value": observed_value if observed_value is not None else {"frame_id": img.frame_id},
            "robot_id": self.robot_id,
            "world_time_ns": int(img.stamp_ns),
            "evidence_hash": fhash,
            "zone": zone,
            "metadata": meta,
        }
        dedup_key = f"{self.robot_id}:{img.camera_id}:{img.stamp_ns}:{record['entity_id']}:{predicate}"

        if offline:
            queued = self.spool.enqueue(dedup_key, record)
            return {"status": "SPOOLED", "queued": queued, "pending": self.spool.pending_count()}

        ev = self.client.observe(
            record["entity_id"],
            record["predicate"],
            record["value"],
            robot_id=self.robot_id,
            world_time_ns=record["world_time_ns"],
            evidence_hash=fhash,
            zone=zone,
            metadata=meta,
        )
        return {"status": "COMMITTED", "event": ev}

    def flush_spool(self) -> int:
        def _deliver(rec: dict[str, Any]) -> None:
            self.client.observe(
                str(rec["entity_id"]),
                str(rec["predicate"]),
                rec["value"],
                robot_id=str(rec["robot_id"]),
                world_time_ns=int(rec["world_time_ns"]),
                evidence_hash=rec.get("evidence_hash"),
                zone=rec.get("zone"),
                metadata=rec.get("metadata"),
            )

        return self.spool.flush(_deliver)

    def gate_action_goal(
        self,
        goal: ActionGoal,
        *,
        camera_id: str | None = None,
        now_ns: int | None = None,
    ) -> ActionGateDecision:
        """Fail-closed ROS 2 Action-Server gate requiring fresh image, tf2 & matching JointState (#12)."""
        t0 = time.perf_counter_ns()
        ref_now_ns = int(now_ns if now_ns is not None else time.time_ns())
        ref_now_ms = ref_now_ns // 1_000_000
        cam = camera_id or self.guard.camera_id

        with self._lock:
            img = self._latest_images.get(cam)
            prev_img = self._prev_images.get(cam)
            js = self._latest_joint_state

        if img is None:
            return ActionGateDecision(
                accepted=False,
                goal_id=goal.goal_id,
                verdict="HOLD",
                degraded_mode=DegradedMode.ABSTAIN_PROTECTED,
                rejection_reason="ROS2_NO_CAMERA_FRAME_AVAILABLE",
                receipt=None,
                tf_stamped_ee_xyz=None,
                latency_ms=(time.perf_counter_ns() - t0) / 1_000_000.0,
            )

        tf = self.tf_buffer.lookup(self.base_frame, self.ee_frame, now_ns=ref_now_ns)
        if tf is None and self.require_tf_for_protected and goal.risk.upper() in ("PROTECTED", "HAZARDOUS"):
            return ActionGateDecision(
                accepted=False,
                goal_id=goal.goal_id,
                verdict="HOLD",
                degraded_mode=DegradedMode.ABSTAIN_PROTECTED,
                rejection_reason="ROS2_STALE_OR_MISSING_TF2_TRANSFORM",
                receipt=None,
                tf_stamped_ee_xyz=None,
                latency_ms=(time.perf_counter_ns() - t0) / 1_000_000.0,
            )

        # #12: Require fresh, finite joint feedback matching commanded joint dimensions!
        if goal.target_positions is not None and len(goal.target_positions) > 0:
            if js is None:
                return ActionGateDecision(
                    accepted=False,
                    goal_id=goal.goal_id,
                    verdict="HOLD",
                    degraded_mode=DegradedMode.ABSTAIN_PROTECTED,
                    rejection_reason="ROS2_JOINT_STATE_MISSING",
                    receipt=None,
                    tf_stamped_ee_xyz=tf.translation_xyz if tf else None,
                    latency_ms=(time.perf_counter_ns() - t0) / 1_000_000.0,
                )
            if any(not math.isfinite(float(v)) for v in js.positions) or any(
                not math.isfinite(float(v)) for v in goal.target_positions
            ):
                return ActionGateDecision(
                    accepted=False,
                    goal_id=goal.goal_id,
                    verdict="DENY",
                    degraded_mode=DegradedMode.FAIL_CLOSED,
                    rejection_reason="ROS2_NON_FINITE_JOINT_STATE",
                    receipt=None,
                    tf_stamped_ee_xyz=tf.translation_xyz if tf else None,
                    latency_ms=(time.perf_counter_ns() - t0) / 1_000_000.0,
                )
            if len(js.positions) != len(goal.target_positions):
                return ActionGateDecision(
                    accepted=False,
                    goal_id=goal.goal_id,
                    verdict="HOLD",
                    degraded_mode=DegradedMode.ABSTAIN_PROTECTED,
                    rejection_reason="ROS2_JOINT_DIMENSION_MISMATCH",
                    receipt=None,
                    tf_stamped_ee_xyz=tf.translation_xyz if tf else None,
                    latency_ms=(time.perf_counter_ns() - t0) / 1_000_000.0,
                )
            js_age_ms = abs(ref_now_ns - int(js.stamp_ns)) / 1_000_000.0
            if js_age_ms > self.joint_max_staleness_ms:
                return ActionGateDecision(
                    accepted=False,
                    goal_id=goal.goal_id,
                    verdict="HOLD",
                    degraded_mode=DegradedMode.ABSTAIN_PROTECTED,
                    rejection_reason="ROS2_STALE_JOINT_STATE",
                    receipt=None,
                    tf_stamped_ee_xyz=tf.translation_xyz if tf else None,
                    latency_ms=(time.perf_counter_ns() - t0) / 1_000_000.0,
                )

        ee_xyz = tf.translation_xyz if tf is not None else None
        outcome: GateOutcome = self.guard.evaluate_frame_and_gate(
            goal.action_name,
            img.data,
            target_entity=goal.entity_id,
            zone=goal.zone,
            risk_class=goal.risk,
            robot_id=self.robot_id,
            prev_frame=prev_img.data if prev_img is not None else None,
            joint_positions=js.positions if js is not None else None,
            joint_state_timestamp_ms=(js.stamp_ns // 1_000_000) if js is not None else None,
            target_setpoint=goal.target_positions,
            ee_pose_xyz=ee_xyz,
            target_ee_xyz=goal.target_ee_xyz,
            protected_zones=self.protected_zones,
            tactile_contact_force_n=goal.tactile_contact_force_n,
            rgb_claims_empty=goal.rgb_claims_empty,
            frame_timestamp_ms=img.stamp_ns // 1_000_000,
            now_ms=ref_now_ms,
            attestation=img.attestation,
            oob_witness=goal.oob_witness,
            estop_active=goal.estop_active,
            manifest_digest=goal.manifest_digest,
            world_time_ns=ref_now_ns,
        )

        reasons = outcome.receipt.get("reasons") or []
        rej = None if outcome.allow else (str(reasons[0]) if reasons else outcome.verdict)
        return ActionGateDecision(
            accepted=outcome.allow,
            goal_id=goal.goal_id,
            verdict=outcome.verdict,
            degraded_mode=outcome.degraded_mode,
            rejection_reason=rej,
            receipt=outcome.receipt,
            tf_stamped_ee_xyz=ee_xyz,
            latency_ms=(time.perf_counter_ns() - t0) / 1_000_000.0,
        )

    def attach_rclpy_node(
        self,
        node: Any,
        *,
        image_topic: str = "/camera/overhead/image_raw",
        joint_state_topic: str = "/joint_states",
        tf_topic: str = "/tf",
    ) -> dict[str, Any]:
        from sensor_msgs.msg import Image as RosImage  # type: ignore[import-not-found]
        from sensor_msgs.msg import JointState as RosJointState  # type: ignore[import-not-found]
        from tf2_msgs.msg import TFMessage as RosTFMessage  # type: ignore[import-not-found]

        def _stamp_to_ns(stamp: Any) -> int:
            return int(stamp.sec) * 1_000_000_000 + int(stamp.nanosec)

        def _cb_img(msg: Any) -> None:
            import numpy as np  # type: ignore[import-not-found]

            arr = np.frombuffer(msg.data, dtype=np.uint8)
            channels = 3 if msg.encoding in ("rgb8", "bgr8") else 1
            reshaped = arr.reshape((msg.height, msg.width, channels))
            self.on_image(
                ImageMsg(
                    camera_id=self.guard.camera_id,
                    frame_id=str(msg.header.frame_id),
                    stamp_ns=_stamp_to_ns(msg.header.stamp),
                    data=reshaped,
                    encoding=str(msg.encoding),
                )
            )

        def _cb_js(msg: Any) -> None:
            self.on_joint_state(
                JointStateMsg(
                    stamp_ns=_stamp_to_ns(msg.header.stamp),
                    names=tuple(msg.name),
                    positions=tuple(msg.position),
                    velocities=tuple(msg.velocity),
                    efforts=tuple(msg.effort),
                )
            )

        def _cb_tf(msg: Any) -> None:
            for t in msg.transforms:
                tr = t.transform.translation
                rot = t.transform.rotation
                self.on_tf(
                    TransformStampedMsg(
                        parent_frame=str(t.header.frame_id),
                        child_frame=str(t.child_frame_id),
                        stamp_ns=_stamp_to_ns(t.header.stamp),
                        translation_xyz=(float(tr.x), float(tr.y), float(tr.z)),
                        rotation_xyzw=(float(rot.x), float(rot.y), float(rot.z), float(rot.w)),
                    )
                )

        return {
            "image_sub": node.create_subscription(RosImage, image_topic, _cb_img, 10),
            "joint_state_sub": node.create_subscription(RosJointState, joint_state_topic, _cb_js, 10),
            "tf_sub": node.create_subscription(RosTFMessage, tf_topic, _cb_tf, 10),
        }

    def close(self) -> None:
        self.spool.close()
