# E-05 native stream selection correction

Status: implemented; required root gates and independent review pending.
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

The regression proves supplied-material consistency, not shipping producer/native
execution, current permission or populated memory. Homewalk is separately fixing
the actual fixture's privacy downgrade. Its new sealed hashes and source adoption,
public provisioning/PLACE/qualification/history/raw evidence and the actual
Homewalk-owned LOOP-A/LOOP-B runner remain outstanding. The existing shared
[integration contract](https://github.com/rohanparmar/engram/blob/main/specs/homewalk-demo/v1/native-import-client.md#homewalk-memory-loop)
remains the consumer handoff and acceptance source of truth.
