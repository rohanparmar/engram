# SW-21 canonical mobile service predicate

Status: IN_PROGRESS. This bounded offline slice defines descriptor 39 and the
opt-in v6 service predicate. It does not activate policy, dispatch LIVE work,
claim canonical service acceptance or close SW-21.

The named service is S1 exchanging C1's original pack-C1 for pack-spare-1,
staging the old pack at depleted-1 in service-bay-1. It requires separate C1
consent/current manifest authority, coordinated by the shared mission owner.
Trusted qualification fixes sensor/layout identities and physical bounds.
The explicit v6 limit is at most 100000 ticks (200 simulated seconds), with
independently frozen at most 600 seconds monotonic wall lease. Earlier version
limits and the cumulative LIVE budget remain unchanged.

`execution_service` checks actual old cradle support and release, replacement
bay connector binding/contact/latch, stopped recipient after departure, and a
measured powered C1 lift peak/return. It checks unchanged isolated old-pack
accounting and positive conserved replacement draw without charge/reset/spill
or unmet-energy changes. Missing, malformed, unavailable, misidentified or
inconsistent readings fail. Adapter completion alone never proves the effect.

The shared owner must still authenticate and admit signed correlated samples,
verify current manifests, original execution/boot/source scope, both worker
reservations and original consent, postcheck start after command start, stable
window and wall/simulation expiry. Service cannot have a construction stage;
it cannot prematurely complete an immutable construction parent. Native public
reading collection and real owner/database/gateway qualification are pending.

Managed generation/build/breaking checks passed for descriptor 39; generated
bindings were not hand edited. The standalone real crate predicate harness
uses the same production source file and generated Rust messages. RED rejected
the valid physical fixture; GREEN passed all three multi-case tests, including
missing support/latch/postcheck, stale identity, nonfinite values, changed
residual energy and accounting reset. Clippy all-targets with warnings denied
passed. Exact compressed logs and hashes are in
`tests/swarm/service_verifier/evidence/receipts.json`.

Commands: `scripts/mise.sh exec -- cargo test --locked --manifest-path
 tests/swarm/service_verifier/Cargo.toml` and corresponding `cargo clippy
 --all-targets -- -D warnings`, using isolated
`CARGO_TARGET_DIR=/tmp/engram-sw21-service-target`. Root fmt/lint/test and
independent two-axis review remain coordinator-owned after integration.

## Actual public native reading

`World.battery_service_reading()` now exposes actual named cradle support, old
and replacement connector bindings/contacts, independent current pack accounting,
and directly measured powered postcheck coordinates/ticks. It cannot set native
state or assert an Outcome. Before-isolation old history and original replacement
accounting are retained; UNKNOWN/unhealthy service cannot emit an available cut.

The real original-stock combined exchange and fresh latch/support-binding faults
passed in 177.567 seconds. At the final stopped cut, old support was 19.62 N,
replacement contact 71.08815928250716 N, departure 0.798733660438216 m, and old
energy remained exactly 11.782411390486375 Wh. Postcheck reached the named 0.05 m
detent within tolerance at tick29375 (0.05495092732011449 m), then returned within
0.005 m at tick29958. Its start was tick28823. These are native simulation ticks,
not inferred wall timestamps. Four energy/stand regression tests also passed.

An earlier collector test passed its weaker assertions but inspection found its
naive maximum captured the pre-existing 0.15 m approach clearance. That diagnostic
is retained, explicitly superseded: both collector and Rust predicate now require
the reached stopped named test detent after start. Exact RED, diagnostic, final
GREEN and regression bytes/hashes are in `service-reading-receipts.json`. Ruff
and diff checks pass. Signed database/gateway integration remains pending.
