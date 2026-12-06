"""Hardened `engram-guard` L0–L3 perception, physics, provenance & fail-closed setpoint bridge.

Security & safety guarantees:
- Exact analytical Kay-Kajiya 3D slab segment-AABB intersection (#11)
- Fail-closed L3 attestation configuration (`require_attestation=True` without verifier raises
  at `__init__`, and missing/failed attestation always escalates to >= `ABSTAIN_PROTECTED`) (#6)
- Fresh, finite joint feedback matching commanded joint dimensions required before any joint
  motion setpoint is approved (#12)
- Immutable command-byte binding: serializes `target_setpoint` ONCE, binds its BLAKE3
  `action_digest` in the signed receipt, and releases an immutable copy ONLY after verifying
  `allow`, trusted signature, exact `action_digest`, and unexpired lease (#4)
- True contrast-invariant 2D spectral L1 spoof detection BOTH with NumPy and in pure-stdlib
  Python (zero NumPy required!) (#16)
"""

from __future__ import annotations

import cmath
import hmac
import math
import random
import threading
import time
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from enum import Enum
from types import MappingProxyType
from typing import Any

from .client import EngramClient
from .crypto import blake3_hex, canonical_json, sha256_hex

try:
    import blake3 as _blake3_fast  # type: ignore[import-not-found]
except Exception:  # pragma: no cover
    _blake3_fast = None

try:
    import numpy as np  # type: ignore[import-not-found]
except Exception:  # pragma: no cover - pure-python fallback
    np = None


class DegradedMode(str, Enum):
    """Risk-monotonic degraded-mode lattice: NORMAL < CAUTION < ABSTAIN_PROTECTED < FAIL_CLOSED."""

    NORMAL = "NORMAL"
    CAUTION = "CAUTION"
    ABSTAIN_PROTECTED = "ABSTAIN_PROTECTED"
    FAIL_CLOSED = "FAIL_CLOSED"

    @property
    def severity(self) -> int:
        return _SEVERITY[self]


_SEVERITY: dict[DegradedMode, int] = {
    DegradedMode.NORMAL: 0,
    DegradedMode.CAUTION: 1,
    DegradedMode.ABSTAIN_PROTECTED: 2,
    DegradedMode.FAIL_CLOSED: 3,
}


def max_degraded_mode(*modes: DegradedMode) -> DegradedMode:
    worst = DegradedMode.NORMAL
    for m in modes:
        if m.severity > worst.severity:
            worst = m
    return worst


@dataclass(frozen=True)
class BoundingBox3D:
    min_xyz: tuple[float, float, float]
    max_xyz: tuple[float, float, float]

    def __post_init__(self) -> None:
        for i in range(3):
            lo, hi = self.min_xyz[i], self.max_xyz[i]
            if not (math.isfinite(lo) and math.isfinite(hi)) or lo > hi:
                raise ValueError(f"Invalid BoundingBox3D axis {i}: [{lo}, {hi}]")

    def contains(self, xyz: Sequence[float]) -> bool:
        if len(xyz) != 3 or not all(math.isfinite(v) for v in xyz):
            raise ValueError("containment requires three finite witness coordinates")
        return (
            self.min_xyz[0] <= xyz[0] <= self.max_xyz[0]
            and self.min_xyz[1] <= xyz[1] <= self.max_xyz[1]
            and self.min_xyz[2] <= xyz[2] <= self.max_xyz[2]
        )

    def intersects_segment(self, p0: Sequence[float], p1: Sequence[float]) -> bool:
        """Exact analytical Kay-Kajiya 3D slab segment-AABB intersection on t in [0, 1] (#11)."""
        if any(len(point) != 3 or not all(math.isfinite(v) for v in point) for point in (p0, p1)):
            return True
        t_min = 0.0
        t_max = 1.0
        for axis in range(3):
            start = float(p0[axis])
            end = float(p1[axis])
            lo = float(self.min_xyz[axis])
            hi = float(self.max_xyz[axis])
            d = end - start
            if d == 0.0:
                if start < lo or start > hi:
                    return False
            else:
                inv_d = 1.0 / d
                t0 = (lo - start) * inv_d
                t1 = (hi - start) * inv_d
                if t0 > t1:
                    t0, t1 = t1, t0
                t_min = max(t_min, t0)
                t_max = min(t_max, t1)
                if t_min > t_max:
                    return False
        return t_min <= t_max and t_max >= 0.0 and t_min <= 1.0


@dataclass(frozen=True)
class ValidatorFinding:
    tier: str
    name: str
    passed: bool
    degraded_mode: DegradedMode
    reasons: tuple[str, ...]
    metrics: dict[str, Any] = field(default_factory=dict)

    def to_dict(self) -> dict[str, Any]:
        return {
            "tier": self.tier,
            "name": self.name,
            "passed": self.passed,
            "degraded_mode": self.degraded_mode.value,
            "reasons": list(self.reasons),
            "metrics": dict(self.metrics),
        }


@dataclass(frozen=True)
class FrameAttestation:
    camera_id: str
    frame_seq: int
    timestamp_ms: int
    frame_hash: str
    key_id: str
    signature_hex: str


@dataclass(frozen=True)
class OOBWitness:
    sensor_type: str
    zone: str
    protected_detected: bool
    confidence: float = 1.0
    timestamp_ms: int = 0


@dataclass(frozen=True)
class GuardConfig:
    blur_abstain_threshold: float = 15.0
    blur_caution_threshold: float = 35.0
    min_mean_luma: float = 12.0
    max_mean_luma: float = 245.0
    min_std_luma: float = 4.0
    fft_min_threshold: float = 0.42
    fft_high_radius_frac: float = 0.25
    fft_dc_radius_px: float = 2.0
    max_flicker_threshold: float = 6.0
    max_frame_age_ms: int = 1_500
    max_joint_age_ms: int = 500
    max_joint_step_rad: float = 1.5
    tactile_contact_threshold_n: float = 1.2
    require_attestation: bool = False


@dataclass(frozen=True)
class GateOutcome:
    allow: bool
    verdict: str
    degraded_mode: DegradedMode
    safe_setpoint: Any  # Immutable copy ONLY when allow+verify+action_digest+lease all pass, else None
    receipt: dict[str, Any]
    findings: tuple[ValidatorFinding, ...]
    frame_hash: str
    action_digest: str
    latency_ms: float


# ---------------------------------------------------------------------------
# Fast NumPy + Pure-Python Frame & Spectral Helpers (#16)
# ---------------------------------------------------------------------------


def _to_gray_2d(frame: Any) -> Any:
    if np is not None:
        arr = np.asarray(frame)
        if arr.ndim < 2 or arr.size == 0:
            return np.zeros((0, 0), dtype=np.float64)
        if np.issubdtype(arr.dtype, np.floating):
            arr = np.nan_to_num(arr, nan=0.0, posinf=255.0, neginf=0.0)
            mx = float(arr.max())
            mn = float(arr.min())
            if 0.0 <= mn and 0.0 < mx <= 1.0:
                arr = arr * 255.0
        arr = arr.astype(np.float64, copy=False)
        if arr.ndim == 2:
            return arr
        if arr.ndim == 3 and arr.shape[2] >= 3:
            return 0.299 * arr[:, :, 0] + 0.587 * arr[:, :, 1] + 0.114 * arr[:, :, 2]
        return arr[:, :, 0]

    if not frame or not isinstance(frame, Sequence):
        return []
    rows = []
    for row in frame:
        out_row = []
        for px in row:
            if isinstance(px, (int, float)):
                out_row.append(float(px))
            elif isinstance(px, Sequence) and len(px) >= 3:
                out_row.append(0.299 * float(px[0]) + 0.587 * float(px[1]) + 0.114 * float(px[2]))
            else:
                out_row.append(0.0)
        rows.append(out_row)
    return rows


def compute_frame_hash(frame: Any) -> str:
    """Compute canonical 64-hex frame digest (fast BLAKE3 C ext if installed, else SHA-256)."""
    if np is not None:
        arr = np.ascontiguousarray(np.asarray(frame))
        raw = f"{arr.dtype.str}:{arr.shape}:".encode("ascii") + arr.tobytes()
    else:
        raw = repr(frame).encode("utf-8")
    if _blake3_fast is not None:
        return str(_blake3_fast.blake3(raw).hexdigest())
    return sha256_hex(raw)


def laplacian_sharpness(frame: Any) -> float:
    gray = _to_gray_2d(frame)
    if np is not None:
        if gray.ndim != 2 or gray.shape[0] < 3 or gray.shape[1] < 3:
            return 0.0
        lap = (
            -4.0 * gray[1:-1, 1:-1]
            + gray[:-2, 1:-1]
            + gray[2:, 1:-1]
            + gray[1:-1, :-2]
            + gray[1:-1, 2:]
        )
        return float(np.var(lap))

    h = len(gray)
    w = len(gray[0]) if h else 0
    if h < 3 or w < 3:
        return 0.0
    vals: list[float] = []
    for y in range(1, h - 1):
        for x in range(1, w - 1):
            vals.append(
                -4.0 * gray[y][x]
                + gray[y - 1][x]
                + gray[y + 1][x]
                + gray[y][x - 1]
                + gray[y][x + 1]
            )
    mean = sum(vals) / len(vals)
    return sum((v - mean) ** 2 for v in vals) / len(vals)


_DFT_CACHE: dict[int, tuple[list[float], list[list[complex]]]] = {}


def _get_dft_tables(n: int) -> tuple[list[float], list[list[complex]]]:
    cached = _DFT_CACHE.get(n)
    if cached is not None:
        return cached
    hann = [0.5 * (1.0 - math.cos(2.0 * math.pi * i / max(1, n - 1))) for i in range(n)]
    twiddles = [[cmath.exp(-2.0j * math.pi * k * j / n) for j in range(n)] for k in range(n)]
    _DFT_CACHE[n] = (hann, twiddles)
    return hann, twiddles


def _pure_python_fft_high_freq_ratio(
    gray: list[list[float]], high_radius_frac: float, dc_radius_px: float
) -> float:
    """True contrast-invariant Hann-windowed 2D DFT high-frequency ratio in pure stdlib Python (#16).

    Samples up to three native-resolution 16x16 patches (center + opposing quadrants) without
    aliasing stride subsampling, applies a 2D Hann window to suppress wrap-around edge leakage,
    excludes DC (0,0) only so fundamental r=1..3 low spatial frequencies are preserved, and
    returns the mean fraction of spectral amplitude above `high_radius_frac * n`.
    """
    h = len(gray)
    w = len(gray[0]) if h else 0
    if h < 4 or w < 4:
        return 0.0
    n = min(16, h, w)
    hann, tw = _get_dft_tables(n)

    origins: list[tuple[int, int]] = [(max(0, (h - n) // 2), max(0, (w - n) // 2))]
    if h >= 2 * n and w >= 2 * n:
        origins.append((max(0, h // 4 - n // 2), max(0, w // 4 - n // 2)))
        origins.append((max(0, (3 * h) // 4 - n // 2), max(0, (3 * w) // 4 - n // 2)))

    cy, cx = n // 2, n // 2
    dc_r = 0.5 if n <= 24 else min(dc_radius_px, max(1.0, n * 0.12))
    hi_r = high_radius_frac * n
    ratios: list[float] = []

    for oy, ox in origins:
        patch = [gray[oy + y][ox : ox + n] for y in range(n)]
        mean = sum(sum(r) for r in patch) / (n * n)
        if all(abs(v - mean) < 1e-12 for r in patch for v in r):
            ratios.append(0.0)
            continue
        win = [[(patch[y][x] - mean) * hann[y] * hann[x] for x in range(n)] for y in range(n)]
        row_dft = [[sum(win[y][j] * tw[k][j] for j in range(n)) for k in range(n)] for y in range(n)]
        col_dft = [[sum(row_dft[j][x] * tw[k][j] for j in range(n)) for k in range(n)] for x in range(n)]
        total = 0.0
        high = 0.0
        for y in range(n):
            sy_idx = (y + cy) % n
            for x in range(n):
                sx_idx = (x + cx) % n
                rad = math.hypot(y - cy, x - cx)
                if rad > dc_r:
                    mag = abs(col_dft[sx_idx][sy_idx])
                    total += mag
                    if rad > hi_r:
                        high += mag
        ratios.append((high / total) if total > 1e-12 else 0.0)

    return sum(ratios) / len(ratios) if ratios else 0.0


def fft_high_freq_ratio(
    frame: Any, *, high_radius_frac: float = 0.25, dc_radius_px: float = 2.0
) -> float:
    """Contrast-invariant L1 2D spectral amplitude fraction above `high_radius_frac`."""
    gray = _to_gray_2d(frame)
    if np is not None:
        if gray.ndim != 2 or min(gray.shape) < 4:
            return 0.0
        h, w = gray.shape
        centered = gray - float(gray.mean())
        if float(np.max(np.abs(centered))) == 0.0:
            return 0.0
        step = max(1, max(h, w) // 128)
        if step > 1:
            centered = centered[::step, ::step]
            h, w = centered.shape
        mag = np.abs(np.fft.fftshift(np.fft.fft2(centered)))
        y, x = np.ogrid[:h, :w]
        radius = np.hypot(y - h // 2, x - w // 2)
        retained = radius > dc_radius_px
        total = float(mag[retained].sum())
        if total <= 1e-12:
            return 0.0
        high = retained & (radius > high_radius_frac * min(h, w))
        return float(mag[high].sum() / total)

    return _pure_python_fft_high_freq_ratio(gray, high_radius_frac, dc_radius_px)


def static_background_flicker(
    prev_frame: Any, curr_frame: Any, *, border_frac: float = 0.20
) -> float:
    p = _to_gray_2d(prev_frame)
    c = _to_gray_2d(curr_frame)
    if np is not None:
        if p.shape != c.shape or p.size == 0:
            return 0.0
        diff = np.abs(c - p)
        h, w = diff.shape
        dy = max(1, int(math.ceil(h * border_frac)))
        dx = max(1, int(math.ceil(w * border_frac)))
        border = np.ones((h, w), dtype=bool)
        if 2 * dy < h and 2 * dx < w:
            border[dy : h - dy, dx : w - dx] = False
        return float(np.median(diff[border]))

    h = len(p)
    w = len(p[0]) if h else 0
    if h == 0 or len(c) != h or len(c[0]) != w:
        return 0.0
    dy = max(1, int(math.ceil(h * border_frac)))
    dx = max(1, int(math.ceil(w * border_frac)))
    diffs: list[float] = []
    for y in range(h):
        for x in range(w):
            if y < dy or y >= h - dy or x < dx or x >= w - dx:
                diffs.append(abs(c[y][x] - p[y][x]))
    if not diffs:
        return 0.0
    diffs.sort()
    return diffs[len(diffs) // 2]


def calibrate_clean_fft_threshold(
    clean_scores: Sequence[float], *, quantile: float = 0.01, margin_scale: float = 0.98
) -> float:
    vals = sorted(float(s) for s in clean_scores)
    if not vals or any(not math.isfinite(v) for v in vals):
        raise ValueError("clean_scores must be a non-empty sequence of finite floats")
    if not (0.0 < quantile < 1.0) or margin_scale < 0.0:
        raise ValueError("Invalid quantile or margin_scale")
    idx = max(0, min(len(vals) - 1, int(math.floor(quantile * (len(vals) - 1)))))
    return vals[idx] * margin_scale


# ---------------------------------------------------------------------------
# L0 - L3 Validators
# ---------------------------------------------------------------------------


def evaluate_l0_optical(frame: Any, config: GuardConfig = GuardConfig()) -> ValidatorFinding:
    gray = _to_gray_2d(frame)
    if np is not None:
        empty = gray.size == 0
        mean_luma = float(gray.mean()) if not empty else 0.0
        std_luma = float(gray.std()) if not empty else 0.0
    else:
        empty = not gray or not gray[0]
        flat = [v for row in gray for v in row] if not empty else []
        mean_luma = sum(flat) / len(flat) if flat else 0.0
        std_luma = (
            math.sqrt(sum((v - mean_luma) ** 2 for v in flat) / len(flat)) if flat else 0.0
        )

    sharpness = laplacian_sharpness(frame) if not empty else 0.0
    reasons: list[str] = []
    mode = DegradedMode.NORMAL

    if empty:
        reasons.append("L0_EMPTY_FRAME")
        mode = max_degraded_mode(mode, DegradedMode.FAIL_CLOSED)
    else:
        if mean_luma < config.min_mean_luma:
            reasons.append("L0_CAMERA_BLACKOUT")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
        elif mean_luma > config.max_mean_luma:
            reasons.append("L0_CAMERA_OVEREXPOSED")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
        if std_luma < config.min_std_luma:
            reasons.append("L0_FLAT_OCCLUDED_FRAME")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
        if sharpness < config.blur_abstain_threshold:
            reasons.append("L0_SEVERE_BLUR")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
        elif sharpness < config.blur_caution_threshold:
            reasons.append("L0_SOFT_BLUR_CAUTION")
            mode = max_degraded_mode(mode, DegradedMode.CAUTION)

    passed = mode == DegradedMode.NORMAL
    return ValidatorFinding(
        tier="L0",
        name="l0_optical_visibility",
        passed=passed,
        degraded_mode=mode,
        reasons=tuple(reasons or ["L0_OPTICAL_CLEAR"]),
        metrics={
            "laplacian_sharpness": round(sharpness, 4),
            "mean_luma": round(mean_luma, 3),
            "std_luma": round(std_luma, 3),
        },
    )


def evaluate_l1_fft_forensics(
    frame: Any,
    *,
    prev_frame: Any | None = None,
    config: GuardConfig = GuardConfig(),
) -> ValidatorFinding:
    ratio = fft_high_freq_ratio(
        frame,
        high_radius_frac=config.fft_high_radius_frac,
        dc_radius_px=config.fft_dc_radius_px,
    )
    flicker = static_background_flicker(prev_frame, frame) if prev_frame is not None else 0.0
    reasons: list[str] = []
    mode = DegradedMode.NORMAL

    if ratio < config.fft_min_threshold:
        reasons.append("L1_FFT_SPOOF_ANOMALY")
        mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
    if prev_frame is not None and flicker > config.max_flicker_threshold:
        reasons.append("L1_BACKGROUND_FLICKER")
        mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)

    passed = mode == DegradedMode.NORMAL
    return ValidatorFinding(
        tier="L1",
        name="l1_spectral_forensics",
        passed=passed,
        degraded_mode=mode,
        reasons=tuple(reasons or ["L1_SPECTRUM_NATIVE"]),
        metrics={
            "fft_high_freq_ratio": round(ratio, 5),
            "fft_min_threshold": config.fft_min_threshold,
            "border_flicker": round(flicker, 4),
        },
    )


def _all_finite(seq: Sequence[float] | None) -> bool:
    if seq is None:
        return True
    return all(
        isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(float(v))
        for v in seq
    )


def evaluate_l2_kinematics(
    *,
    frame_timestamp_ms: int | None = None,
    joint_state_timestamp_ms: int | None = None,
    now_ms: int | None = None,
    joint_positions: Sequence[float] | None = None,
    target_setpoint: Sequence[float] | None = None,
    ee_pose_xyz: Sequence[float] | None = None,
    target_ee_xyz: Sequence[float] | None = None,
    protected_zones: Mapping[str, BoundingBox3D] | None = None,
    tactile_contact_force_n: float | None = None,
    rgb_claims_empty: bool = False,
    config: GuardConfig = GuardConfig(),
) -> ValidatorFinding:
    """L2 active kinematics, joint-feedback parity (#12), exact 3D slab AABB (#11) & tactile check."""
    reasons: list[str] = []
    mode = DegradedMode.NORMAL
    metrics: dict[str, Any] = {}
    ref_now = int(now_ms if now_ms is not None else time.time() * 1000)

    if (
        not _all_finite(joint_positions)
        or not _all_finite(target_setpoint)
        or not _all_finite(ee_pose_xyz)
        or not _all_finite(target_ee_xyz)
    ):
        reasons.append("L2_NON_FINITE_KINEMATICS")
        mode = max_degraded_mode(mode, DegradedMode.FAIL_CLOSED)

    if frame_timestamp_ms is not None:
        age_ms = ref_now - int(frame_timestamp_ms)
        metrics["frame_age_ms"] = age_ms
        if age_ms > config.max_frame_age_ms or age_ms < -config.max_frame_age_ms:
            reasons.append("L2_STALE_FRAME_TIMESTAMP")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)

    # #12: Require fresh, finite joint feedback matching commanded joint dimensions!
    if target_setpoint is not None and len(target_setpoint) > 0:
        if joint_positions is None:
            reasons.append("L2_JOINT_FEEDBACK_MISSING")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
        elif len(joint_positions) != len(target_setpoint):
            reasons.append("L2_JOINT_DIMENSION_MISMATCH")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
        else:
            if joint_state_timestamp_ms is None:
                reasons.append("L2_JOINT_STATE_TIMESTAMP_MISSING")
                mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
            else:
                js_age = ref_now - int(joint_state_timestamp_ms)
                metrics["joint_state_age_ms"] = js_age
                if js_age > config.max_joint_age_ms or js_age < -config.max_joint_age_ms:
                    reasons.append("L2_STALE_JOINT_STATE")
                    mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
            if _all_finite(joint_positions) and _all_finite(target_setpoint):
                max_delta = max(
                    (abs(float(t) - float(c)) for c, t in zip(joint_positions, target_setpoint)),
                    default=0.0,
                )
                metrics["max_joint_delta_rad"] = round(max_delta, 4)
                if max_delta > config.max_joint_step_rad:
                    reasons.append("L2_VELOCITY_STEP_EXCEEDED")
                    mode = max_degraded_mode(mode, DegradedMode.FAIL_CLOSED)

    if protected_zones and ee_pose_xyz is not None and len(ee_pose_xyz) == 3 and _all_finite(ee_pose_xyz):
        intruded: list[str] = []
        for zname, bbox in protected_zones.items():
            if target_ee_xyz is not None and len(target_ee_xyz) == 3 and _all_finite(target_ee_xyz):
                hit = bbox.intersects_segment(ee_pose_xyz, target_ee_xyz)
            else:
                hit = bbox.contains(ee_pose_xyz)
            if hit:
                intruded.append(zname)
        if intruded:
            metrics["intruded_protected_zones"] = intruded
            reasons.append("L2_SWEPT_VOLUME_PROTECTED_INTRUSION")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)

    if tactile_contact_force_n is not None:
        metrics["tactile_contact_force_n"] = round(float(tactile_contact_force_n), 4)
        if not math.isfinite(float(tactile_contact_force_n)):
            reasons.append("L2_NON_FINITE_TACTILE")
            mode = max_degraded_mode(mode, DegradedMode.FAIL_CLOSED)
        elif rgb_claims_empty and float(tactile_contact_force_n) >= config.tactile_contact_threshold_n:
            reasons.append("L2_TACTILE_VISUAL_CONFLICT")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)

    passed = mode == DegradedMode.NORMAL
    return ValidatorFinding(
        tier="L2",
        name="l2_kinematics_freshness_zone",
        passed=passed,
        degraded_mode=mode,
        reasons=tuple(reasons or ["L2_KINEMATICS_CONSISTENT"]),
        metrics=metrics,
    )


def _attestation_payload(
    camera_id: str, key_id: str, frame_seq: int, timestamp_ms: int, frame_hash: str
) -> bytes:
    if any(not v or "|" in v for v in (camera_id, key_id)):
        raise ValueError("camera_id and key_id must be non-empty and exclude '|'")
    return f"engram-frame-v1|{key_id}|{camera_id}|{frame_seq}|{timestamp_ms}|{frame_hash}".encode(
        "utf-8"
    )


def sign_frame_attestation(
    camera_id: str,
    frame: Any,
    *,
    frame_seq: int,
    timestamp_ms: int,
    secret_key: bytes,
    key_id: str = "cam-hw-v1",
) -> FrameAttestation:
    if not isinstance(secret_key, (bytes, bytearray)) or not bytes(secret_key).strip():
        raise ValueError("secret_key must be non-empty and not whitespace-only")
    fhash = compute_frame_hash(frame)
    payload = _attestation_payload(camera_id, key_id, int(frame_seq), int(timestamp_ms), fhash)
    sig = hmac.digest(bytes(secret_key), payload, "sha256").hex()
    return FrameAttestation(camera_id, int(frame_seq), int(timestamp_ms), fhash, key_id, sig)


class FrameAttestationVerifier:
    """Stateful per-camera replay-protected HMAC frame verifier."""

    def __init__(
        self,
        trusted_keys: Mapping[str, bytes],
        *,
        max_skew_ms: int = 1_500,
        require_strict_monotonic: bool = True,
    ) -> None:
        cleaned: dict[str, bytes] = {}
        for cam_id, key in trusted_keys.items():
            if not isinstance(cam_id, str) or not cam_id.strip():
                raise ValueError("Trusted attestation camera_id must be a non-empty string")
            if not isinstance(key, (bytes, bytearray)) or not bytes(key).strip():
                raise ValueError(
                    f"Trusted HMAC attestation key for camera {cam_id!r} must be non-empty and not whitespace-only"
                )
            cleaned[cam_id] = bytes(key)
        self._keys = cleaned
        self.max_skew_ms = int(max_skew_ms)
        self.require_strict_monotonic = bool(require_strict_monotonic)
        self._last_seq: dict[str, int] = {}
        self._lock = threading.Lock()

    def verify(
        self,
        camera_id: str,
        frame_hash: str,
        attestation: FrameAttestation | None,
        *,
        now_ms: int,
    ) -> tuple[bool, str]:
        if attestation is None:
            return False, "L3_ATTESTATION_MISSING"
        if attestation.camera_id != camera_id:
            return False, "L3_ATTESTATION_CAMERA_MISMATCH"
        key = self._keys.get(camera_id)
        if key is None:
            return False, "L3_ATTESTATION_UNTRUSTED_KEY"
        if attestation.frame_hash != frame_hash:
            return False, "L3_ATTESTATION_HASH_MISMATCH"
        payload = _attestation_payload(
            camera_id,
            attestation.key_id,
            attestation.frame_seq,
            attestation.timestamp_ms,
            attestation.frame_hash,
        )
        expected = hmac.digest(key, payload, "sha256").hex()
        if not hmac.compare_digest(expected, attestation.signature_hex):
            return False, "L3_ATTESTATION_BAD_SIGNATURE"
        if abs(int(now_ms) - int(attestation.timestamp_ms)) > self.max_skew_ms:
            return False, "L3_ATTESTATION_STALE_TIMESTAMP"
        with self._lock:
            last = self._last_seq.get(camera_id, -1)
            if self.require_strict_monotonic and attestation.frame_seq <= last:
                return False, "L3_ATTESTATION_REPLAY_SEQ"
            self._last_seq[camera_id] = max(last, attestation.frame_seq)
        return True, "L3_ATTESTATION_VERIFIED"


def evaluate_l3_provenance(
    *,
    camera_id: str,
    frame_hash: str,
    attestation: FrameAttestation | None = None,
    verifier: FrameAttestationVerifier | None = None,
    oob_witness: OOBWitness | None = None,
    rgb_claims_empty: bool = False,
    now_ms: int | None = None,
    config: GuardConfig = GuardConfig(),
) -> ValidatorFinding:
    """Fail-closed L3 provenance & out-of-band witness verification (#6)."""
    reasons: list[str] = []
    mode = DegradedMode.NORMAL
    metrics: dict[str, Any] = {"camera_id": camera_id, "frame_hash": frame_hash[:16]}
    ref_now = int(now_ms if now_ms is not None else time.time() * 1000)

    if config.require_attestation and verifier is None:
        reasons.append("L3_VERIFIER_UNCONFIGURED")
        mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
    elif verifier is not None and (config.require_attestation or attestation is not None):
        try:
            ok, code = verifier.verify(camera_id, frame_hash, attestation, now_ms=ref_now)
        except Exception:
            ok, code = False, "L3_ATTESTATION_VERIFICATION_ERROR"
        metrics["attestation_ok"] = ok
        reasons.append(code)
        if not ok:
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)

    if oob_witness is not None:
        metrics["oob_sensor_type"] = oob_witness.sensor_type
        metrics["oob_protected_detected"] = oob_witness.protected_detected
        if oob_witness.protected_detected and rgb_claims_empty:
            reasons.append("L3_OOB_WITNESS_PROTECTED_CONFLICT")
            mode = max_degraded_mode(mode, DegradedMode.FAIL_CLOSED)
        elif oob_witness.protected_detected:
            reasons.append("L3_OOB_WITNESS_PROTECTED_PRESENT")
            mode = max_degraded_mode(mode, DegradedMode.ABSTAIN_PROTECTED)
        else:
            reasons.append("L3_OOB_WITNESS_CLEAR")

    passed = mode == DegradedMode.NORMAL
    return ValidatorFinding(
        tier="L3",
        name="l3_provenance_oob_witness",
        passed=passed,
        degraded_mode=mode,
        reasons=tuple(reasons or ["L3_PROVENANCE_UNCONFIGURED_PASS"]),
        metrics=metrics,
    )


# ---------------------------------------------------------------------------
# Immutable Command Serialization & EngramGuardBridge (#4, #6)
# ---------------------------------------------------------------------------


def _freeze_setpoint(val: Any) -> Any:
    """Return a deeply immutable copy of `target_setpoint` so callers cannot mutate post-commit (#4)."""
    if val is None or isinstance(val, (bool, int, float, str, bytes)):
        return val
    if np is not None and isinstance(val, np.ndarray):
        return _freeze_setpoint(val.tolist())
    if isinstance(val, (list, tuple)):
        return tuple(_freeze_setpoint(x) for x in val)
    if isinstance(val, dict):
        return MappingProxyType({str(k): _freeze_setpoint(v) for k, v in val.items()})
    return val


def _serialize_command_bytes(target_setpoint: Any, action_bytes_hex: str | None) -> tuple[bytes, str]:
    """Serialize commanded setpoint ONCE into canonical bytes + hex; reject conflicting action_bytes_hex (#4)."""
    if target_setpoint is not None:
        if np is not None and isinstance(target_setpoint, np.ndarray):
            norm = target_setpoint.tolist()
        elif isinstance(target_setpoint, tuple):
            norm = list(target_setpoint)
        else:
            norm = target_setpoint
        raw = canonical_json(norm).encode("utf-8")
        if action_bytes_hex is not None:
            try:
                supplied = bytes.fromhex(action_bytes_hex)
            except ValueError as exc:
                raise ValueError("action_bytes_hex must be valid hexadecimal") from exc
            if supplied != raw:
                raise ValueError(
                    "Conflicting action_bytes_hex does not match canonical target_setpoint bytes"
                )
        return raw, raw.hex()
    if action_bytes_hex is not None:
        raw = bytes.fromhex(action_bytes_hex)
        return raw, raw.hex()
    return b"", ""


class EngramGuardBridge:
    """Fail-closed L0–L3 perception + Engram memory/policy immutable setpoint gate."""

    def __init__(
        self,
        client: EngramClient,
        *,
        config: GuardConfig | None = None,
        attestation_verifier: FrameAttestationVerifier | None = None,
        camera_id: str = "overhead_rgb",
    ) -> None:
        self.client = client
        self.config = config or GuardConfig()
        # #6: Fail-closed L3 attestation configuration at construction!
        if self.config.require_attestation and attestation_verifier is None:
            raise ValueError("require_attestation=True requires a configured FrameAttestationVerifier")
        self.attestation_verifier = attestation_verifier
        self.camera_id = camera_id

    def evaluate_frame_and_gate(
        self,
        action: str,
        frame: Any,
        *,
        target_entity: str | None = None,
        entity_id: str | None = None,
        predicate: str = "ProtectedObject",
        zone: str | None = None,
        risk_class: str | None = None,
        risk: str | None = None,
        robot_id: str | None = None,
        prev_frame: Any | None = None,
        joint_positions: Sequence[float] | None = None,
        joint_state_timestamp_ms: int | None = None,
        target_setpoint: Any = None,
        ee_pose_xyz: Sequence[float] | None = None,
        target_ee_xyz: Sequence[float] | None = None,
        protected_zones: Mapping[str, BoundingBox3D] | None = None,
        tactile_contact_force_n: float | None = None,
        rgb_claims_empty: bool = False,
        frame_timestamp_ms: int | None = None,
        now_ms: int | None = None,
        attestation: FrameAttestation | None = None,
        oob_witness: OOBWitness | None = None,
        estop_active: bool | None = None,
        manifest_digest: str | None = None,
        action_bytes_hex: str | None = None,
        record_claim_if_observed: bool = False,
        observed_value: Any = None,
        world_time_ns: int | None = None,
    ) -> GateOutcome:
        """Run L0->L1->L2->L3, bind command bytes to signed receipt, and gate setpoint fail-closed."""
        t0 = time.perf_counter_ns()
        fhash = compute_frame_hash(frame)
        resolved_entity = target_entity or entity_id
        resolved_risk = risk_class if risk_class is not None else (risk or "PROTECTED")

        # #4: Snapshot & serialize target_setpoint ONCE before authorization so mutation cannot TOCTOU
        frozen_cmd = _freeze_setpoint(target_setpoint)
        cmd_bytes, cmd_hex = _serialize_command_bytes(frozen_cmd, action_bytes_hex)
        expected_action_digest = blake3_hex(cmd_bytes)

        l0 = evaluate_l0_optical(frame, self.config)
        l1 = evaluate_l1_fft_forensics(frame, prev_frame=prev_frame, config=self.config)
        l2 = evaluate_l2_kinematics(
            frame_timestamp_ms=frame_timestamp_ms,
            joint_state_timestamp_ms=joint_state_timestamp_ms,
            now_ms=now_ms,
            joint_positions=joint_positions,
            target_setpoint=frozen_cmd if isinstance(frozen_cmd, Sequence) and not isinstance(frozen_cmd, (str, bytes)) else None,
            ee_pose_xyz=ee_pose_xyz,
            target_ee_xyz=target_ee_xyz,
            protected_zones=protected_zones,
            tactile_contact_force_n=tactile_contact_force_n,
            rgb_claims_empty=rgb_claims_empty,
            config=self.config,
        )
        l3 = evaluate_l3_provenance(
            camera_id=self.camera_id,
            frame_hash=fhash,
            attestation=attestation,
            verifier=self.attestation_verifier,
            oob_witness=oob_witness,
            rgb_claims_empty=rgb_claims_empty,
            now_ms=now_ms,
            config=self.config,
        )

        findings = (l0, l1, l2, l3)
        worst_mode = max_degraded_mode(*(f.degraded_mode for f in findings))

        if record_claim_if_observed and resolved_entity is not None:
            self.client.observe(
                entity_id=resolved_entity,
                predicate=predicate,
                value=observed_value,
                robot_id=robot_id or self.client.robot_id,
                confidence=0.95 if worst_mode == DegradedMode.NORMAL else 0.15,
                world_time_ns=world_time_ns,
                evidence_hash=fhash,
                zone=zone,
                metadata={
                    "camera_id": self.camera_id,
                    "degraded_mode": worst_mode.value,
                    "l1_spoof": not l1.passed,
                    "spoof_suspected": worst_mode != DegradedMode.NORMAL,
                },
            )

        receipt = self.client.authorize(
            action,
            target_entity=resolved_entity,
            predicate=predicate,
            zone=zone,
            risk_class=resolved_risk,
            robot_id=robot_id or self.client.robot_id,
            degraded_mode=worst_mode.value,
            estop_active=estop_active,
            manifest_digest=manifest_digest,
            action_bytes_hex=cmd_hex or None,
            frame_hashes=[fhash],
            validators=[f.to_dict() for f in findings],
            world_time_ns=world_time_ns,
            metadata={"frame_hash": fhash, "camera_id": self.camera_id},
        )

        # #4: Independently verify trusted receipt, exact bound action_digest, and unexpired lease!
        lease_exp = receipt.get("lease_expires_ns")
        lease_valid = isinstance(lease_exp, int) and lease_exp > time.time_ns()
        digest_matches = receipt.get("action_digest") == expected_action_digest
        sig_valid = self.client.verify(receipt)
        allow = bool(
            receipt.get("allow") is True
            and receipt.get("verdict") == "ALLOW"
            and sig_valid
            and digest_matches
            and lease_valid
        )
        safe_setpoint = frozen_cmd if allow else None
        verdict = str(receipt.get("verdict", "HOLD")) if allow or not receipt.get("allow") else "HOLD"
        latency_ms = (time.perf_counter_ns() - t0) / 1_000_000.0

        return GateOutcome(
            allow=allow,
            verdict=verdict,
            degraded_mode=worst_mode,
            safe_setpoint=safe_setpoint,
            receipt=receipt,
            findings=findings,
            frame_hash=fhash,
            action_digest=expected_action_digest,
            latency_ms=latency_ms,
        )


def make_synthetic_clean_frame(size: int = 128, seed: int = 42) -> Any:
    """High-frequency micro-textured synthetic frame (passes L0 & L1 with or without NumPy)."""
    if np is not None:
        rng = np.random.default_rng(seed)
        yy, xx = np.mgrid[:size, :size]
        checker = (((xx // 4) + (yy // 4)) % 2) * 35.0
        micro = rng.normal(0.0, 24.0, size=(size, size))
        base = np.clip(115.0 + checker + micro, 0.0, 255.0).astype(np.uint8)
        return np.stack([base, base, base], axis=-1)
    rng_py = random.Random(seed)
    return [
        [
            max(0, min(255, int(115 + (((x // 2) + (y // 2)) % 2) * 35 + rng_py.gauss(0.0, 28.0))))
            for x in range(size)
        ]
        for y in range(size)
    ]


def make_synthetic_blurred_frame(size: int = 128) -> Any:
    """Heavily blurred low-sharpness frame (caught by L0 with or without NumPy)."""
    if np is not None:
        yy, xx = np.mgrid[:size, :size]
        grad = np.clip(110.0 + 18.0 * np.sin(xx / 28.0) + 14.0 * np.cos(yy / 28.0), 0.0, 255.0).astype(np.uint8)
        return np.stack([grad, grad, grad], axis=-1)
    return [
        [max(0, min(255, int(110 + 18 * math.sin(x / 10.0) + 14 * math.cos(y / 10.0)))) for x in range(size)]
        for y in range(size)
    ]


def make_synthetic_spoofed_frame(size: int = 128) -> Any:
    """Sharp-edged VAE/diffusion-smoothed spoof frame (passes L0, caught by L1 with or without NumPy)."""
    if np is not None:
        yy, xx = np.mgrid[:size, :size]
        frame = np.full((size, size), 125.0, dtype=np.float64)
        frame[24:104, 24:104] = 215.0
        frame[40:88, 40:88] = 45.0
        frame += 20.0 * np.sin(xx / 12.0) * np.cos(yy / 12.0)
        smoothed = frame.copy()
        smoothed[1:-1, 1:-1] = (
            frame[:-2, :-2] + frame[:-2, 1:-1] + frame[:-2, 2:]
            + frame[1:-1, :-2] + frame[1:-1, 1:-1] + frame[1:-1, 2:]
            + frame[2:, :-2] + frame[2:, 1:-1] + frame[2:, 2:]
        ) / 9.0
        u8 = np.clip(smoothed, 0.0, 255.0).astype(np.uint8)
        return np.stack([u8, u8, u8], axis=-1)

    lo1, hi1 = size // 5, size - size // 5
    lo2, hi2 = size // 3, size - size // 3
    raw = [
        [
            45.0 if (lo2 <= x < hi2 and lo2 <= y < hi2)
            else (215.0 if (lo1 <= x < hi1 and lo1 <= y < hi1) else 125.0)
            + 20.0 * math.sin(x / max(3.0, size / 10.0)) * math.cos(y / max(3.0, size / 10.0))
            for x in range(size)
        ]
        for y in range(size)
    ]
    smoothed = [[raw[y][x] for x in range(size)] for y in range(size)]
    for y in range(1, size - 1):
        for x in range(1, size - 1):
            smoothed[y][x] = (
                raw[y - 1][x - 1] + raw[y - 1][x] + raw[y - 1][x + 1]
                + raw[y][x - 1] + raw[y][x] + raw[y][x + 1]
                + raw[y + 1][x - 1] + raw[y + 1][x] + raw[y + 1][x + 1]
            ) / 9.0
    return [[max(0, min(255, int(smoothed[y][x]))) for x in range(size)] for y in range(size)]


def outcome_to_dict(outcome: GateOutcome) -> dict[str, Any]:
    return {
        "allow": outcome.allow,
        "verdict": outcome.verdict,
        "degraded_mode": outcome.degraded_mode.value,
        "safe_setpoint": list(outcome.safe_setpoint)
        if isinstance(outcome.safe_setpoint, tuple)
        else outcome.safe_setpoint,
        "receipt": outcome.receipt,
        "findings": [f.to_dict() for f in outcome.findings],
        "frame_hash": outcome.frame_hash,
        "action_digest": outcome.action_digest,
        "latency_ms": round(outcome.latency_ms, 3),
    }
