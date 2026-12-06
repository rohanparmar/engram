# Embedded Engram kernel

`_engram_native.NativeKernel(db_path=None, policy_cedar=None, robot_id="robot-default")`
opens an in-memory journal or a private SQLite WAL file. The file holds the
local Ed25519 identity, robot aliases, predicate schemas, signed EMP
observations, corrections, decision receipts and causal proof bundles. Reopen
the same file to verify earlier receipts. The operating-system account that
owns the file installs local policy and supplies sensor inputs.

Build the extension for the interpreter that will import it.

```sh
PYENV_VERSION=3.11.10 PYO3_PYTHON="$(pyenv prefix 3.11.10)/bin/python3" \
  cargo build --release -p engram-py --features extension-module
mkdir -p crates/engram-py/build
cp target/release/lib_engram_native.dylib \
  crates/engram-py/build/_engram_native.cpython-311-darwin.so
PYENV_VERSION=3.11.10 PYTHONPATH=crates/engram-py/build \
  python3 crates/engram-py/tests/live_kernel.py
```

## Observations and memory

Register a local predicate's JSON Schema before appending observations.
`x-engram-max-age-ns` supplies a positive freshness horizon. The default
adjudicator keeps disagreeing active observations disputed. A Cedar-authorized
correction records its actor, reason and superseded event IDs. Historical
queries use independent inclusive world and record horizons. Corrections and
control changes become visible only when both horizons reach their event.
`compile_memory` uses a conservative UTF-8 byte ceiling for its token budget.
It drops values before statuses and returns an error if the statuses alone
exceed the budget.

## Local guard

The default Cedar policy permits low-risk inspection and reading with known
beliefs and allows the local caller to record a correction under an authority
ID. Install an explicit policy for additional actions or a restricted set of
correction authorities. Cedar evaluates `Robot`, `Action` and `Entity` IDs.
Corrections use an `Authority` principal and the `correct_belief` action.
Changing the installed policy invalidates the authority epoch held by older
instances. A human-readable alias and its resolved wire UUID share that epoch
and the same live controls. Cedar receives the installed robot name.

For protected and hazardous decisions, register and observe `EStopActive`
(boolean) and `ManifestDigest` (SHA-256 or BLAKE3 digest) on the configured
robot. These live controls have no zone. In-order sensor measurements
supersede the preceding measurement. The optional `GuardMode` control raises
the requested degraded-mode floor. A newer E-stop applies even when a caller
presents an earlier action time. The kernel also checks current, resolved
target beliefs, frame evidence from their signed lineage, the submitted
action payload, the claimed manifest and lease expiry. The request can carry
the manifest digest in `context.manifest_digest` or `manifest_digest`.
Protected and hazardous leases cap at ten and two seconds respectively.

`verify_receipt` checks the local key and BLAKE3 digest against the
Ed25519 signature. Event verification also checks the canonical EMP wire.
`export_proof_bundle` checks the signed decision, claims digest, belief
snapshot and Cedar source digest before returning the chain. The native
module records authorization decisions locally. Hardware execution and
lease consumption belong to the actuator integration.
