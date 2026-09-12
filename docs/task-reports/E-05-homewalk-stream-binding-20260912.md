# E-05 native stream selection correction

Status: implemented; full root test gate incomplete after a reproduced test deadline defect.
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

## Standards review

Independent review at `69600ee` found **0 findings** against fixed base `6f6406b`.
It verified exact native kind/null ID/digest/privacy binding, the independent
fixture, 426 manifest pins, DCO, and no reported code smells. The subsequent test
deadline correction requires follow-up review.

## Spec review

Independent review at `69600ee` found **0 findings** against fixed base `6f6406b`.
It verified role-based binding, preservation of old fixture bytes, no equal-byte
fallback, and no semantic scope expansion. The complete campaign remains open.
The subsequent test deadline correction requires follow-up review.

The regression proves supplied-material consistency, not shipping producer/native
execution, current permission or populated memory. Homewalk supplied a new
restricted-privacy fixture at `aa9aad6`; its exact source adoption in Engram,
public provisioning/PLACE/qualification/history/raw evidence and the actual
Homewalk-owned LOOP-A/LOOP-B runner remain outstanding. The existing shared
[integration contract](https://github.com/rohanparmar/engram/blob/main/specs/homewalk-demo/v1/native-import-client.md#homewalk-memory-loop)
remains the consumer handoff and acceptance source of truth.
