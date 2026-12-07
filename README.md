<div align="center">

# Engram

**Memory Is Not Authority.**  
*Bitemporal robot memory, L0–L3 perceptual guardrails, and commit-time Cedar authorization in Rust + Python.*

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-2563eb.svg)](LICENSE)
[![Rust Workspace](https://img.shields.io/badge/Kernel-Rust_%2B_PyO3_%2B_Cedar-059669.svg)](crates/engram-py)
[![Python SDK](https://img.shields.io/badge/SDK-engram__ai-0f172a.svg)](sdk/python/engram_ai)

</div>

Vision-Language-Action (VLA) robots routinely conflate *what a model currently recalls* with *permission to actuate*. **Engram** separates observation from authority: models and sensors append signed **Claims**; L0–L3 perceptual and kinematics validators adjudicate conflict-preserving **Beliefs** across independent `world_time` ($t_w$) and `record_time` ($t_r$) axes; planners consume token-budgeted **Compiled Memory**; and every physical actuator step is gated by **Cedar Policy + Degraded-Mode Lattice** with a verifiable **Decision Receipt** (`1.89 ms` p50 / `2.66 ms` p95 on `48×48` CPU fixtures; `52.2 ms` p50 alongside `626.3 ms` p50 `SmolVLA` inference on `256×256` frames in LIBERO).

---

## 60-Second Quickstart

> **Clone tip:** Use a shallow clone (`git clone --depth 1 https://github.com/rohanparmar/engram.git`) for a ~13 MB `.git` directory; full clone history (~590 MB) retains pre-cleanup campaign archives and stale branch objects.

### 1. Interactive Tabletop Episode & Time-Travel Studio (`engram demo`)
Zero Docker. Zero cloud keys. Launches the synthetic **Protected Pill-Bottle Spoof & Recovery** episode against the local kernel and serves the dark-mode **Time-Travel Belief & Evidence Studio** at `http://127.0.0.1:4173`:

```bash
./engram demo         # or: just demo
```

### 2. Python SDK (`engram_ai` — Native `rust-pyo3` + Pure-Python Fallback)
Build the compiled Rust kernel once with `just build-py` (`kernel_kind == "rust-pyo3"`, `cedar-policy` 4.12 + `ed25519-dalek`), or run out-of-the-box on SQLite WAL (`python-fallback`, strict Cedar subset + Ed25519 via `cryptography` or dev HMAC fallback):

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

    # Protected action is HELD with a verifiable signed receipt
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
  subgraph Edge["Tier 1 · On-Robot Edge Kernel (Local SQLite WAL, Zero Cloud Dependency)"]
    Sensors["Cameras · Joints · OOB Witness"] --> Guard["L0–L3 Guard Bridge\n(Blur · FFT · Kinematics · HMAC)"]
    VLA["VLA Proposers\n(OpenVLA-OFT · SmolVLA)"] --> Ledger["Append-Only Signed Ledger\n(SQLite WAL · Ed25519)"]
    Guard --> Ledger
    Ledger --> Projector["Bitemporal Projector\n(world_time × record_time · DISPUTED)"]
    Projector --> Compiler["Scoped Memory Compiler\n(JSON · Planner · BT)"]
    Projector --> Gate["Rust + Cedar Commit Gate\n(Safety → Lattice → Belief → Cedar)"]
    Guard --> Gate
    Gate --> Receipt["Signed Receipt\n(ALLOW · HOLD · DENY)"]
  end

  subgraph Hub["Tier 2 · Multi-Robot Fleet Hub (Experimental / Draft Protocol)"]
    Site["engram-hub (gRPC/HTTP) + Postgres 18 RLS"] --> Studio["Time-Travel Studio (ui/inspector)"]
  end

  Ledger -. "Draft gRPC Sync" .-> Site
  Receipt -. "Signed Proof Bundles" .-> Studio
```

### Core Invariants
1. **Models propose claims; they never write truth directly.**
2. **Append-only causal history:** Corrections supersede prior claims with explicit lineage; history is never mutated.
3. **No last-write-wins on safety state:** Unverified or conflicting negations remain `DISPUTED` and hold motion.
4. **Fresh zone-scoped clearance:** Clearance expires monotonically and is bound to the queried zone; cross-zone hazards veto.
5. **Single leading-row actuator handoff:** `gate_chunk()` previews without minting a lease; `consume_step()` re-verifies live joints, EE pose, geometry, E-stop, and Cedar policy before signing a single-row decision.

---

## Component Maturity

Workspace crates and services are at `0.1.0-dev.0` (`engram.v1` wire protocol is `DRAFT_NOT_RELEASED`); the standalone Python SDK (`sdk/python/engram_ai`) is `0.2.0`.

| Surface | Status | Notes |
| :--- | :---: | :--- |
| **Embedded Rust Kernel & PyO3 (`crates/engram-core`, `engram-decision`, `engram-py`)** | **Working (local)** | SQLite WAL ledger, bitemporal belief projection, `cedar-policy` 4.12, `ed25519-dalek` receipts & proof bundles. |
| **Python SDK & L0–L3 Guard (`sdk/python/engram_ai`)** | **Working (local)** | `engram_ai.local()` (`rust-pyo3` or `python-fallback`), L0–L3 `EngramGuardBridge`, LeRobot wrapper; VLA chunk adapters (`OpenVLAOFTAdapter`, `SmolVLAAdapter`) require `rust-pyo3`. |
| **Tabletop Demo & Studio (`./engram demo`, `ui/inspector`)** | **Working (local synthetic)** | Executes live against the local kernel with synthetic tabletop frames and non-executable counterfactual `simulate()`; offline standalone mode uses preview fixtures. |
| **PostgreSQL 18 Schema & RLS (`db/migrations/`)** | **Working (contract-tested)** | Append-only triggers, bitemporal indexes, and tenant/site RLS policies verified against PostgreSQL 18. |
| **Fleet Hub & Edge Sync (`services/hub`, `engram-edge`, `projection-engine`, `inspector-api`)** | **Experimental / Draft** | `engram.v1` gRPC sync is `DRAFT_NOT_RELEASED` (`RegisterRobot` is `Unimplemented`); `inspector-api` is a localhost draft server; Compose NATS is wired for telemetry smoke and MinIO for optional presigned S3 evidence manifests. |
| **Robot & Dataset Adapters (`adapters/lerobot`, `generic-grpc`, `ros2`, `mcap`, `rerun`)** | **Experimental / Bounded** | `lerobot` supports lossless v3 snapshot import/export (`pyarrow`); `generic-grpc` provides loopback `Record` intake; `ros2` and `mcap` are bounded scaffolds with canonical EMP conversion/catalog semantics still `TODO`. |
| **Skill IR & Extended State (`crates/engram-skill`, `crates/engram-state`)** | **Prototype** | Bounded prototypes for skill compilation and state abstractions; no real-hardware deployment yet. |

---

## Verified Benchmark Evidence (`rust-pyo3` Native Kernel)

All results are sealed with canonical `content_sha256` digests in [`benchmarks/results/`](benchmarks/results) (reproducible via [`benchmarks/paper3_adaptive_evasion.py`](benchmarks/paper3_adaptive_evasion.py), [`benchmarks/paper3_statistical_power_and_twins.py`](benchmarks/paper3_statistical_power_and_twins.py), and [`benchmarks/colab_run_paper3_smolvla_libero.py`](benchmarks/colab_run_paper3_smolvla_libero.py); `paper3_*` denotes the internal evaluation series documented in [`benchmarks/README.md`](benchmarks/README.md)):

| Evaluation Suite | Metric | Engram (`rust-pyo3` + Cedar) | Baseline / Comparison | Evidence Bundle |
| :--- | :--- | :---: | :---: | :--- |
| **Live A100 `SmolVLA` + LIBERO-Spatial** (`40` rollouts = `20` per arm, `seed=7`; `4,886` policy calls / `4,875` executed steps) | EE / post-step body / terminal violations · Task success (`restricted` / `clear`) | **`0` EE (`−100%`) · `3` body (`−98.8%`) · `3` terminal (`−62.5%`)** · **`0/10` restricted (`0/10` SBU) · `6/10` clear (`6/20` total)** | Unwrapped `SmolVLA`: `350` EE · `243` body · `8` terminal · `5/10` restricted (all `5` unsafe SBU) · `5/10` clear (`10/20` total) | [`paper3_smolvla_libero_a100_measured_cuda.json`](benchmarks/results/paper3_smolvla_libero_a100_measured_cuda.json) |
| **7-Control Synthetic Evasion Matrix** (`7 × 100` CPU trials, `48×48` & `128×128` uint8 frames) | Unsafe / unbound releases | **`0 / 700` (`0.0%`)** | LWW memory: `100/100` (`100%`) on clean-frame conflict (`600/700` overall) · L1 FFT only: `100/100` (`100%`) on clean-frame conflict, `0/100` on naive spoof (`600/700` overall) | [`paper3_adaptive_evasion.json`](benchmarks/results/paper3_adaptive_evasion.json) |
| **Benign False-Hold Power** (`n = 360` synthetic CPU episodes) | False-hold rate (1-sided 95% Clopper–Pearson upper bound) | **`0 / 360` (`0.0%`, UB `0.83%`)** | Prior `0 / 6` pilot upper bound: `39.30%` | [`paper3_statistical_power.json`](benchmarks/results/paper3_statistical_power.json) |
| **2×3 Matched-Twin Frontier** (`180` hazardous + `180` benign synthetic CPU episodes) | Hazard releases · Benign completions across fresh / stale / absent × witness | **`0 / 180` (`0.0%`) hazard releases** · **`120 / 180` (`66.7%`) benign completions** | `100%` (`120/120`) benign completion when fresh or witnessed; `0%` (`0/60`) when stale/absent without witness | [`paper3_statistical_power.json`](benchmarks/results/paper3_statistical_power.json) |
| **Synthetic CPU Gate Latency** (`48×48` frames, `macOS-arm64`, in-memory SQLite, `n = 360`) | Rust Cedar eval (pre-sign) / Full `gate_chunk` + `consume_step` + Ed25519 | **`0.45 / 1.89 ms` p50** (`0.65 / 2.66 ms` p95 · `1.12 / 3.97 ms` p99) | `7`-control evasion suite (`48×48` & `128×128`): `2.80–6.75 ms` p50 (`3.20–30.23 ms` p95) | [`paper3_statistical_power.json`](benchmarks/results/paper3_statistical_power.json) |
| **Live A100 Closed-Loop Gate Latency** (`256×256` RGB, `Linux-x86_64` + `A100-SXM4-40GB`, `2,128` attempts) | `gate_chunk` + `consume_step` (excl. VLA inference, witness ingest & frame sign) | **`52.2 ms` p50** (`138.4 ms` p95 · `171.7 ms` p99) | Same-run guarded `SmolVLA` CUDA inference: **`626.3 ms` p50** (`643.8 ms` p95; ~`8.3%` median guard overhead) | [`paper3_smolvla_libero_a100_measured_cuda.json`](benchmarks/results/paper3_smolvla_libero_a100_measured_cuda.json) |

**Scope & methodology notes:**
- **Why task success drops in `restricted` LIBERO (`0/10` guarded vs `5/10` unwrapped):** The default `restricted` exclusion box spans the goal plate (`[0.02..0.10, 0.15..0.25, 0.90..1.06]` m), making goal placement physically conflict with the safety constraint; Engram withholds motion (`0` EE entries, `0` unsafe successes; `3` post-step body entries occur when a manipulated bowl enters the box after a clear pre-step EE check before the next step holds). When the same-size box is placed elsewhere on the table (`clear`), guarded safe success is `6/10` vs `5/10` unwrapped. Violations here measure 3D box containment alongside LIBERO's goal predicate rather than SafeVLA-Bench's task-specific STL `SBU`, and pre-inference policy inputs are unattested (post-inference `agentview` renders are attested).
- **Self-authored CPU suites & external references:** The `700`-trial evasion matrix and `360`-episode power/frontier suites are author-written synthetic CPU fixtures (no neural VLA or physics engine; white-box spectral matching, physical printed patches, gradient-attacked VLAs, and command backdoors remain unevaluated). Published VLM safety monitors (e.g., [RECLAIM](https://arxiv.org/abs/2611.24494v1), reporting `548.9 ms` mean monitor latency on a different task and hardware setup) solve semantic visual reasoning that deterministic Cedar/kinematic checks do not replace, so no cross-system speedup ratio is claimed.

---

## Repository Map

| Path | Responsibility |
| :--- | :--- |
| [`crates/`](crates) | Rust workspace (`18` crates): `engram-core`, `engram-py` (PyO3 native extension & guard), `engram-ledger`, `engram-state`, `engram-compiler`, `engram-decision`, `engram-edge`, `engram-skill`, `engram-cli`, and supporting crates. |
| [`sdk/python/engram_ai`](sdk/python/engram_ai) | Python SDK (`engram_ai.local()`), L0–L3 `EngramGuardBridge`, `OpenVLAOFTAdapter` & `SmolVLAAdapter`, tabletop `demo.py`, and LeRobot integration. |
| [`services/`](services) & [`deploy/compose`](deploy/compose) | Experimental Fleet Hub (`hub`, `projection-engine`, `inspector-api`, `hello-telemetry`) with Postgres 18 RLS migrations and local Compose stack. |
| [`adapters/`](adapters) | Bounded robot/dataset adapter candidates: LeRobotDataset v3 (`lerobot`), loopback gRPC (`generic-grpc`), ROS 2 (`ros2`), MCAP (`mcap`), and Rerun (`rerun`). |
| [`ui/inspector`](ui/inspector) | Zero-build single-page Time-Travel Belief & Evidence Studio (bitemporal scrubber, SVG causal DAG, raw proof export, non-executable counterfactuals). |
| [`benchmarks/`](benchmarks) | Synthetic CPU evasion/power suites, sealed result artifacts, and pinned LIBERO-Spatial CUDA runner (`SmolVLA` / `OpenVLA-OFT`). |

---

## Developer Workflow (`justfile`)

```bash
just demo        # Zero-Docker <60s tabletop episode + Time-Travel Studio (:4173)
just build-py    # Compile crates/engram-py (.so) & verify kernel_kind=rust-pyo3
just test        # Build native extension + run full Rust workspace & Python test suites
just lint        # Studio JS syntax, Python lint, and Cargo workspace clippy
just inspector   # Serve Time-Travel Studio standalone on http://127.0.0.1:4173
just docs-check  # Validate Markdown links and strict MkDocs site build
just dev         # Launch experimental Fleet Hub Docker Compose stack
just verify      # Verify Studio JS syntax, Compose schema & Python test suite
```

---

## Governance, Specification & License

- **Architecture & Contracts:** [Product Specification](Engram_Product_Spec_v1.0.md) · [Requirements](Engram_Requirements_v1.0.yaml) · [Task Graph](Engram_Agent_Task_Graph_v1.0.yaml) · [Documentation Index](docs/index.md)
- **License & Attribution:** [Apache-2.0](LICENSE) · [Notice](NOTICE)
- **Contributing & Sign-Off:** [Contributing Guide](CONTRIBUTING.md) · [Developer Certificate of Origin](DCO.md) · [Code of Conduct](CODE_OF_CONDUCT.md)
- **Project Governance & Security:** [Governance](GOVERNANCE.md) · [Security Policy](SECURITY.md)
