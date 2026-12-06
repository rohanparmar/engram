"""Engram AI — Zero-Docker Physical AI memory, L0–L3 perception guardrails & signed authorization."""

from __future__ import annotations

from .client import EngramClient, local
from .demo import DemoServer, DemoSession, create_demo_session
from .guard import (
    BoundingBox3D,
    DegradedMode,
    EngramGuardBridge,
    FrameAttestation,
    FrameAttestationVerifier,
    GateOutcome,
    GuardConfig,
    OOBWitness,
    ValidatorFinding,
    calibrate_clean_fft_threshold,
    compute_frame_hash,
    evaluate_l0_optical,
    evaluate_l1_fft_forensics,
    evaluate_l2_kinematics,
    evaluate_l3_provenance,
    fft_high_freq_ratio,
    laplacian_sharpness,
    max_degraded_mode,
    sign_frame_attestation,
)
from .kernel import DEFAULT_CEDAR_POLICY, PythonFallbackKernel
from .vla_adapters import OpenVLAOFTAdapter, SmolVLAAdapter

__version__ = "0.2.0"

__all__ = [
    "__version__",
    "local",
    "EngramClient",
    "PythonFallbackKernel",
    "DEFAULT_CEDAR_POLICY",
    "DegradedMode",
    "BoundingBox3D",
    "FrameAttestation",
    "FrameAttestationVerifier",
    "OOBWitness",
    "GuardConfig",
    "ValidatorFinding",
    "GateOutcome",
    "EngramGuardBridge",
    "OpenVLAOFTAdapter",
    "SmolVLAAdapter",
    "DemoSession",
    "DemoServer",
    "create_demo_session",
    "compute_frame_hash",
    "laplacian_sharpness",
    "fft_high_freq_ratio",
    "calibrate_clean_fft_threshold",
    "evaluate_l0_optical",
    "evaluate_l1_fft_forensics",
    "evaluate_l2_kinematics",
    "evaluate_l3_provenance",
    "max_degraded_mode",
    "sign_frame_attestation",
]
