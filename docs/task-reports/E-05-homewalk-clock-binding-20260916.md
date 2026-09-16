# E-05: original acquisition clock binding and epoch refusal

Status: IN_PROGRESS; bounded implementation checkpoint, not E-05 or joint
LOOP-A/B acceptance. Base `09b8c0c53069e9cc9315429ff124c9ba33a797ad`; branch
`task/E-05-homewalk-qualified-observations-20260916`.

## Assigned scope and source of truth

The user assigned the missing producer-to-persistent-memory path and specifically
required original acquisition lineage, source clock uncertainty, qualified
observation composition and current authorization. This bounded assignment is
the dependency-order exception in `AGENTS.md`; it does not mark the original
campaign or canonical graph tasks DONE.

Relevant campaign work is C-03 (explicit quality/freshness profiles), E-05
(timestamp/geometry/independent-root/identity validators), E-06 (observed time
and independent usual-location history), and E-07 (authorized structured reads).
Their original records remain in
`docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`. Canonical M5-003
requires UNKNOWN rather than fabricated precision. Product Spec section 4's
separate times and FR-CLM-002/003, FR-VAL-001/002/003 remain binding. Existing
local campaign and personal consent approvals are recorded in
`docs/campaigns/persistent-memory/APPROVALS.md`.

## Implementation and diagnosis

The core decoder independently consumes the pinned Homewalk two-anchor clock
wire, preserves exact bytes, verifies matching tuples/receipts and performs
checked integer interpolation with conservative uncertainty propagation. The
closed capture correspondence preserves both the iPhone `clock:` namespace and
native canonical clock identity; a declared match does not establish accuracy.
The [clock contract](../../specs/homewalk-demo/v1/native-clock-binding.md) records
the exact interface, schemas, ceilings, errors and additional conservative gates.

The actual retained measurement owner previously compared selected MCAP log
numbers directly with an admitted SERVICE's UTC assertion. Its regression uses
the existing public qualification operation with real disposable PostgreSQL and
the synthetic MCAP fixture. It failed at the assertion that a numeric equality
must still retain `CLOCK_INPUT_UNAVAILABLE`. The fix removes that unjustified
epoch comparison and withholds `OBSERVATION_FRESH` without source-to-UTC
correlation. Independent declared geometry checks remain separate diagnostics.

No new startup/HTTP/SDK operation, native installation selection, Claim or
Belief effect is introduced. The native/profile/model UNKNOWN reasons remain;
positive qualified observation composition is still implementation work.

## Evidence and commands

Local development receipts are under
`/Users/rohanparmar/Documents/Codex/engram-validation-20260916/observation-owner/`.
They identify the command, terminal status and elapsed time, but the early
development runs do not attest a clean source commit.

- `01-native-clock-red`: expected missing module; `02-native-clock-green`:
  one public-seam case passed.
- `03-native-session-red` / `04-native-session-green`: exact retained session
  correlation, two cases passed.
- `05-native-source-binding-red` / `06-native-source-binding-green`: exact
  acquisition bytes rather than semantically equivalent reencoding, three passed.
- `07-native-clock-negatives`: nine clock, nine existing header and sixteen
  existing inventory cases passed.
- `08-capture-clock-red` / `09-capture-clock-green`: explicit capture/native
  correspondence, ten clock cases passed.
- `10-capture-clock-negatives`: fourteen clock, nine header and sixteen inventory
  cases passed. Includes absent/unbounded/understated uncertainty, overflow,
  wraps, source/segment/receipt substitution and exact configuration pins.
- `11-native-clock-clippy` caught `format_collect`; the production/test hex
  helpers were corrected. `12-native-clock-clippy` passed
  `cargo clippy --locked -p engram-core --all-targets -- -D warnings`.
- `13-capture-clock-schema`: three Python schema tests passed using
  `uv run --locked --group conformance python -m unittest tests/homewalk_demo/test_native_profiles_schema.py`.
- `14-retained-clock-epoch-red` used an incomplete harness selector and did not
  exercise the regression. `15-retained-clock-epoch-red` ran the corrected
  `review_cases::qualification_cases::retained_containment_uses_verified_measurements`
  selector and failed at the intended epoch-correlation assertion (0.28 seconds
  in the test; 169.893 seconds including first build and disposable database).
- `17-format-development` lacked `clang-format` on its outer PATH; retry uses
  the pinned `ci`, `docs` and `conformance` uv groups. It is not recorded as PASS.

- `16-retained-clock-epoch-green`: the two retained geometry qualification cases,
  Inspector's mismatched-time case and HTTP unknown-uncertainty case all passed
  (168.359 seconds including Inspector's first build). They exercise actual
  owner/database/HTTP composition; geometry remains a separate numerical result.
- `18-format-development`: the correctly provisioned `just fmt` passed in 4.609
  seconds. `19-native-clock-final` selected a nonexistent Cargo test target and
  exercised no test; corrected `21-native-clock-final` passed all sixteen clock,
  nine header and sixteen inventory cases in 9.390 seconds. Fractional
  round-half-up and duplicate/budget descriptor regressions are included.
- `20-capture-clock-schema`: all three schema tests passed again.
- `22-clock-clippy` caught a single-character string pattern in the new
  duplicate-field regression. It was changed to a char pattern; no suppression.
- `23-clock-clippy`: the same complete core Clippy command passed in 3.755 seconds.

Clean-source root gates and independent Standards/Spec reviews are pending in
this checkpoint. No earlier branch's root results are used to claim this change
passed.

Root gate commands use the existing pinned environment:

```sh
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just fmt
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just lint
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test
```

## Compatibility, safety, provenance and operations

No EMP generated bindings, migration, dependency lock, source policy,
consent/retention rule, model promotion or physical dispatch changes. The native
decoder reuses Engram's bounded wire-field parser without changing existing
capture decoder behavior. The descriptor is additive and closed; unknown fields
cannot self-qualify. Error/Debug output does not disclose private identifiers.

Foreign field/algorithm facts were inspected at Homewalk
`91e0b91ba069d676f5f817addf5cdaf2f6fdab85`; primary-source citations are in the
clock contract. Implementation and test vectors are independently authored.
No foreign code, private capture bytes, model weights or newly downloaded
dependencies are included. The existing producer combination and b3a72872 SDK
handoff remain unchanged. Rollback removes this additive module/descriptor and
reverts the measurement composition change; it needs no database reset.

Actions stays disabled by direct user instruction. One checkout and one owned
optimized Cargo target are used. Disposable database resources are removed by
the harness, preserving the initial 90 Docker volumes. The target is tracked in
the local `ownership.json` and will be removed after its checks finish.

## Remaining acceptance

Source-to-session arithmetic is not a measured UTC epoch or clock/frame/model
qualification report. Those actual reports remain unavailable; the user has
already confirmed this and is not being asked again. Required software work
continues on authenticated qualification inputs, positive observation admission,
canonical observation/history reads and current identity/evidence composition.
The Homewalk-owned runner must then exercise actual producer input, cold restart,
second observation/history, ambiguity/correction/reversal, corrupt or denied
evidence and a fresh public consumer. This checkpoint does not replace that run.
