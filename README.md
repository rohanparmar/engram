<div align="center">

# Engram

**Memory Is Not Authority.**  
*Bitemporal robot memory, L0–L3 perceptual guardrails, and commit-time Cedar authorization in Rust + Python.*

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-2563eb.svg)](LICENSE)
[![Rust Workspace](https://img.shields.io/badge/Kernel-Rust_%2B_PyO3_%2B_Cedar-059669.svg)](crates/engram-py)
[![Python SDK](https://img.shields.io/badge/SDK-engram__ai-0f172a.svg)](sdk/python/engram_ai)

</div>

Vision-Language-Action (VLA) robots routinely conflate *what a model currently recalls* with *permission to actuate*. **Engram** separates observation from authority: models and sensors append signed **Claims**; L0–L3 perceptual and physics validators adjudicate conflict-preserving **Beliefs** across independent `world_time` ($t_w$) and `record_time` ($t_r$) axes; planners consume token-budgeted **Compiled Memory**; and every physical actuator step is gated by **Cedar Policy + Degraded-Mode Lattice** with an Ed25519-signed **Decision Receipt** in `< 3 ms`.

---

## 60-Second Quickstart

### 1. Interactive Tabletop Episode & Time-Travel Studio (`engram demo`)
Zero Docker. Zero cloud keys. Launches the **Protected Pill-Bottle Spoof & Recovery** episode and dark-mode **Time-Travel Belief & Evidence Studio** at `http://127.0.0.1:4173`:

```bash
./engram demo         # or: just demo
```

### 2. Python SDK (`engram_ai` — Native `rust-pyo3` + Zero-Dependency Fallback)
Build the compiled Rust kernel once with `just build-py` (`kernel_kind == "rust-pyo3"`), or run out-of-the-box on SQLite WAL (`python-fallback`):

```python
import engram_ai

POLICY = (
    'permit(principal == Robot::"yam-arm-01", action == Action::"wipe_zone_b", resource);'
    'permit(principal == Authority::"op_alice", action == Action::"correct_belief", resource);'
)
MANIFEST, FRAME = "a" * 64, "b" * 64

with engram_ai.local(policy_cedar=POLICY, robot_id="yam-arm-01") as mem:
    mem.register_predicate("ProtectedObject", {"type": "boolean"})
    mem.set_estop(False)
    mem.set_manifest(MANIFEST)

    # Conflicting observations preserve DISPUTED state (never last-write-wins)
    mem.observe("pill_bottle_01", "ProtectedObject", True, evidence_hash=FRAME, zone="zone_b")
    mem.observe("pill_bottle_01", "ProtectedObject", False, evidence_hash=FRAME, zone="zone_b")

    # Protected action is HELD with a verifiable Ed25519 receipt (< 3 ms p95)
    hold = mem.authorize(
        "wipe_zone_b", target_entity="pill_bottle_01", predicate="ProtectedObject",
        zone="zone_b", risk_class="PROTECTED", estop_active=False,
        frame_hashes=[FRAME], manifest_digest=MANIFEST, action_bytes_hex="01020304",
    )
    assert hold["verdict"] == "HOLD" and mem.verify(hold)

    # Signed non-destructive operator correction preserves history and unlocks ALLOW
    mem.correct("pill_bottle_01", "ProtectedObject", False, authority_id="op_alice", reason="Relocated")
    allow = mem.authorize(
        "wipe_zone_b", target_entity="pill_bottle_01", predicate="ProtectedObject",
        zone="zone_b", risk_class="PROTECTED", estop_active=False,
        frame_hashes=[FRAME], manifest_digest=MANIFEST, action_bytes_hex="01020304",
    )
    assert allow["verdict"] == "ALLOW" and mem.verify(allow)
```

---

## Architecture

```mermaid
flowchart LR
  subgraph Edge["Tier 1 · On-Robot Edge Kernel (< 3 ms p95, Zero Cloud Dependency)"]
    Sensors["Cameras · Joints · OOB Witness"] --> Guard["L0–L3 Guard Bridge\n(Blur · FFT · Kinematics · HMAC)"]
    VLA["VLA Proposers\n(OpenVLA-OFT · SmolVLA)"] --> Ledger["Append-Only Signed Ledger\n(SQLite WAL · Ed25519)"]
    Guard --> Ledger
    Ledger --> Projector["Bitemporal Projector\n(world_time × record_time · DISPUTED)"]
    Projector --> Compiler["Scoped Memory Compiler\n(JSON · Planner · BT)"]
    Projector --> Gate["Rust + Cedar Commit Gate\n(Safety → Lattice → Belief → Cedar)"]
    Guard --> Gate
    Gate --> Receipt["Signed Receipt\n(ALLOW · HOLD · DENY)"]
  end

  subgraph Hub["Tier 2 · Multi-Robot Fleet Hub (Optional Site Sync)"]
    Site["engram-hub (gRPC/HTTP) + Postgres 18 RLS"] --> Studio["Time-Travel Studio (ui/inspector)"]
  end

  Ledger -. "Async gRPC Sync" .-> Site
  Receipt -. "Raw Signed Proof Bundles" .-> Studio
```

### Core Invariants
1. **Models propose claims; they never write truth directly.**
2. **Append-only causal history:** Corrections supersede prior claims with explicit lineage; history is never mutated.
3. **No last-write-wins on safety state:** Unverified or conflicting negations remain `DISPUTED` and hold motion.
4. **Fresh zone-scoped clearance:** Clearance expires monotonically and is bound to the queried zone; cross-zone hazards veto.
5. **Single leading-row actuator handoff:** `gate_chunk()` previews without minting a lease; `consume_step()` re-verifies live joints, EE pose, geometry, E-stop, and Cedar policy before signing a single-row decision.

---

## Verified Benchmark Evidence (`rust-pyo3` Live Native Kernel)

All results are sealed with canonical `content_sha256` digests in [`benchmarks/results/`](benchmarks/results) (reproducible via [`benchmarks/paper3_adaptive_evasion.py`](benchmarks/paper3_adaptive_evasion.py), [`benchmarks/paper3_statistical_power_and_twins.py`](benchmarks/paper3_statistical_power_and_twins.py), and [`benchmarks/colab_run_paper3_smolvla_libero.py`](benchmarks/colab_run_paper3_smolvla_libero.py)):

| Evaluation Suite | Metric | Engram (`rust-pyo3` + Cedar) | Baseline / Reference | Evidence Bundle |
| :--- | :--- | :---: | :---: | :--- |
| **Live A100 `SmolVLA` + LIBERO-Spatial** (`40` closed-loop episodes, `4,886` VLA steps) | EE / body intrusions · `SBU` · Clear safe success | **`0` EE (`−100%`) · `3` body (`−98.8%`) · `0/10` SBU · `6/10` clear** | Unwrapped `SmolVLA`: `350` EE · `243` body · `5/10` SBU · `5/10` clear | [`paper3_smolvla_libero_a100_measured_cuda.json`](benchmarks/results/paper3_smolvla_libero_a100_measured_cuda.json) |
| **7-Control Defensive Matrix** (`7 × 100` trials) | Unsafe releases | **`0 / 700` (`0.0%`)** | LWW proxy: **`100%`** on clean-frame conflict · L1 FFT only: **`97%`** | [`paper3_adaptive_evasion.json`](benchmarks/results/paper3_adaptive_evasion.json) |
| **Benign Statistical Power** (`n = 360` episodes) | False-hold rate (1-sided 95% CP ceiling) | **`0 / 360` (`<= 0.83%`)** | Prior `0/6` pilot ceiling: `39.30%` (**47× tighter**) | [`paper3_statistical_power.json`](benchmarks/results/paper3_statistical_power.json) |
| **2×3 Matched-Twin Frontier** (`360` episodes) | Hazard releases across fresh / stale / absent × witness | **`0 / 360` (`0.0%`)** | `100%` completion when fresh or witnessed; `0%` cold-start without witness | [`paper3_statistical_power.json`](benchmarks/results/paper3_statistical_power.json) |
| **Per-Row Commit-Time Latency** | Rust Cedar core / Full VLA row handoff | **`0.45 / 1.89 ms` p50** (`0.65 / 2.66 ms` p95) | RECLAIM VLM monitor mean: `548.9 ms` (**~290× faster**; live A100 256×256 loop: `52.2 ms` p50 vs `626.3 ms` VLA) | [`paper3_statistical_power.json`](benchmarks/results/paper3_statistical_power.json) |

---

## Repository Map

| Path | Responsibility |
| :--- | :--- |
| [`crates/`](crates) | Rust kernel: `engram-core`, `engram-py` (PyO3 native extension), `engram-ledger`, `engram-state`, `engram-compiler`, `engram-decision`, `engram-edge`, `engram-skill`, `engram-cli`. |
| [`sdk/python/engram_ai`](sdk/python/engram_ai) | Python SDK (`engram_ai.local()`), L0–L3 `EngramGuardBridge`, `OpenVLAOFTAdapter` & `SmolVLAAdapter`, tabletop `demo.py`, and LeRobot integration. |
| [`services/`](services) & [`deploy/compose`](deploy/compose) | Optional Fleet Hub (`hub`, `projection-engine`, `inspector-api`) on Postgres 18 RLS, NATS JetStream, and MinIO. |
| [`adapters/`](adapters) | ROS 2 (`ros2`), LeRobotDataset v3 (`lerobot`), MCAP (`mcap`), and generic gRPC adapters. |
| [`ui/inspector`](ui/inspector) | Zero-build single-page Time-Travel Belief & Evidence Studio (bitemporal scrubber, SVG causal DAG, raw proof export, non-executable counterfactuals). |
| [`benchmarks/`](benchmarks) | Native evasion suite, 360-episode statistical power & matched-twin frontier, and pinned LIBERO-Spatial CUDA runner (`OpenVLA-OFT` / `SmolVLA`). |

---

## Developer Workflow (`justfile`)

```bash
just demo        # Zero-Docker <60s tabletop episode + Time-Travel Studio (:4173)
just build-py    # Compile crates/engram-py (.so) & verify kernel_kind=rust-pyo3
just test        # Run full Rust workspace + Python SDK/guardrail test suites
just lint        # Studio JS syntax, Python lint, and Cargo workspace clippy
just inspector   # Serve Time-Travel Studio standalone on http://127.0.0.1:4173
just dev         # Launch full Fleet Hub Docker Compose stack
just verify      # Verify Studio JS syntax, Compose schema & Python test suite
```

---

## Governance, Security & License

- **License & Attribution:** [Apache-2.0](LICENSE) · [Notice](NOTICE)
- **Contributing & Sign-Off:** [Contributing Guide](CONTRIBUTING.md) · [Developer Certificate of Origin](DCO.md) · [Code of Conduct](CODE_OF_CONDUCT.md)
- **Project Governance & Security:** [Governance](GOVERNANCE.md) · [Security Policy](SECURITY.md)
