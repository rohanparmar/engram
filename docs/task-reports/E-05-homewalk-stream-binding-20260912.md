# E-05 native stream selection correction

Status: implemented; affected checks, formatting, full lint/test and independent
reviews pass at the final implementation checkpoint recorded below.
Fixed base: `6f6406b9b90286327224bf0d952daf43e3114b57`.
This is a bounded correction under the user-assigned Homewalk memory integration,
not completion of campaign E-05 or producer acceptance.

Homewalk's actual sealer fixture exposed an Engram composition mismatch: the
manifest EVIDENCE_LOG artifact has an ID, but the indexed native stream must have
`artifact_id: null`. Both the pinned Homewalk layout and Engram's existing native
index validator enforce this. My earlier producer instruction to add that ID
was incorrect and is corrected on
[Homewalk PR65](https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5647155621).
Source rule: Homewalk `fceb11b` and
[`a118f0c` layout](https://github.com/rohanparmar/Homewalk/blob/a118f0ce04d88e5d67af71eaf96b2c96dbba5080/crates/homewalk-package/src/layout.rs#L397).

The public pure material verifier now binds a validated manifest EVIDENCE_LOG
artifact through its role, exact digest and native canonical stream path, checking
entry kind/null ID, exact original bytes/count and unchanged privacy constraints.
Other manifest roles and ancillary AR documents retain explicit artifact-ID
lookup and ambiguity refusal. No fallback by label or generic equal-byte artifact
is added. There is no wire/schema/generated-binding, policy, consent, source-pin,
model, physical dispatch or database change.

Agreed regression seam: the existing public `verify_native_material` API. The
independent fixture generator adds a native-layout case without the old duplicate
generic MCAP artifact; the existing base bytes stay intact. The privacy pair now
targets the actual stream entry even when that duplicate is present.

Observed narrow commands, using the pinned shared tool cache:

| Command | Result |
| --- | --- |
| `cargo test --locked -p engram-core --test homewalk_native_material native_evidence_stream_binds_manifest_identity_without_generic_artifact_duplicate -- --exact` before fix | RED: `MemberMismatch`, 0 passed/1 failed, 0.02 s |
| `cargo test --locked -p engram-core --test homewalk_native_material` after fix | GREEN: 10 passed/0 failed/0 ignored, 5.45 s |
| `.venv/bin/python -m unittest discover -s tests/homewalk_demo -p test_native_material.py` using the root pinned environment | 6 passed, 0.770 s |

Logs: `/tmp/engram-stream-binding-red.log`, `-green.log`, `-oracle.log`.
The broader archive/index/material/AR-binding Rust suites passed. The first full
Homewalk Python run passed 139 cases and failed the contract inventory because
the changed source pins had not yet been regenerated. The inventory is regenerated
from the existing canonical generator before the required gates. Initial fmt
hit pnpm's fresh-install ignored-build refusal; the repository's frozen
`pnpm install --frozen-lockfile --ignore-scripts` prerequisite resolved it without
enabling scripts or retaining pnpm's automatic workspace edit. The next `just fmt`
passed (`/tmp/engram-stream-binding-fmt-2.log`).

The affected Rust archive/index/material/AR-binding suites passed **33 tests**;
the regenerated C-02 manifest suite passed **9 tests**, and `just lint` passed
(`/tmp/engram-stream-binding-lint.log`). The first full test invocation needed the
exact pinned mise binary in this worktree's local cache for four fixture-branch
self-tests; their focused rerun passed all four in 16.355 s. The second full test
invocation at `69600ee2ce98f4ce60a3bc35131c7fc45ebe5ee9` failed the configured
receiver restart case while waiting for readiness, before any new stream-binding
assertion. It is not recorded as a passing gate.

The isolated unchanged restart case passed in 7.73 s. A controlled eleven-second
delay before the actual receiver executable reproduced the same empty readiness
failure (0 passed/1 failed, 14.02 s). The shared test helper allowed only ten
seconds, although receiver construction and optional mapping construction each
allow fifteen seconds. The helper now waits against a forty-five-second deadline
and distinguishes timeout, exited process and closed stdout. Production limits
are unchanged. The same delayed real-process test passed in 20.24 s, including
canonical mapping/teaching and restart. This diagnoses a real harness defect; it
does not claim a measured production startup latency or a stream regression.
Logs: `/tmp/engram-stream-startup-repro-69600ee.log`,
`/tmp/engram-stream-startup-deadline-red.log`,
`/tmp/engram-stream-startup-deadline-green.log`.
After the deadline fix, `just fmt` and `just lint` passed, and the regenerated
manifest suite passed 9/9. Logs:
`/tmp/engram-stream-binding-fmt-deadline-2.log`,
`/tmp/engram-stream-binding-lint-deadline-2.log`,
`/tmp/engram-stream-binding-manifest-deadline-2.log`.
An initial lint run requested the standard allocation-preserving string update
in the new diagnostic; that was corrected before the passing run.

Two full runs at `cf94ae6` then failed an existing CI security self-test before
the native import tests. The output-limit subcase reached its one-second deadline
before the temporary fake Docker executable started. The isolated base-Python
command reproduced it; the virtual-environment invocation sometimes passed.
A disposable timing probe measured first launch at 16.72 s and 17.11 s for the
two interpreter paths, followed by launches of about 0.014–0.015 s; imports inside
the script took only 0.004–0.006 s. This identifies cold fixture launch latency,
not a measured cause inside macOS or a production security-limit defect.

The test fixture now has a no-effect readiness invocation with a thirty-second
setup deadline, before exercising the unchanged one-second worker deadline and
output/exit/encoding cleanup checks. The focused case passed in 17.182 s and
the complete 43-case security suite passed in 156.961 s under the same base
interpreter as the failing gate. An initial readiness draft accessed the fixture
state environment before its early exit; its observed KeyError was corrected
before these passes. No production timeout, output bound or Docker cleanup code
changed. Full `just fmt` and `just lint` passed for this correction; the final
`just test` run was pending at that checkpoint. Its terminal result follows. Logs:
`/tmp/engram-stream-binding-fmt-security.log`,
`/tmp/engram-stream-binding-lint-security.log`.
Logs: `/tmp/engram-stream-binding-test-deadline-final.log`,
`/tmp/engram-stream-binding-test-cf94ae6-rerun.log`,
`/tmp/engram-stream-security-mise-isolated.log`,
`/tmp/engram-stream-security-launch-probe.log`,
`/tmp/engram-stream-security-ready-green-2.log`,
`/tmp/engram-stream-security-all-ready.log`.

## Final full-gate receipt

The clean, unchanged implementation pin
`4aeb3b8d764e21537b0a8961d32bc3c94bf93424` passed `just test` with exit 0 and
`Foundation test gate completed.` in `/tmp/engram-stream-binding-test-4aeb3b8.log`.
This includes 371 selected PostgreSQL cases, the owned database restart path,
35 fresh-database projection-guard cases, workspace/generated-language conformance,
and the 256-case property smoke with seed
`a782d05facbf842afbbfb160af1c6a8cd19b4d4d64143714a45ff5213dfd3bc3`.
Both property report verification and require-pass succeeded. The command was:

```sh
PYTHONDONTWRITEBYTECODE=1 \
ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
ENGRAM_NATIVE_IMPORT_WHEELHOUSE=/tmp/engram-memory-wheelhouse-20260912 \
./scripts/mise.sh exec -- uv run --frozen --group ci just test
```

The current receipt-only documentation commit is not a new tested implementation.
Earlier failed attempts remain recorded above; no production or test assertion
was disabled to obtain this result. Actual Homewalk producer/native/device and
joint memory-loop acceptance remain unclaimed.

## Standards review

Independent review at `69600ee` found **0 findings** against fixed base `6f6406b`.
It verified exact native kind/null ID/digest/privacy binding, the independent
fixture, 426 manifest pins, DCO, and no reported code smells. Follow-up review at
`cf94ae6` found 0 new findings in the startup deadline correction. The subsequent
CI fixture readiness follow-up also found 0 unresolved findings; it verified that
the original security assertions and production limits remain unchanged.

## Spec review

Independent review at `69600ee` found **0 findings** against fixed base `6f6406b`.
It verified role-based binding, preservation of old fixture bytes, no equal-byte
fallback, and no semantic scope expansion. The complete campaign remains open.
Follow-up review at `cf94ae6` found 0 new findings in the startup deadline
correction. The subsequent CI fixture readiness follow-up also found 0 unresolved
findings and confirmed the bounded necessary security-repair scope.

The regression proves supplied-material consistency, not shipping producer/native
execution, current permission or populated memory. Homewalk supplied a new
restricted-privacy fixture at `aa9aad6`; its exact source adoption in Engram,
public provisioning/PLACE/qualification/history/raw evidence and the actual
Homewalk-owned LOOP-A/LOOP-B runner remain outstanding. The existing shared
[integration contract](https://github.com/rohanparmar/engram/blob/4aeb3b8d764e21537b0a8961d32bc3c94bf93424/specs/homewalk-demo/v1/native-import-client.md#homewalk-memory-loop)
remains the consumer handoff and acceptance source of truth.
