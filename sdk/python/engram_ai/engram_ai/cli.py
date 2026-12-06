"""CLI entry point for `engram-py` / `python -m engram_ai` (`demo`, `verify`, `bench`)."""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

from .client import local
from .demo import DEMO_MANIFEST_DIGEST, main as demo_main
from .guard import (
    EngramGuardBridge,
    FrameAttestationVerifier,
    GuardConfig,
    compute_frame_hash,
    make_synthetic_clean_frame,
    sign_frame_attestation,
)

BENCH_POLICY = (
    'permit(principal, action == Action::"pick_mug", resource) '
    'when { context.degraded_mode == "NORMAL" && context.estop_active == false };\n'
    'permit(principal is Authority, action == Action::"correct_belief", resource);'
)


def _cmd_bench(iterations: int, backend: str) -> int:
    key = b"engram-bench-camera-key-32-bytes"
    verifier = FrameAttestationVerifier({"overhead_rgb": key}, max_skew_ms=60_000)
    frame = make_synthetic_clean_frame(size=128, seed=7)
    frame_hash = compute_frame_hash(frame)
    with local(robot_id="yam-arm-01", policy_cedar=BENCH_POLICY, backend=backend) as mem:
        mem.register_predicate("ProtectedObject", {"type": "boolean"})
        mem.set_estop(False)
        mem.set_guard_mode("NORMAL")
        mem.set_manifest(DEMO_MANIFEST_DIGEST)
        mem.observe(
            "coffee_mug_01",
            "ProtectedObject",
            False,
            zone="zone_a",
            evidence_hash=frame_hash,
        )
        bridge = EngramGuardBridge(
            mem,
            config=GuardConfig(require_attestation=True),
            attestation_verifier=verifier,
            camera_id="overhead_rgb",
        )

        latencies_ms: list[float] = []
        for i in range(1, iterations + 1):
            now_ns = time.time_ns()
            now_ms = now_ns // 1_000_000
            att = sign_frame_attestation(
                "overhead_rgb", frame, frame_seq=i, timestamp_ms=now_ms, secret_key=key
            )
            out = bridge.evaluate_frame_and_gate(
                "pick_mug",
                frame,
                target_entity="coffee_mug_01",
                zone="zone_a",
                risk_class="PROTECTED",
                joint_positions=[0.05, 0.15, 0.25],
                joint_state_timestamp_ms=now_ms,
                target_setpoint=[0.1, 0.2, 0.3],
                frame_timestamp_ms=now_ms,
                now_ms=now_ms,
                attestation=att,
                estop_active=False,
                manifest_digest=DEMO_MANIFEST_DIGEST,
                world_time_ns=now_ns,
            )
            if not out.allow:
                raise RuntimeError(f"Benchmark iteration {i} unexpectedly held: {out.receipt.get('reasons')}")
            latencies_ms.append(out.latency_ms)

        latencies_ms.sort()
        n = len(latencies_ms)
        p50 = latencies_ms[int(0.50 * (n - 1))]
        p95 = latencies_ms[int(0.95 * (n - 1))]
        p99 = latencies_ms[int(0.99 * (n - 1))]
        report = {
            "kernel": mem.kernel_kind,
            "iterations": iterations,
            "p50_ms": round(p50, 3),
            "p95_ms": round(p95, 3),
            "p99_ms": round(p99, 3),
            "sla_p95_under_8ms": p95 < 8.0,
        }
        print(json.dumps(report, indent=2))
        return 0 if p95 < 8.0 else 1


def _cmd_verify(receipt_path: Path, db_path: Path | None) -> int:
    raw = receipt_path.read_text(encoding="utf-8")
    with local(db_path=db_path) as mem:
        ok = mem.verify(raw)
        print(json.dumps({"path": str(receipt_path), "verified": ok, "kernel": mem.kernel_kind}))
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="engram-py",
        description="Engram embedded Physical AI memory, guardrails, and authorization CLI.",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    p_demo = sub.add_parser("demo", help="Launch zero-Docker tabletop demo & Time-Travel Studio.")
    p_demo.add_argument("--host", default="127.0.0.1")
    p_demo.add_argument("--port", type=int, default=4173)
    p_demo.add_argument("--ui-dir", type=Path, default=None)
    p_demo.add_argument("--no-browser", action="store_true")
    p_demo.add_argument("--once", action="store_true")

    p_verify = sub.add_parser("verify", help="Verify a signed Engram DecisionReceipt JSON file.")
    p_verify.add_argument("receipt", type=Path)
    p_verify.add_argument("--db", type=Path, default=None)

    p_bench = sub.add_parser("bench", help="Benchmark L0-L3 guard + authorization CPU latency.")
    p_bench.add_argument("--iterations", type=int, default=100)
    p_bench.add_argument("--backend", choices=("auto", "python", "rust"), default="auto")

    args = parser.parse_args(argv)
    if args.command == "demo":
        forwarded = ["--host", args.host, "--port", str(args.port)]
        if args.ui_dir is not None:
            forwarded += ["--ui-dir", str(args.ui_dir)]
        if args.no_browser:
            forwarded.append("--no-browser")
        if args.once:
            forwarded.append("--once")
        return demo_main(forwarded)
    if args.command == "verify":
        return _cmd_verify(args.receipt, args.db)
    if args.command == "bench":
        return _cmd_bench(args.iterations, args.backend)
    return 2


if __name__ == "__main__":
    sys.exit(main())
