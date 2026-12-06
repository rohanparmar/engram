# Engram

> **SQLite + Git Blame + Runtime Guardrails for Robot Memory.**  
> *One memory. Any robot. Every belief and physical action cryptographically traceable.*

Engram is the open bitemporal memory, perceptual guardrail, memory-compilation, and commit-time authorization engine for Physical AI. Models and sensors propose **Claims**; L0–L3 perceptual & physics validators adjudicate defeasible **Beliefs** across independent `world_time` and `record_time` axes; planners receive token-budgeted **Compiled Memory**; and every physical action is gated by **Cedar Policy + Degraded-Mode Lattice** with a cryptographically signed **Decision Receipt** in `<8 ms`.

---

## 60-Second Time-to-Magic (`engram demo`)

No Docker. No PostgreSQL setup. No cloud keys. Run the interactive multi-robot tabletop episode and **Time-Travel Studio** in one command:

```bash
./engram demo
# Opens http://127.0.0.1:4173 (or run `just demo`)
```

What happens in the 25-second **Protected Pill-Bottle Spoof & Recovery** episode:
1. **`t = 0s` (`Observe`):** `yam-arm-01` observes a protected medication bottle (`pill_bottle_01`) in `zone_b` with clean L0–L3 camera attestation → Belief `ProtectedObject = true` (`KNOWN`).
2. **`t = 8s` (`L1 Spoof → HOLD`):** An AI-doctored camera frame falsely claims `zone_b` is empty. Engram's **L1 FFT spectral forensics** trips `ABSTAIN_PROTECTED`, preserves the conflict (`DISPUTED` — never last-write-wins), and blocks `wipe_zone_b` with a signed **`HOLD`** receipt in `<5 ms`.
3. **`t = 15s` (`Witness & Non-Destructive Correction`):** `yam-arm-02` and an authorized operator witness manual relocation to a locked cabinet and append a signed `correct_belief` event (preserving prior claims in `record_time` history).
4. **`t = 21s` (`Verified ALLOW`):** `yam-arm-02` re-evaluates `wipe_zone_b` → Belief is `KNOWN (false)`, L0–L3 guardrails are `NORMAL`, Cedar permits → signed **`ALLOW`** receipt with bounded execution lease.

---

## Verified Python Quickstart (`engram_ai` — Rust PyO3 & Python Fallback)

Build the native Rust PyO3 kernel with `just build-py` (`kernel_kind == "rust-pyo3"`), or run out-of-the-box with the zero-dependency SQLite WAL fallback (`kernel_kind == "python-fallback"`). The exact code below runs identically on both backends:

```python
import engram_ai

POLICY = (
    'permit(principal == Robot::"yam-arm-01", action == Action::"wipe_zone_b", resource);'
    'permit(principal == Authority::"op_alice", action == Action::"correct_belief", resource);'
)
MANIFEST = "a" * 64
FRAME = "b" * 64

mem = engram_ai.local(policy_cedar=POLICY, robot_id="yam-arm-01")  # rust-pyo3 or python-fallback
mem.register_predicate("ProtectedObject", {"type": "boolean"})
mem.set_estop(False)
mem.set_manifest(MANIFEST)

# 1. Disputed observations preserve conflict (never last-write-wins)
mem.observe("pill_bottle_01", "ProtectedObject", True, evidence_hash=FRAME, zone="zone_b")
mem.observe("pill_bottle_01", "ProtectedObject", False, evidence_hash=FRAME, zone="zone_b")
ctx = mem.compile_memory("wipe_tabletop", ["pill_bottle_01"], budget=256)

# 2. Protected physical action is HELD (<8 ms p95) with a verifiable cryptographic receipt
hold = mem.authorize(
    "wipe_zone_b", target_entity="pill_bottle_01", predicate="ProtectedObject",
    zone="zone_b", risk_class="PROTECTED", estop_active=False,
    frame_hashes=[FRAME], manifest_digest=MANIFEST, action_bytes_hex="01020304",
)
assert hold["verdict"] == "HOLD" and mem.verify(hold)

# 3. Authorized operator appends signed non-destructive correction -> ALLOW
mem.correct("pill_bottle_01", "ProtectedObject", False, authority_id="op_alice", reason="Moved to cabinet")
allow = mem.authorize(
    "wipe_zone_b", target_entity="pill_bottle_01", predicate="ProtectedObject",
    zone="zone_b", risk_class="PROTECTED", estop_active=False,
    frame_hashes=[FRAME], manifest_digest=MANIFEST, action_bytes_hex="01020304",
)
assert allow["verdict"] == "ALLOW" and mem.verify(allow)
```

---

## Unified Two-Tier Architecture

```mermaid
flowchart LR
  subgraph Tier1["Tier 1 · On-Robot Edge Kernel (<8 ms p95, Zero Cloud Dependency)"]
    Sensors["Cameras · Joint State · OOB Witness"] --> Guard["L0-L3 Perceptual & Physics Guard\n(Blur · FFT Spoof · Kinematics · HMAC)"]
    VLA["VLM / VLA Proposers"] --> Ledger["Append-Only Signed Event Ledger\n(SQLite WAL / Edge Outbox)"]
    Guard --> Ledger
    Ledger --> Projector["Bitemporal Belief Projector\n(world_time × record_time · Conflict-Preserving)"]
    Projector --> Compiler["Scoped Memory Compiler\n(JSON · Planner Text · BT Blackboard)"]
    Projector --> Gate["Commit-Time Action Gate\n(Safety → Degraded Lattice → Belief → Cedar)"]
    Guard --> Gate
    Gate --> Receipt["Signed Decision Receipt\n(ALLOW · HOLD · DENY)"]
  end

  subgraph Tier2["Tier 2 · Multi-Robot Fleet Hub (Optional Site Sync)"]
    Hub["engram-hub (gRPC + HTTP)"]
    PG["PostgreSQL 18 + RLS + Unix Socket"]
    FleetProj["engram-projection-engine"]
    Studio["Time-Travel Belief & Evidence Studio"]
    Hub --> PG
    PG <--> FleetProj
    PG --> Studio
  end

  Ledger -. "Async gRPC Synchronize" .-> Hub
  Receipt -. "Raw Signed Proof Bundles" .-> Studio
```

---

## Time-Travel Belief & Evidence Studio (`ui/inspector/`)

Engram ships a zero-build, single-page dark-mode debugger ([`ui/inspector/index.html`](ui/inspector/index.html)) connecting to `./engram demo` (`/api/v1/*`) and Fleet Hub (`services/inspector-api`):

- **Origin-Bound Session Security:** `/healthz` probes never transmit bearer capabilities; capabilities are bound strictly to the user's explicit API origin and sent only to the route that requires them, while loopback demo mutations use per-session `X-Engram-Demo-Token`.
- **Dual-Axis Bitemporal Scrubber:** Scrub `world_time` ($t_w$) and `record_time` ($t_r$) synchronously or independently to audit sync lag, late arrivals, and retroactive corrections.
- **Multimodal Evidence & L0–L3 Telemetry:** View synchronized camera frames alongside L0 (optical/blur), L1 (FFT spectral spoof), L2 (kinematics/freshness), and L3 (HMAC attestation & OOB witness) badges and frame digests.
- **Interactive SVG Causal DAG & Exact Raw Proof Export:** Inspect `Claims → L0–L3 Guard → Belief Cut → Cedar Policy → Commit Gate` and export un-reserialized raw signed Proof Bundle JSON bytes only when cryptographic verification succeeds.
- **Non-Executable Counterfactual Simulation:** Test alternative Cedar policies or degraded modes (`NORMAL`, `CAUTION`, `ABSTAIN_PROTECTED`, `FAIL_CLOSED`) via non-executable simulation (`SIMULATION — NON-EXECUTABLE`, never minting live execution leases).

---

## Core Invariants

1. **Models propose claims; they never write truth directly.**
2. **Append-only causal history:** Corrections supersede prior claims with explicit lineage; history is never overwritten.
3. **No last-write-wins on safety state:** Unverified or spoof-flagged negations become `DISPUTED` and hold protected motion.
4. **Truth is separate from permission:** Knowing where an object is never grants authority to manipulate it.
5. **Deterministic policy outranks probabilistic confidence:** `FAIL_CLOSED`, `ABSTAIN_PROTECTED`, and Cedar `forbid` rules always win.
6. **Every consequential decision is replayable and cryptographically verifiable.**

---

## Repository Map

### Rust Core & Fleet Services (`crates/`, `services/`)
- [`crates/engram-core`](crates/engram-core) — Canonical EMP envelopes, cryptographic hashing, schema & admission contracts.
- [`crates/engram-py`](crates/engram-py) — Compiled PyO3 `_engram_native.NativeKernel` (`rust-pyo3`, `<1 ms` CPU gating).
- [`crates/engram-ledger`](crates/engram-ledger) & [`crates/engram-edge`](crates/engram-edge) — Edge SQLite event ledger, `engramd` daemon, outbox queue, degraded-mode lattice, and gRPC sync client.
- [`crates/engram-state`](crates/engram-state) & [`services/projection-engine`](services/projection-engine) — Deterministic bitemporal Claim-to-Belief adjudication and Postgres rebuild engine.
- [`crates/engram-compiler`](crates/engram-compiler) & [`crates/engram-query`](crates/engram-query) — Scoped query planner and multi-view memory compiler (`Structured`, `PlannerText`, `BehaviorTree`).
- [`crates/engram-decision`](crates/engram-decision) & [`crates/engram-skill`](crates/engram-skill) — Commit-time safety/policy/authority gate and cross-embodiment Skill IR.
- [`crates/engram-cli`](crates/engram-cli) — Unified `engram` CLI (`ingest`, `event verify`, `replay`, `rebuild beliefs verify`, `correct memory`, `demo`, `version`).
- [`services/hub`](services/hub) & [`services/inspector-api`](services/inspector-api) — Multi-robot site ingestion and Inspector HTTP API.

### Python SDK, Guardrails & Robotics Integrations (`sdk/`, `adapters/`)
- [`sdk/python/engram_ai`](sdk/python/engram_ai) — Zero-Docker Python SDK (`engram_ai.local()`), L0–L3 `EngramGuardBridge` (`guard.py`), `<60s` tabletop demo server (`demo.py`), and LeRobot VLA wrapper (`integrations/lerobot.py`).
- [`adapters/ros2`](adapters/ros2) — ROS 2 sensor/TF/action-gate bridge (`engram_ros_bridge.py` + `engram_ros` C++ lifecycle intake).
- [`adapters/lerobot`](adapters/lerobot) & [`adapters/mcap`](adapters/mcap) — Lossless LeRobotDataset v3 and MCAP evidence indexing adapters.
- [`ui/inspector`](ui/inspector) — Single-Page Time-Travel Belief & Evidence Studio.
- [`deploy/compose`](deploy/compose) — Multi-service Fleet Hub Docker Compose stack (`Postgres 18` over shared Unix socket, `NATS JetStream`, `MinIO`, `OTel`, `hub`, `projection-engine`, `edge`, `inspector-api`, `inspector-ui`).

> **Note on Generated Protobufs:** Rust, Python, and TypeScript bindings live in `gen/{rust,python,typescript}`. C++ bindings (`gen/cpp/`) are gitignored to keep clones lean and generated on demand via `just proto-check` / `buf generate`.

---

## Developer Workflow (`justfile`)

```bash
just demo        # Run zero-Docker <60s tabletop demo + Time-Travel Studio (:4173)
just build-py    # Compile PyO3 _engram_native (.so) & verify kernel_kind=rust-pyo3
just test        # Run full Cargo workspace tests + Python SDK/Guardrail suite
just test-py     # Run engram_ai SDK, L0-L3 guard, ROS 2 & LeRobot tests
just test-rust   # Run full Cargo workspace test suite
just lint        # Check Studio JS syntax, Python SDK & workspace Rust clippy
just build       # Compile Rust CLI, Hub, Inspector API & Edge binaries
just inspector   # Serve Time-Travel Studio standalone on http://127.0.0.1:4173
just dev         # Launch full Fleet Hub Docker Compose stack
just verify      # Verify Studio JS syntax, Compose schema & Python test suite
```

## License

Apache-2.0 — see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
