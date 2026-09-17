# Fresh native observation sample

This bounded SW-10 change starts at merged main
`2e3603fc0f289cf5e2e304afbc3ef9c8ba6a3329`. It exposes the existing authenticated
Observe result to the trusted collector:

```rust
GatewayClient::sample_observations(&mut self, binding: &GatewayBinding, robot_id: Uuid)
    -> Result<(GatewaySession, Vec<demo::RobotObservation>), GatewayError>
```

The method makes one Observe request and retains the existing boot, scope,
configuration, epoch, timestep, robot, observation-count, evidence-class and
status-time comparisons. The session carries that reply's native monotonic
clock, tick and dispatch fault. Samples retain their original observation IDs,
sensor fields and evidence hashes. `sample_session` delegates and discards the
samples, so existing admission-clock callers use the same validation. The
transport adds no UTC timestamp, source admission, policy grant or Outcome.
The collector still checks registered sensor/profile bindings, payloads and
public evidence before asking the canonical owner to admit them.

The existing actual native client runner passed all five cases after this
change. The extended case checks four C1 odometry/proximity samples at one
native tick, their original public CAS preimages, and wrong boot, run, epoch,
configuration and timestep refusal. Missing status and an actual uninitialized
host refuse; the session-only API and fresh HTTP clock source still work.
Existing secret/peer, nine hostile-Hello and cancelled-exchange regressions
remain exercised. Hostile replies are synthetic transport fixtures. The native
host uses its declared static transport test recipe, not the authored G1 route.

With the installed locked swarm environment and managed cache configured, run:

```sh
PYTHONPATH="$PWD/python:$PWD/gen/python" .venv/bin/python -B tests/swarm/gateway_client/run.py
```

The packet records the exact offline cache and separate Cargo target variables.
Final native checks passed in 8.368 seconds (five Rust cases: 0.55 seconds),
scoped Inspector library/client-test Clippy in 3.630 seconds and Rust formatting
check in 0.087 seconds. The missing-method compilation red, missing child
Python module-path attempt and 102-line test Clippy failure are retained. The
first formatting command used edition 2024; edition 2021 was applied before
both successful native runs. The final test correction only names the artifact
directory and does not change assertions.

The [429-entry packet](evidence/observation-sample-20260917.tar.gz), SHA256
`67833b0d27ef4000c0db6863e077dbb25a4352c95ed7a071512e0836c20ba59a`,
contains twelve command receipts, per-command source copies, 27 final source
hashes, two original initialized configurations and two public sample batches
with eight CAS preimages. All 428 payload hashes were reopened and verified;
the remaining entry is the [manifest](evidence/observation-sample-manifest.json).
Private credential descriptors, authentication frames, journals and checkpoints
are excluded. Four retained synthetic client secrets were checked absent.

Root `just fmt`, `just lint` and `just test`, independent review and collector
integration remain coordinator-owned. This proves a native transport component;
it does not qualify canonical verification, the authored route, G1/LIVE or the
full sensor suite. No motion command, model call or operative policy was activated.
