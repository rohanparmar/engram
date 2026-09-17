# Native odometry collector qualification

This is the bounded SW-10 delivery seam for the original C1 navigate/park
profile. It supplies public observations to the existing canonical owner. It
does not activate an operative Cedar policy, decide an Outcome, or complete
the model/browser G1 campaign.

The production exports are in `engram_inspector_api::swarm::driver`:

```rust
NativeOdometryCollector::open(
    binding: GatewayBinding,
    driver: GatewayCredentials,
    sources: Vec<OdometrySource>,
    directory: &Path,
) -> Result<NativeOdometryCollector, MissionError>

collector.poll(
    owner: &mut MissionStore<'_>,
    robot_id: Uuid,
    execution_id: Uuid,
    artifact_root: &Path,
) -> Result<OdometryWindow, MissionError>
```

Each `OdometrySource` contains its registered `robot_id`, exact declared
`sensor_name`, trusted `AuthenticatedActor` session and `DriverReportSource`
signer. The sensor actor has the existing Driver role for observation
admission; it is distinct from the native gateway driver's credential. The
launcher supplies retained source keys, actor IDs, current generation and
the initialized binding. No fixture imports or identity/key factories occur
in production. One to seven distinct robot/source/named-odometry selections
are accepted; the current registered manifest, execution profile and source
policy remain Hub admission requirements.

`OdometryWindow` contains a fresh `GatewaySession` and at most 128 original
observation IDs, ordered by source tick, for the explicitly requested robot
and execution. Ambient samples retain their empty execution correlation.
These are observation IDs, not their enclosing Event IDs. The launcher can
pass them to the existing verifier; the collector cannot award success.

The collector drains recovered originals before its fresh authenticated
Observe. It selects only the declared odometry, preserves the complete native
observation and signs one Event with `source_sequence = sample_time.tick` and
the bound robot/boot tuple. Event `observed_at` and `recorded_at` are the same
once-captured collector receipt UTC. They are not calibrated sensor UTC,
actuation time or a conversion from simulation ticks. Native `SimulationTime`
and CAS preimages remain unchanged.

The first source/robot/boot/tick identity wins even when a subsequent Observe
produces a different native UUID and CAS digest. Exact duplicate polls still
recheck the original's current owner admission and CAS evidence. A changed
binding, source key, corrupt signature, partial file or backward new tick
fails closed. Reopen re-admits original bytes; no durable acknowledgement
index or second canonical state store is introduced.

Report and observation journals share the existing exclusive private file
owner: canonical owned mode-0700 directory; nonblocking/no-follow file opens;
owned mode-0600 regular files without hardlinks; bounded reads and sync on the
validated descriptor. Each journal retains its existing 1 MiB per-file,
64 MiB total and 4096-file hard caps, including its binding file. Creation is
charged before write/sync, including failure. Quota exhaustion stops delivery;
there is no automatic eviction or rotation. The report binding preimage,
producer timestamps and original report retry behavior are unchanged.

The qualification uses actual authored MuJoCo and PostgreSQL with explicitly
synthetic source/policy setup. The actual route admits original STARTED and
COMPLETED reports through the production report driver, records UNKNOWN with
no public observations, and retains resources. Revoking observation INSERT
causes an actual transaction rollback while preserving the signed original.
Removing its actual CAS file refuses recovery before fresh sampling.
Restoring those exact bytes permits recovery; actual stopped odometry then
passes the canonical verifier, clears reservations and rebuilds identically.

A separate authenticated transport fixture replays two unchanged, actual
native Observe replies from the same tick with distinct original IDs/CAS.
Its Hello/session delivery is synthetic. This proves deterministic duplicate
and reopen handling at the public collector seam; it is not native timing,
stepping, LIVE or effect evidence. Its missing-CAS regression first reproduced
an already-admitted duplicate bypass, then passed after current re-admission
was added.

Fixed-source checks passed: the collector suite ran six outer cases in
24.95 seconds (32.388 seconds including Cargo), with an additional actual
cold-process recovery in 219 milliseconds. The child uses the existing
deadline/kill/reap/private-input guard. Its first attempt timed out because
the synchronous test wait stopped the parent's pending PostgreSQL rollback;
running that wait through `spawn_blocking` preserved connection progress.
The original timeout and cleanup evidence remain retained.

The existing report privacy/FIFO/ownership and injected-sync quota suite
passed all four cases in 3.85 seconds (11.574 seconds including Cargo).
The surviving file remained charged at 4096 files; its admitted Event hash
exactly matched its pre-failure bytes, and the later write returned
`ResponseBudgetExceeded`. Scoped Clippy passed in 4.695 seconds; Rustfmt,
Ruff, Python format and diff checks also passed. Earlier interface/compiler,
test-path, idle test-connection, duplicate-CAS, child-timeout and Clippy
failures are retained.

The exact commands, exits, raw outputs, source preimages, native configuration,
canonical Events and original signed observations are in
`tests/swarm/odometry/evidence/collector-review.json.gz` and its companion
manifest. Archive SHA256:
`0201e82a37808d585d57f80803303843e2a6b7517e51896209ba498ddf9ae0ff`.
It contains 483 command receipts, 959 artifacts and 24 fixed source hashes;
private native credentials were checked for exclusion. The original source
baseline is `449134bb79d7e6cbc173222946b08755d92b3857`, the local cherry-pick
of the separately reviewed authenticated Observe helper.

Independent review and combined root `just fmt`, `just lint` and `just test`
are coordinator-owned and were not run for this slice. Full SW-10 sensor
coverage, model-driven G1 and operative policy approval remain open.
