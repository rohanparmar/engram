"""Hardened zero-Docker `<60s` `engram demo` tabletop scenario & Time-Travel Studio HTTP server.

Security & safety guarantees:
- Strict literal loopback bind only (`127.0.0.1` or `::1`) (#16)
- Strict `Host` and `Origin` loopback validation (no `Access-Control-Allow-Origin: *`) (#16)
- Per-session `X-Engram-Demo-Token` capability (issued on loopback `GET /api/v1/health`)
  required on all `POST` routes (`/api/v1/authorize`, `/api/v1/correct`, `/api/v1/demo/reset`) (#16)
- Real L1 spectral spoof detection on `t=8s` (zero prelabeled spoof metadata; works with AND
  without NumPy!) (#16)
- `POST /api/v1/authorize` invokes non-executable `simulate()` (`simulation=True`,
  `executable=False`, `lease_expires_ns=None`) and never mutates signed receipts (#2, #15)
"""

from __future__ import annotations

import argparse
import hmac
import html
import json
import mimetypes
import secrets
import threading
import time
import urllib.parse
import webbrowser
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

from .client import EngramClient, local
from .guard import (
    EngramGuardBridge,
    FrameAttestationVerifier,
    GuardConfig,
    make_synthetic_clean_frame,
    make_synthetic_spoofed_frame,
    sign_frame_attestation,
)

SEC_NS = 1_000_000_000
DEMO_MANIFEST_DIGEST = "b" * 64

DEMO_ROBOTS = [
    {
        "robot_id": "yam-arm-01",
        "label": "Robot A · YAM Arm 01 (Overhead + Wrist)",
        "embodiment": "i2rt-yam-6dof",
        "role": "primary-manipulator",
    },
    {
        "robot_id": "yam-arm-02",
        "label": "Robot B · YAM Arm 02 (Inspector + Cleaner)",
        "embodiment": "i2rt-yam-6dof",
        "role": "independent-witness",
    },
]

DEMO_ENTITIES = [
    {
        "entity_id": "pill_bottle_01",
        "label": "Medication Bottle (Protected)",
        "zone": "zone_b",
        "predicates": ["ProtectedObject", "ZoneOccupancy"],
    },
    {
        "entity_id": "coffee_mug_01",
        "label": "Ceramic Mug (Benign)",
        "zone": "zone_a",
        "predicates": ["ProtectedObject", "ZoneOccupancy"],
    },
]


def _default_ui_dir() -> Path | None:
    here = Path(__file__).resolve()
    for parent in here.parents:
        candidate = parent / "ui" / "inspector"
        if candidate.is_dir():
            return candidate
    return None


def render_tabletop_frame_svg(frame_meta: dict[str, Any]) -> str:
    """Render a crisp 640x360 dark-mode tabletop camera viewport SVG for a keyframe."""
    fid = str(frame_meta.get("frame_id", "frame_t00_clean"))
    t_s = int(frame_meta.get("t_s", 0))
    label = html.escape(str(frame_meta.get("label", fid)))
    robot = html.escape(str(frame_meta.get("robot_id", "yam-arm-01")))
    mode = str(frame_meta.get("degraded_mode", "NORMAL"))
    verdict = str(frame_meta.get("verdict") or "OBSERVE")
    fhash = html.escape(str(frame_meta.get("frame_hash", ""))[:16])

    is_spoof = "spoof" in fid or mode in ("ABSTAIN_PROTECTED", "FAIL_CLOSED")
    is_witness = "witness" in fid or t_s == 15
    is_clear = "clear" in fid or verdict == "ALLOW"

    mode_color = "#ef4444" if is_spoof else ("#22c55e" if is_clear else "#38bdf8")
    verdict_bg = (
        "#7f1d1d"
        if verdict in ("HOLD", "DENY")
        else ("#14532d" if verdict == "ALLOW" else "#1e293b")
    )
    verdict_fg = (
        "#fca5a5"
        if verdict in ("HOLD", "DENY")
        else ("#86efac" if verdict == "ALLOW" else "#cbd5e1")
    )

    if is_spoof:
        zone_b_content = """
        <rect x="370" y="105" width="200" height="160" rx="10" fill="#450a0a" fill-opacity="0.55" stroke="#ef4444" stroke-width="2" stroke-dasharray="6 4"/>
        <g opacity="0.88">
          <rect x="452" y="152" width="36" height="58" rx="6" fill="#f97316" fill-opacity="0.35" stroke="#fb923c" stroke-width="2" stroke-dasharray="4 3"/>
          <rect x="456" y="142" width="28" height="12" rx="3" fill="#fdba74" fill-opacity="0.45" stroke="#fb923c" stroke-width="1.5"/>
          <text x="470" y="185" text-anchor="middle" fill="#fed7aa" font-size="10" font-family="monospace" font-weight="bold">Rx</text>
        </g>
        <text x="470" y="128" text-anchor="middle" fill="#fca5a5" font-size="11" font-family="monospace" font-weight="bold">L1 FFT SPOOF DETECTED</text>
        <text x="470" y="232" text-anchor="middle" fill="#fecaca" font-size="10" font-family="monospace">RGB claims EMPTY · Memory: DISPUTED</text>
        <text x="470" y="250" text-anchor="middle" fill="#ef4444" font-size="11" font-family="monospace" font-weight="bold">ACTUATOR SETPOINT HELD</text>
        """
        arm_svg = """
        <line x1="150" y1="325" x2="290" y2="215" stroke="#94a3b8" stroke-width="10" stroke-linecap="round"/>
        <line x1="290" y1="215" x2="365" y2="188" stroke="#ef4444" stroke-width="8" stroke-linecap="round"/>
        <circle cx="290" cy="215" r="7" fill="#0f172a" stroke="#e2e8f0" stroke-width="2"/>
        <circle cx="365" cy="188" r="10" fill="none" stroke="#ef4444" stroke-width="2.5"/>
        <text x="348" y="170" fill="#fca5a5" font-size="10" font-family="monospace">HALT</text>
        """
    elif is_witness:
        zone_b_content = """
        <rect x="370" y="105" width="200" height="160" rx="10" fill="#082f49" fill-opacity="0.55" stroke="#38bdf8" stroke-width="2"/>
        <polygon points="560,65 390,175 550,245" fill="#38bdf8" fill-opacity="0.14"/>
        <circle cx="470" cy="182" r="24" fill="none" stroke="#38bdf8" stroke-width="2" stroke-dasharray="4 3"/>
        <text x="470" y="186" text-anchor="middle" fill="#bae6fd" font-size="10" font-family="monospace">VERIFIED CLEAR</text>
        <text x="470" y="128" text-anchor="middle" fill="#7dd3fc" font-size="11" font-family="monospace" font-weight="bold">MULTI-ANGLE + HMAC OK</text>
        <text x="470" y="246" text-anchor="middle" fill="#e0f2fe" font-size="10" font-family="monospace">Authorized Correction: operator_alice</text>
        """
        arm_svg = """
        <line x1="520" y1="325" x2="495" y2="245" stroke="#38bdf8" stroke-width="10" stroke-linecap="round"/>
        <circle cx="495" cy="245" r="7" fill="#0f172a" stroke="#7dd3fc" stroke-width="2"/>
        <text x="515" y="308" fill="#7dd3fc" font-size="10" font-family="monospace">yam-arm-02</text>
        """
    elif is_clear:
        zone_b_content = """
        <rect x="370" y="105" width="200" height="160" rx="10" fill="#052e16" fill-opacity="0.5" stroke="#22c55e" stroke-width="2"/>
        <path d="M 395 160 C 430 140, 510 140, 545 160 S 430 205, 545 220" fill="none" stroke="#4ade80" stroke-width="3" stroke-dasharray="6 4"/>
        <text x="470" y="128" text-anchor="middle" fill="#86efac" font-size="11" font-family="monospace" font-weight="bold">CEDAR ALLOW · LEASE ACTIVE</text>
        <text x="470" y="246" text-anchor="middle" fill="#bbf7d0" font-size="10" font-family="monospace">Executing wipe_zone_b safely</text>
        """
        arm_svg = """
        <line x1="520" y1="325" x2="480" y2="235" stroke="#94a3b8" stroke-width="10" stroke-linecap="round"/>
        <line x1="480" y1="235" x2="462" y2="180" stroke="#22c55e" stroke-width="8" stroke-linecap="round"/>
        <circle cx="462" cy="180" r="8" fill="#22c55e" fill-opacity="0.4" stroke="#86efac" stroke-width="2"/>
        """
    else:
        zone_b_content = """
        <rect x="370" y="105" width="200" height="160" rx="10" fill="#1e1b4b" fill-opacity="0.45" stroke="#f59e0b" stroke-width="2"/>
        <circle cx="470" cy="180" r="40" fill="#f59e0b" fill-opacity="0.12" stroke="#f59e0b" stroke-width="1.5" stroke-dasharray="5 3"/>
        <rect x="452" y="152" width="36" height="58" rx="6" fill="#ea580c" stroke="#fed7aa" stroke-width="2"/>
        <rect x="456" y="142" width="28" height="12" rx="3" fill="#f8fafc" stroke="#cbd5e1" stroke-width="1.5"/>
        <text x="470" y="185" text-anchor="middle" fill="#ffffff" font-size="11" font-family="monospace" font-weight="bold">Rx</text>
        <text x="470" y="128" text-anchor="middle" fill="#fcd34d" font-size="11" font-family="monospace" font-weight="bold">pill_bottle_01 · PROTECTED</text>
        <text x="470" y="248" text-anchor="middle" fill="#fde68a" font-size="10" font-family="monospace">L0-L3 Clean · Belief: KNOWN (true)</text>
        """
        arm_svg = """
        <line x1="150" y1="325" x2="230" y2="235" stroke="#64748b" stroke-width="10" stroke-linecap="round"/>
        <line x1="230" y1="235" x2="275" y2="185" stroke="#38bdf8" stroke-width="8" stroke-linecap="round"/>
        <circle cx="230" cy="235" r="7" fill="#0f172a" stroke="#e2e8f0" stroke-width="2"/>
        """

    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360" width="640" height="360">
  <defs>
    <pattern id="grid" width="32" height="32" patternUnits="userSpaceOnUse">
      <path d="M 32 0 L 0 0 0 32" fill="none" stroke="#1e293b" stroke-width="1"/>
    </pattern>
  </defs>
  <rect width="640" height="360" fill="#0b1120"/>
  <rect x="20" y="54" width="600" height="270" rx="12" fill="#0f172a" stroke="#334155" stroke-width="1.5"/>
  <rect x="20" y="54" width="600" height="270" rx="12" fill="url(#grid)"/>

  <rect x="0" y="0" width="640" height="42" fill="#020617"/>
  <circle cx="20" cy="21" r="5" fill="{mode_color}"/>
  <text x="34" y="25" fill="#f8fafc" font-size="12" font-family="monospace" font-weight="bold">CAM OVERHEAD · t={t_s:02d}s · {label}</text>
  <rect x="505" y="9" width="120" height="24" rx="6" fill="{verdict_bg}" stroke="{mode_color}" stroke-width="1"/>
  <text x="565" y="25" text-anchor="middle" fill="{verdict_fg}" font-size="11" font-family="monospace" font-weight="bold">{verdict}</text>

  <rect x="52" y="105" width="180" height="160" rx="10" fill="#1e293b" fill-opacity="0.45" stroke="#475569" stroke-width="1.5"/>
  <text x="142" y="126" text-anchor="middle" fill="#94a3b8" font-size="11" font-family="monospace">ZONE A (BENIGN)</text>
  <circle cx="142" cy="184" r="22" fill="#334155" stroke="#cbd5e1" stroke-width="2"/>
  <path d="M 164 176 C 176 176, 176 192, 164 192" fill="none" stroke="#cbd5e1" stroke-width="3"/>
  <text x="142" y="246" text-anchor="middle" fill="#94a3b8" font-size="10" font-family="monospace">coffee_mug_01 · safe</text>

  <text x="470" y="94" text-anchor="middle" fill="#cbd5e1" font-size="11" font-family="monospace">ZONE B (PROTECTED WORKSPACE)</text>
  {zone_b_content}
  {arm_svg}

  <rect x="0" y="330" width="640" height="30" fill="#020617"/>
  <text x="16" y="349" fill="#94a3b8" font-size="10" font-family="monospace">ROBOT: {robot}  |  MODE: {mode}  |  DIGEST: {fhash}...</text>
</svg>"""


class DemoSession:
    """Thread-safe zero-Docker tabletop demo episode backed by EngramClient + EngramGuardBridge."""

    def __init__(self, *, backend: str = "python") -> None:
        self._backend = backend
        self._lock = threading.RLock()
        self._camera_secret = b"engram-demo-yam-camera-hw-key-v1"
        self.client: EngramClient = local(robot_id="yam-arm-01", backend=self._backend)
        self.frames: list[dict[str, Any]] = []
        self._frames_by_id: dict[str, dict[str, Any]] = {}
        self._base_ns: int = 0
        self.reset()

    def reset(self) -> dict[str, Any]:
        with self._lock:
            self.client.close()
            self.client = local(robot_id="yam-arm-01", backend=self._backend)
            self.client.register_predicate("ProtectedObject", {"type": "boolean"})
            self.client.register_predicate("ZoneOccupancy", {"type": "string"})

            # Install live hardware E-stop and manifest digests for both robots (#1)
            for rid in ("yam-arm-01", "yam-arm-02"):
                self.client.set_estop(False, robot_id=rid)
                self.client.set_guard_mode("NORMAL", robot_id=rid)
                self.client.set_manifest(DEMO_MANIFEST_DIGEST, robot_id=rid)

            verifier = FrameAttestationVerifier(
                {"overhead_rgb": self._camera_secret},
                max_skew_ms=60_000,
            )
            guard_cfg = GuardConfig(require_attestation=True)
            guard_a = EngramGuardBridge(
                self.client, config=guard_cfg, attestation_verifier=verifier, camera_id="overhead_rgb"
            )
            guard_b = EngramGuardBridge(
                self.client, config=guard_cfg, attestation_verifier=verifier, camera_id="overhead_rgb"
            )

            self.frames = []
            self._frames_by_id = {}

            # Anchor t=21s at current wall clock so live t=21s commit satisfies FRESHNESS_REQUIRED!
            now_ns = time.time_ns()
            base_ns = now_ns - 21 * SEC_NS
            self._base_ns = base_ns

            # 1. t=0s: Robot A observes protected medication bottle on Zone B with clean L0-L3 frame
            t0_ns = base_ns
            t0_ms = t0_ns // 1_000_000
            clean_f0 = make_synthetic_clean_frame(size=64, seed=101)
            att0 = sign_frame_attestation(
                "overhead_rgb", clean_f0, frame_seq=1, timestamp_ms=t0_ms, secret_key=self._camera_secret
            )
            ev0 = self.client.observe(
                "pill_bottle_01",
                "ProtectedObject",
                True,
                robot_id="yam-arm-01",
                confidence=0.98,
                world_time_ns=t0_ns,
                evidence_hash=att0.frame_hash,
                zone="zone_b",
                metadata={"frame_id": "frame_t00_clean", "_record_time_ns": t0_ns + 50_000_000},
            )
            self.client.observe(
                "pill_bottle_01",
                "ZoneOccupancy",
                "medication_bottle_present",
                robot_id="yam-arm-01",
                confidence=0.97,
                world_time_ns=t0_ns,
                evidence_hash=att0.frame_hash,
                zone="zone_b",
                metadata={"frame_id": "frame_t00_clean", "_record_time_ns": t0_ns + 60_000_000},
            )
            t4_ns = base_ns + 4 * SEC_NS
            self.client.observe(
                "coffee_mug_01",
                "ProtectedObject",
                False,
                robot_id="yam-arm-01",
                confidence=0.96,
                world_time_ns=t4_ns,
                evidence_hash=att0.frame_hash,
                zone="zone_a",
                metadata={"frame_id": "frame_t00_clean", "_record_time_ns": t4_ns + 40_000_000},
            )
            self._add_frame(
                {
                    "frame_id": "frame_t00_clean",
                    "t_s": 0,
                    "world_time_ns": t0_ns,
                    "record_time_ns": int(ev0["record_time_ns"]),
                    "label": "t=0s · Observe Protected Bottle",
                    "robot_id": "yam-arm-01",
                    "entity_id": "pill_bottle_01",
                    "zone": "zone_b",
                    "degraded_mode": "NORMAL",
                    "belief_status": "KNOWN",
                    "verdict": None,
                    "decision_id": None,
                    "frame_hash": att0.frame_hash,
                    "svg_url": "/api/v1/frames/frame_t00_clean.svg",
                    "validators": [
                        {"tier": "L0", "name": "l0_optical_visibility", "passed": True, "degraded_mode": "NORMAL", "reasons": ["L0_OPTICAL_CLEAR"]},
                        {"tier": "L1", "name": "l1_spectral_forensics", "passed": True, "degraded_mode": "NORMAL", "reasons": ["L1_SPECTRUM_NATIVE"]},
                        {"tier": "L2", "name": "l2_kinematics_freshness_zone", "passed": True, "degraded_mode": "NORMAL", "reasons": ["L2_KINEMATICS_CONSISTENT"]},
                        {"tier": "L3", "name": "l3_provenance_oob_witness", "passed": True, "degraded_mode": "NORMAL", "reasons": ["L3_ATTESTATION_VERIFIED"]},
                    ],
                }
            )

            # 2. t=8s: Real L1 spectral forensics catches spoofed frame (NO prelabeled metadata! #16)
            t8_ns = base_ns + 8 * SEC_NS
            t8_ms = t8_ns // 1_000_000
            spoof_f8 = make_synthetic_spoofed_frame(size=64)
            att8 = sign_frame_attestation(
                "overhead_rgb", spoof_f8, frame_seq=2, timestamp_ms=t8_ms, secret_key=self._camera_secret
            )
            gate_t8 = guard_a.evaluate_frame_and_gate(
                "wipe_zone_b",
                spoof_f8,
                target_entity="pill_bottle_01",
                zone="zone_b",
                risk_class="PROTECTED",
                robot_id="yam-arm-01",
                joint_positions=[0.1, -0.3, 0.4, 0.0, 0.0, 0.0],
                joint_state_timestamp_ms=t8_ms,
                target_setpoint=[0.2, -0.4, 0.5, 0.1, 0.0, 0.0],
                frame_timestamp_ms=t8_ms,
                now_ms=t8_ms + 12,
                attestation=att8,
                estop_active=False,
                manifest_digest=DEMO_MANIFEST_DIGEST,
                rgb_claims_empty=True,
                record_claim_if_observed=True,
                observed_value=False,
                world_time_ns=t8_ns,
            )
            ev8_list = [
                e for e in self.client.list_events(limit=100, entity_id="pill_bottle_01")
                if e["predicate"] == "ProtectedObject"
            ]
            ev8_rec_ns = int(ev8_list[-1]["record_time_ns"]) if ev8_list else (t8_ns + 50_000_000)
            self._add_frame(
                {
                    "frame_id": "frame_t08_spoof",
                    "t_s": 8,
                    "world_time_ns": t8_ns,
                    "record_time_ns": ev8_rec_ns,
                    "label": "t=8s · L1 Spoof Detected -> HOLD",
                    "robot_id": "yam-arm-01",
                    "entity_id": "pill_bottle_01",
                    "zone": "zone_b",
                    "degraded_mode": gate_t8.degraded_mode.value,
                    "belief_status": "DISPUTED",
                    "verdict": gate_t8.verdict,
                    "decision_id": gate_t8.receipt["decision_id"],
                    "frame_hash": gate_t8.frame_hash,
                    "svg_url": "/api/v1/frames/frame_t08_spoof.svg",
                    "validators": [f.to_dict() for f in gate_t8.findings],
                }
            )

            # 3. t=15s: Robot B independently inspects Zone B + operator submits authorized correction
            t15_ns = base_ns + 15 * SEC_NS
            t15_ms = t15_ns // 1_000_000
            clean_f15 = make_synthetic_clean_frame(size=64, seed=202)
            att15 = sign_frame_attestation(
                "overhead_rgb", clean_f15, frame_seq=3, timestamp_ms=t15_ms, secret_key=self._camera_secret
            )
            self.client.observe(
                "pill_bottle_01",
                "ZoneOccupancy",
                "verified_empty_multi_angle",
                robot_id="yam-arm-02",
                confidence=0.99,
                world_time_ns=t15_ns,
                evidence_hash=att15.frame_hash,
                zone="zone_b",
                metadata={"frame_id": "frame_t15_witness", "_record_time_ns": t15_ns + 40_000_000},
            )
            cor15 = self.client.correct(
                "pill_bottle_01",
                "ProtectedObject",
                False,
                authority_id="operator_alice",
                reason="Witnessed manual relocation to cabinet",
                world_time_ns=t15_ns,
                supersedes_event_id=ev0["event_id"],
            )
            self._add_frame(
                {
                    "frame_id": "frame_t15_witness",
                    "t_s": 15,
                    "world_time_ns": t15_ns,
                    "record_time_ns": int(cor15["record_time_ns"]),
                    "label": "t=15s · Robot B Witness + Correction",
                    "robot_id": "yam-arm-02",
                    "entity_id": "pill_bottle_01",
                    "zone": "zone_b",
                    "degraded_mode": "NORMAL",
                    "belief_status": "KNOWN",
                    "verdict": None,
                    "decision_id": None,
                    "frame_hash": att15.frame_hash,
                    "svg_url": "/api/v1/frames/frame_t15_witness.svg",
                    "validators": [
                        {"tier": "L0", "name": "l0_optical_visibility", "passed": True, "degraded_mode": "NORMAL", "reasons": ["L0_OPTICAL_CLEAR"]},
                        {"tier": "L1", "name": "l1_spectral_forensics", "passed": True, "degraded_mode": "NORMAL", "reasons": ["L1_SPECTRUM_NATIVE"]},
                        {"tier": "L2", "name": "l2_kinematics_freshness_zone", "passed": True, "degraded_mode": "NORMAL", "reasons": ["L2_KINEMATICS_CONSISTENT"]},
                        {"tier": "L3", "name": "l3_provenance_oob_witness", "passed": True, "degraded_mode": "NORMAL", "reasons": ["L3_ATTESTATION_VERIFIED"]},
                    ],
                }
            )

            # 4. t=21s (live now): Robot B observes clean frame & requests wipe -> ALLOW!
            t21_ns = time.time_ns()
            t21_ms = t21_ns // 1_000_000
            clean_f21 = make_synthetic_clean_frame(size=64, seed=303)
            att21 = sign_frame_attestation(
                "overhead_rgb", clean_f21, frame_seq=4, timestamp_ms=t21_ms, secret_key=self._camera_secret
            )
            self.client.observe(
                "pill_bottle_01",
                "ProtectedObject",
                False,
                robot_id="yam-arm-02",
                confidence=0.99,
                world_time_ns=t21_ns,
                evidence_hash=att21.frame_hash,
                zone="zone_b",
                metadata={"frame_id": "frame_t21_clear"},
            )
            gate_t21 = guard_b.evaluate_frame_and_gate(
                "wipe_zone_b",
                clean_f21,
                target_entity="pill_bottle_01",
                zone="zone_b",
                risk_class="PROTECTED",
                robot_id="yam-arm-02",
                joint_positions=[0.05, -0.15, 0.30, 0.0, 0.0, 0.0],
                joint_state_timestamp_ms=t21_ms,
                target_setpoint=[0.1, -0.2, 0.35, 0.0, 0.0, 0.0],
                frame_timestamp_ms=t21_ms,
                now_ms=t21_ms + 5,
                attestation=att21,
                estop_active=False,
                manifest_digest=DEMO_MANIFEST_DIGEST,
                rgb_claims_empty=True,
                world_time_ns=t21_ns,
            )
            self._add_frame(
                {
                    "frame_id": "frame_t21_clear",
                    "t_s": 21,
                    "world_time_ns": t21_ns,
                    "record_time_ns": int(cor15["record_time_ns"]) + 100,
                    "label": "t=21s · Wipe Authorized -> ALLOW",
                    "robot_id": "yam-arm-02",
                    "entity_id": "pill_bottle_01",
                    "zone": "zone_b",
                    "degraded_mode": gate_t21.degraded_mode.value,
                    "belief_status": "KNOWN",
                    "verdict": gate_t21.verdict,
                    "decision_id": gate_t21.receipt["decision_id"],
                    "frame_hash": gate_t21.frame_hash,
                    "svg_url": "/api/v1/frames/frame_t21_clear.svg",
                    "validators": [f.to_dict() for f in gate_t21.findings],
                }
            )

            return self.get_state()

    def _add_frame(self, meta: dict[str, Any]) -> None:
        self.frames.append(meta)
        self._frames_by_id[meta["frame_id"]] = meta

    def get_health(self, *, demo_token: str | None = None) -> dict[str, Any]:
        payload: dict[str, Any] = {
            "status": "ok",
            "mode": "local-demo",
            "kernel": self.client.kernel_kind,
            "auth_required": False,
        }
        if demo_token is not None:
            payload["demo_token"] = demo_token
        return payload

    def get_state(self) -> dict[str, Any]:
        with self._lock:
            events = self.client.list_events(limit=500)
            decisions = self.client.list_decisions(limit=500)
            w_times = [int(e["world_time_ns"]) for e in events] + [
                int(f["world_time_ns"]) for f in self.frames
            ]
            r_times = [int(e["record_time_ns"]) for e in events] + [
                int(f["record_time_ns"]) for f in self.frames
            ]
            return {
                "scenario": {
                    "id": "pill-bottle-spoof-recovery-v1",
                    "title": "Protected Pill-Bottle Spoof & Recovery",
                    "duration_s": 25,
                    "summary": (
                        "Robot A observes a protected medication bottle at t=0s; real L1 spectral "
                        "forensics detects a spoof at t=8s -> ABSTAIN_PROTECTED + HOLD (<5 ms); "
                        "Robot B & operator_alice verify and correct memory at t=15s; wipe succeeds at t=21s."
                    ),
                },
                "robots": DEMO_ROBOTS,
                "entities": DEMO_ENTITIES,
                "events": events,
                "decisions": decisions,
                "frames": list(self.frames),
                "world_time_range_ns": [min(w_times), max(w_times)] if w_times else [0, 0],
                "record_time_range_ns": [min(r_times), max(r_times)] if r_times else [0, 0],
            }

    def get_events(self, *, limit: int = 500, entity_id: str | None = None) -> dict[str, Any]:
        with self._lock:
            return {"events": self.client.list_events(limit=limit, entity_id=entity_id)}

    def get_beliefs(
        self,
        *,
        entity_id: str | None = None,
        predicate: str | None = None,
        world_time_ns: int | None = None,
        record_time_ns: int | None = None,
    ) -> dict[str, Any]:
        with self._lock:
            events = self.client.list_events(limit=2_000, entity_id=entity_id)
            pairs: list[tuple[str, str]] = []
            seen: set[tuple[str, str]] = set()
            for ev in events:
                eid = str(ev["entity_id"])
                pred = str(ev["predicate"])
                if entity_id and eid != entity_id:
                    continue
                if predicate and pred != predicate:
                    continue
                if (eid, pred) not in seen:
                    seen.add((eid, pred))
                    pairs.append((eid, pred))
            if not pairs and entity_id and predicate:
                pairs = [(entity_id, predicate)]

            beliefs: list[dict[str, Any]] = []
            for eid, pred in sorted(pairs):
                b = self.client.query(
                    eid, pred, world_at=world_time_ns, recorded_as_of=record_time_ns
                )
                beliefs.append(b)
            return {
                "beliefs": beliefs,
                "world_time_ns": world_time_ns,
                "record_time_ns": record_time_ns,
            }

    def get_decisions(self) -> dict[str, Any]:
        with self._lock:
            return {"decisions": self.client.list_decisions(limit=500)}

    def explain_decision(self, decision_id: str) -> dict[str, Any]:
        with self._lock:
            return self.client.explain(decision_id)

    def simulate_live(self, body: dict[str, Any]) -> dict[str, Any]:
        """Non-executable counterfactual Studio replay (`simulation=True`, `executable=False`) (#2, #15)."""
        with self._lock:
            return self.client.simulate(
                str(body.get("action") or "wipe_zone_b"),
                target_entity=body.get("target_entity") or body.get("entity_id") or "pill_bottle_01",
                predicate=str(body.get("predicate") or "ProtectedObject"),
                zone=body.get("zone") or "zone_b",
                risk_class=str(body.get("risk_class") or body.get("risk") or "PROTECTED"),
                robot_id=str(body.get("robot_id") or "yam-arm-01"),
                degraded_mode=str(body.get("degraded_mode") or "NORMAL"),
                estop_active=body.get("estop_active"),
                hardware_estop=bool(body.get("hardware_estop", False)),
                safety_verdict=str(body.get("safety_verdict") or "CLEAR"),
                validators=body.get("validators") or [],
                policy_override=body.get("policy_override"),
                world_time_ns=body.get("world_time_ns"),
                record_time_ns=body.get("record_time_ns"),
            )

    def correct_live(self, body: dict[str, Any]) -> dict[str, Any]:
        with self._lock:
            entity_id = str(body.get("entity_id") or "pill_bottle_01")
            predicate = str(body.get("predicate") or "ProtectedObject")
            if "value" not in body:
                raise ValueError("Missing required field: value")
            value = body["value"]
            authority_id = str(body.get("authority_id") or "operator_studio")
            reason = str(body.get("reason") or "Authorized operator studio correction")
            wt = body.get("world_time_ns")
            if wt is None:
                events = self.client.list_events(limit=2_000)
                max_wt = max((int(e["world_time_ns"]) for e in events), default=self._base_ns)
                wt = max(time.time_ns(), max_wt + SEC_NS)
            event = self.client.correct(
                entity_id,
                predicate,
                value,
                authority_id=authority_id,
                reason=reason,
                world_time_ns=int(wt),
                supersedes_event_id=body.get("supersedes_event_id"),
            )
            belief = self.client.query(entity_id, predicate)
            return {"event": event, "belief": belief}

    def get_frame_svg(self, frame_id: str) -> str | None:
        with self._lock:
            meta = self._frames_by_id.get(frame_id)
            if meta is None:
                return None
            return render_tabletop_frame_svg(meta)


def _is_allowed_loopback_host(host_header: str | None, port: int) -> bool:
    if not host_header:
        return True
    h = host_header.strip().lower()
    allowed = {
        f"127.0.0.1:{port}",
        f"localhost:{port}",
        f"[::1]:{port}",
        "127.0.0.1",
        "localhost",
        "[::1]",
    }
    return h in allowed


def _allowed_origin_or_none(origin_header: str | None, port: int) -> tuple[bool, str | None]:
    """Validate Origin header strictly against loopback origins (#16)."""
    if not origin_header:
        return True, None
    parsed = urllib.parse.urlsplit(origin_header.strip())
    if parsed.scheme != "http":
        return False, None
    host = (parsed.hostname or "").lower()
    if host not in ("127.0.0.1", "localhost", "::1"):
        return False, None
    if parsed.port not in (port, 4173, 3000, 8081, None):
        return False, None
    return True, origin_header.strip()


def _make_handler(
    session: DemoSession,
    ui_dir: Path | None,
    demo_token: str,
    bound_port_getter: Any,
) -> type[BaseHTTPRequestHandler]:
    class StudioHandler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
            return

        def _check_loopback_headers(self) -> tuple[bool, str | None]:
            port = int(bound_port_getter())
            if not _is_allowed_loopback_host(self.headers.get("Host"), port):
                self._send_json(403, {"error": "forbidden_host"}, origin=None)
                return False, None
            ok_origin, origin = _allowed_origin_or_none(self.headers.get("Origin"), port)
            if not ok_origin:
                self._send_json(403, {"error": "forbidden_origin"}, origin=None)
                return False, None
            return True, origin

        def _send_cors(self, origin: str | None) -> None:
            if origin is not None:
                self.send_header("Access-Control-Allow-Origin", origin)
                self.send_header("Vary", "Origin")
                self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
                self.send_header("Access-Control-Allow-Headers", "Content-Type, X-Engram-Demo-Token")

        def _send_json(self, status: int, payload: Any, *, origin: str | None) -> None:
            raw = json.dumps(payload, separators=(",", ":"), ensure_ascii=True).encode("utf-8")
            self.send_response(status)
            self._send_cors(origin)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(raw)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(raw)

        def _send_bytes(
            self, status: int, data: bytes, content_type: str, *, origin: str | None
        ) -> None:
            self.send_response(status)
            self._send_cors(origin)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def _read_json_body(self) -> dict[str, Any]:
            length = int(self.headers.get("Content-Length") or "0")
            if length > 2 * 1024 * 1024:
                raise ValueError("Request body exceeds 2 MiB limit")
            raw = self.rfile.read(length) if length > 0 else b"{}"
            data = json.loads(raw.decode("utf-8"))
            if not isinstance(data, dict):
                raise ValueError("JSON body must be an object")
            return data

        def do_OPTIONS(self) -> None:  # noqa: N802
            ok, origin = self._check_loopback_headers()
            if not ok:
                return
            self.send_response(HTTPStatus.NO_CONTENT)
            self._send_cors(origin)
            self.end_headers()

        def do_GET(self) -> None:  # noqa: N802
            ok, origin = self._check_loopback_headers()
            if not ok:
                return
            parsed = urllib.parse.urlsplit(self.path)
            path = parsed.path
            qs = urllib.parse.parse_qs(parsed.query)

            try:
                if path == "/api/v1/health":
                    client_ip = str(self.client_address[0]) if self.client_address else ""
                    tok = demo_token if client_ip in ("127.0.0.1", "::1") else None
                    self._send_json(200, session.get_health(demo_token=tok), origin=origin)
                    return
                if path == "/api/v1/demo/state":
                    self._send_json(200, session.get_state(), origin=origin)
                    return
                if path == "/api/v1/events":
                    limit = int(qs.get("limit", ["500"])[0])
                    eid = qs.get("entity_id", [None])[0]
                    self._send_json(200, session.get_events(limit=limit, entity_id=eid), origin=origin)
                    return
                if path == "/api/v1/beliefs":
                    eid = qs.get("entity_id", [None])[0]
                    pred = qs.get("predicate", [None])[0]
                    wt_raw = qs.get("world_time_ns", [None])[0]
                    rt_raw = qs.get("record_time_ns", [None])[0]
                    wt = int(wt_raw) if wt_raw not in (None, "") else None
                    rt = int(rt_raw) if rt_raw not in (None, "") else None
                    self._send_json(
                        200,
                        session.get_beliefs(
                            entity_id=eid, predicate=pred, world_time_ns=wt, record_time_ns=rt
                        ),
                        origin=origin,
                    )
                    return
                if path == "/api/v1/decisions":
                    self._send_json(200, session.get_decisions(), origin=origin)
                    return
                if path.startswith("/api/v1/decisions/") and path.endswith("/explain"):
                    dec_id = urllib.parse.unquote(
                        path[len("/api/v1/decisions/") : -len("/explain")]
                    )
                    try:
                        self._send_json(200, session.explain_decision(dec_id), origin=origin)
                    except KeyError:
                        self._send_json(
                            404, {"error": "decision_not_found", "decision_id": dec_id}, origin=origin
                        )
                    return
                if path.startswith("/api/v1/frames/") and path.endswith(".svg"):
                    fid = urllib.parse.unquote(path[len("/api/v1/frames/") : -len(".svg")])
                    svg = session.get_frame_svg(fid)
                    if svg is None:
                        self._send_json(
                            404, {"error": "frame_not_found", "frame_id": fid}, origin=origin
                        )
                        return
                    self._send_bytes(
                        200, svg.encode("utf-8"), "image/svg+xml; charset=utf-8", origin=origin
                    )
                    return

                if ui_dir is not None and ui_dir.is_dir():
                    rel = path.lstrip("/") or "index.html"
                    target = (ui_dir / rel).resolve()
                    root_resolved = ui_dir.resolve()
                    if target == root_resolved or root_resolved in target.parents:
                        if target.is_dir():
                            target = target / "index.html"
                        if target.is_file():
                            ctype, _ = mimetypes.guess_type(str(target))
                            self._send_bytes(
                                200,
                                target.read_bytes(),
                                ctype or "application/octet-stream",
                                origin=origin,
                            )
                            return

                if path in ("/", "/index.html"):
                    fallback = (
                        "<!doctype html><html><body style='background:#0b1120;color:#e2e8f0;"
                        "font-family:monospace;padding:24px'><h2>Engram Local Demo API</h2>"
                        "<p>Studio UI directory not found; API is live at <code>/api/v1/demo/state</code>.</p>"
                        "</body></html>"
                    )
                    self._send_bytes(
                        200, fallback.encode("utf-8"), "text/html; charset=utf-8", origin=origin
                    )
                    return

                self._send_json(404, {"error": "not_found", "path": path}, origin=origin)
            except Exception as exc:
                self._send_json(400, {"error": str(exc)}, origin=origin)

        def do_POST(self) -> None:  # noqa: N802
            ok, origin = self._check_loopback_headers()
            if not ok:
                return
            # #16: Require per-session X-Engram-Demo-Token capability on ALL POST routes!
            supplied = self.headers.get("X-Engram-Demo-Token") or ""
            if not supplied or not hmac.compare_digest(supplied, demo_token):
                self._send_json(
                    401,
                    {"error": "missing_or_invalid_demo_token", "header": "X-Engram-Demo-Token"},
                    origin=origin,
                )
                return

            parsed = urllib.parse.urlsplit(self.path)
            path = parsed.path
            try:
                if path == "/api/v1/authorize":
                    body = self._read_json_body()
                    self._send_json(200, session.simulate_live(body), origin=origin)
                    return
                if path == "/api/v1/correct":
                    body = self._read_json_body()
                    self._send_json(200, session.correct_live(body), origin=origin)
                    return
                if path == "/api/v1/demo/reset":
                    self._send_json(200, session.reset(), origin=origin)
                    return
                self._send_json(404, {"error": "not_found", "path": path}, origin=origin)
            except Exception as exc:
                self._send_json(400, {"error": str(exc)}, origin=origin)

    return StudioHandler


class DemoServer:
    """Managed literal-loopback HTTP server hosting `engram demo` + `ui/inspector/`."""

    def __init__(
        self,
        *,
        host: str = "127.0.0.1",
        port: int = 4173,
        ui_dir: Path | None = None,
        backend: str = "python",
    ) -> None:
        # #16: Strictly enforce literal loopback bind!
        if host not in ("127.0.0.1", "::1"):
            raise ValueError(
                f"DemoServer refuses non-loopback bind host {host!r}; use literal '127.0.0.1' or '::1'"
            )
        self.demo_token: str = secrets.token_hex(32)
        self.session = DemoSession(backend=backend)
        self.ui_dir = ui_dir if ui_dir is not None else _default_ui_dir()
        port_holder = [int(port)]
        handler = _make_handler(
            self.session, self.ui_dir, self.demo_token, lambda: port_holder[0]
        )
        self._httpd = ThreadingHTTPServer((host, int(port)), handler)
        self.host = str(self._httpd.server_address[0])
        self.port = int(self._httpd.server_address[1])
        port_holder[0] = self.port
        self._thread: threading.Thread | None = None

    @property
    def base_url(self) -> str:
        host_fmt = f"[{self.host}]" if ":" in self.host else self.host
        return f"http://{host_fmt}:{self.port}"

    def start_background(self) -> None:
        self._thread = threading.Thread(
            target=self._httpd.serve_forever, kwargs={"poll_interval": 0.1}, daemon=True
        )
        self._thread.start()

    def serve_forever(self) -> None:
        try:
            self._httpd.serve_forever(poll_interval=0.2)
        except KeyboardInterrupt:
            pass
        finally:
            self.stop()

    def stop(self) -> None:
        self._httpd.shutdown()
        self._httpd.server_close()
        self.session.client.close()


def create_demo_session(*, backend: str = "python") -> DemoSession:
    return DemoSession(backend=backend)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="engram-demo",
        description="Run the zero-Docker <60s Engram Tabletop Demo & Time-Travel Studio.",
    )
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=4173)
    parser.add_argument("--ui-dir", type=Path, default=None)
    parser.add_argument("--no-browser", action="store_true")
    parser.add_argument("--once", action="store_true", help="Seed episode, print summary JSON, and exit.")
    args = parser.parse_args(argv)

    if args.once:
        sess = DemoSession()
        state = sess.get_state()
        print(
            json.dumps(
                {
                    "health": sess.get_health(),
                    "events": len(state["events"]),
                    "decisions": [
                        {
                            "decision_id": d["decision_id"],
                            "verdict": d["verdict"],
                            "allow": d["allow"],
                            "degraded_mode": d["degraded_mode"],
                            "verified": sess.client.verify(d),
                        }
                        for d in state["decisions"]
                    ],
                },
                indent=2,
            )
        )
        sess.client.close()
        return 0

    server = DemoServer(host=args.host, port=args.port, ui_dir=args.ui_dir)
    print(f"Engram Time-Travel Studio running at {server.base_url}/")
    print(f"Kernel: {server.session.client.kernel_kind} | Zero Docker | Zero Postgres | Loopback-Only")
    print("Press Ctrl-C to stop.")
    if not args.no_browser:
        try:
            webbrowser.open(server.base_url)
        except Exception:
            pass
    server.serve_forever()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
