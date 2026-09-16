# E-05: original acquisition clock binding and epoch refusal

Status: COMPLETE for this bounded clock-binding delivery; not E-05 or joint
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
The clock contract at `specs/homewalk-demo/v1/native-clock-binding.md` records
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

Clean-source root gates and independent Standards/Spec reviews were pending at
the first checkpoint. Their final results appear below; no earlier branch's
root results are used to claim this change passed.

The first clean checkpoint `6049243b855b2d1e1e5ef6352ec47d31f833a59e` passed
`25-root-fmt-6049243b` with unchanged source (4.339 seconds).
`26-root-lint-6049243b` failed the strict MkDocs cross-tree link in this report;
the link was changed to an exact repository path. That lint run is not a pass.

### Standards review at 6049243b

One P2 finding: the invalid-time early return could retain `OBSERVATION_FRESH`
without a source-to-UTC correlation. One nonblocking duplication heuristic:
capture digest validation repeated the existing lowercase-hex checker. The fix
maps the numerical freshness result to UNKNOWN before either return and reuses
the existing hex validator. DCO, privacy, provenance and generated-code bounds
had no other reported hard violations. Root delivery evidence remains separate.

### Spec review at 6049243b

Two P2 findings: the same invalid-time freshness branch and missing native
wall-label/leap/domain semantic checks. Both are corrected. The reviewer also
recommended a conservative Engram-only consistency check: a total anchor bound
must cover the scaled source error when mapping expands time. This restriction
is implemented and named separately from native requirements and empirical proof.
No scope creep was found; the whole-goal observation-owner delta stays open.

Initial totals: Standards 1 P2 plus 1 heuristic; Spec 2 P2. These are separate
axes, not three distinct implementation bugs. Final-delta results appear below.

`27-expired-clock-epoch-red` reproduced the early-return defect through actual
admission and PostgreSQL. `28-native-clock-review-red` produced sixteen passes
and the two intended wall-label/expanded-anchor failures. With the fixes,
`29-native-clock-review-green` passed eighteen clock, nine header and sixteen
inventory cases (43 total, 5.232 seconds). Exact original header behavior is
unchanged; only the new native decoder enforces native wall-label semantics.
`30-expired-clock-epoch-green` passed all four actual database/Inspector cases
including the expired-measurement regression (29.313 seconds).
`31-format-development` passed in 4.575 seconds.

Fix reviews at `758bf91d18952e11b45f7effc0eafaeeb2124c1a` have **zero active
Standards findings and zero active Spec findings**. Each reviewer independently
checked the fixed delta and reconsidered the original base. Their reports are
retained locally as `engram-clock-standards-758bf91d.md` and
`engram-clock-spec-758bf91d.md`. These reviews do not close the whole-goal delta.

`32-reviewed-clock-clippy` passed in 3.997 seconds. Clean unchanged-source
`33-root-fmt-758bf91d` passed in 4.560 seconds. Root lint
`34-root-lint-758bf91d` caught identical match arms in the Inspector test helper;
the equal-reason patterns were combined without changing test behavior or adding
a suppression. The first full root test run was still pending at that point;
lint failures are retained, not presented as successful gates.

Clean `35afffae9d62b789a1bd8a6146754e6defc0eca3` passed
`35-root-fmt-35afffae` (4.547 seconds, source unchanged), while
`36-root-lint-35afffae` found the expanded Hub measurement test helper exceeded
the 100-line limit. Its negative input construction is now a separate helper,
matching the adjacent teaching tests, with the same cases and assertions.
`37-qualification-test-clippy` passed all-targets Clippy for both `engram-hub`
and `engram-inspector-api` in 15.213 seconds. No lint suppression or production
behavior change was introduced. Final clean root results follow.

Root gate commands use the existing pinned environment:

```sh
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just fmt
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just lint
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test
```

## Final clean-source validation and review

All three root commands passed on clean signed commit
`612913513bc53cc937c1305de1469624eb792408`, tree
`073e79d9897196f5552d9abb2cd3e60db62baf05`. Every receipt verifies unchanged
source before and after the command. This final delivery update changes only
documentation; it does not relabel the tested code pin.

| Gate | Receipt | Seconds | Result |
| --- | --- | --- | --- |
| Format | `39-root-fmt-61291351.json` | 4.270 | PASS |
| Lint | `40-root-lint-61291351.json` | 77.027 | PASS |
| Test | `41-root-test-61291351.json` | 8182.480 | PASS |

The local receipt directory contains each exact environment in `-config.json`
and terminal log hashes in `gates-61291351-summary.json`. The root test log
SHA-256 is `0d537f093471b5b5b90198d99da6e3f2906dc7b497ea301407d1ada1265e6a94`.
The root gate passed 454 site-ledger selections, 35 fresh-database projection
guards, four-language golden conformance and 256 seeded property cases.
The three configured producer input groups (3def/29ff, b830 and bounded
22ba9d8/ba715806) ran with the pinned previous receiver. These are original
producer-authored synthetic fixtures and synthetic actors/teachings, not an
attended iPhone capture or empirical qualification evidence.

The complete ignored-registration audit is `41-coverage-inventory.json`.
Of 654 ignored Rust registrations in the workspace stage, 504 had already
passed in the same root run. Another 137 are shared-source Inspector fixture
registrations whose canonical Hub cases passed. Ten additional legacy original
input cases then passed on the same clean, unchanged code pin in receipts
`42-legacy-core-61291351.json` (4.472 seconds) and
`43-legacy-hub-61291351.json` (6.404 seconds):

```sh
./scripts/mise.sh exec -- cargo test --locked -p engram-core --test homewalk_personal_access --test homewalk_personal_manifest_validation --test homewalk_personal_material -- --ignored
./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test homewalk_personal_app_source_material -- --ignored
```

The following opt-in checks remain explicitly NOT_RUN for this delivery:

- `pinned_original_example_allows_same_byte_input_path_collision`: the separate
  upstream-example input was not selected; it is not vendored.
- `personal_bounded_original_teaching_reopens_after_receiver_restart`: the
  separate receiver-only/conversational selector was not selected. The database
  restart journey passed here; the earlier conversational receipt at `c2001dec`
  is separate evidence and is not attributed to this code pin.
- `projected_mcap_is_accepted_by_configured_rerun_cli`: the official Rerun binary
  opt-in was not configured.
- `tests/persistent_demo.py::PersistentProfileTests.test_real_services_restart_without_replacing_owned_state`:
  `ENGRAM_PERSISTENT_DEMO_INTEGRATION=1` was not selected; Docker was available.

### Standards final review

Zero active findings at `61291351`. The prior P2 and nonblocking duplication
heuristic remain resolved. The final test-helper edits preserve cases and
assertions, DCO and clean root evidence. The independent report is retained as
`reviews/engram-clock-standards-61291351.md` in the local receipt directory.

### Spec final review

Zero active findings at `61291351`. Both prior P2 findings remain resolved;
the decoder, descriptor and clock contract are unchanged from the reviewed
fixes. The independent report is `reviews/engram-clock-spec-61291351.md`.
Qualified observation composition and whole-goal acceptance remain separate.

Final totals: Standards 0 active findings; Spec 0 active findings.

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
optimized Cargo target were used. After the tests, no containers remained and
the exact initial 90 Docker volumes were preserved, with no additions or
missing entries. The target is tracked in local `ownership.json`; final cleanup
receipts retain its ownership and removal checks outside the source tree.

## Remaining acceptance

Source-to-session arithmetic is not a measured UTC epoch or clock/frame/model
qualification report. Those actual reports remain unavailable; the user has
already confirmed this and is not being asked again. Required software work
remains on authenticated qualification inputs, positive observation admission,
canonical observation/history reads and current identity/evidence composition.
The Homewalk-owned runner must then exercise actual producer input, cold restart,
second observation/history, ambiguity/correction/reversal, corrupt or denied
evidence and a fresh public consumer. This checkpoint does not replace that run.
The user requested current work be merged and closed before supplying the next
milestone documents. This closes the implemented slice; it does not mark those
remaining capabilities DONE or start their implementation.
