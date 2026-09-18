# SW-18 combined native profile integration

This combines reviewed carrier v3 source and full material at 38915947, mast
v13/v15 source and actual component evidence through 2203761f, navigation v14
through e189033a, its evidence-only follow-up 7dfcca42, and canonical imported
carrier scene identity bfa3c865. Earlier physical results remain tied to their
original source and commissioned starts. No full mission or new physical
acceptance is inferred from this merge.

The shared manipulation controller retains both exact-part modes: carrier
PICKUP_BALANCE uses its declared local lateral target, while mast PICKUP_CENTER
uses zero after its separately declared clearance path. Both preserve the
original lease, finite reorientation, collision/workspace guards and refreshed
lift dwell. Distinct phases and checkpoint metadata remain. Both loaded
transport options and the navigation profile opt-in remain independent; this
merge does not silently enable v14 navigation in the immutable v15 profile.
All existing carrier/full profile and scene bytes remain identical. The
checkpoint source union retains both sim and controller transport, manipulation,
carrier, battery service/geometry, generation and proximity sources. No
previous-source cut compatibility is claimed.

Inspection and floor admission preserve the explicit registered v12, v13, v14
and v15 v6 pairs plus exact carrier v2/v3 v7 pairs. Inspection joins the
requested full route, or the original fixed v12 route for carrier. The full
carrier wrapper and its original compatibility/energy fixtures explicitly use
CARRIER_BASE_PROFILE_SHA256 after the full default moved to v15. Original
34 parents, 96 requirements and all task identities remain.

A new actual importer/validate_scene regression reproduced two failures: v12
and v14 preparation still bound the default v15 scene digest. Preparation now
selects the requested registered package and hashes the importer's canonical
JSON bytes including newline. No scene bytes changed. The same test now passes
all three full profiles. The combined material/native admission selection ran
11 passing tests and one explicit compiled-launcher skip in 71.661 seconds,
including actual carrier-v3 scene import, v7 legacy refusal, v14 complete
native initialization, old v13/v15 option separation and source geometry.
The tests ran on the merge plus the recorded WIP correction; this is not a
clean-source run claim. Exact source pins and original RED/GREEN logs are in
`tests/swarm/full_material/evidence/combined-v15/receipt.json`.

Root fmt/lint/test and fixed composition reviews remain pending at this
checkpoint. Parent owns final combined gates; the older 6712083c root test was
stopped at its request to avoid duplicate heavy gates, with its original log
and explicit stop record retained locally. The earlier v15 formatting gate
passed and changed only semantically equal receipt formatting; it is not
reported as the final combined formatting gate.

The previously skipped compiled preparation check subsequently passed on clean
cc613eb3 in 2.800 seconds using the existing explicitly supplied release binary;
its exact hash is retained. No Rust rebuild or physical dispatch occurred. The
final carrier checkpoint 8771eee3 then merged with only append-only ledger
conflicts; its canonical scenario remains independently under qualification.

## Frozen combined root gates

In the independent cached clone, clean acdfd2b0 rootfmt PASS5.358s and
rootlint PASS118.127s. Full root test stopped after38.198s at the existing
exact formatter-exclusion fixture: its expected set omitted39 already-declared
immutable paths for carrier-v2/v3 and full-v14. The fixture now lists those
exact files; no formatter policy, broad exemption or physical value changed.
All 13 CI acceptance self-tests pass in 0.570 seconds (0.668 seconds wrapper)
after pinned toolchain and frozen dependency setup. Delivery formatting passes
in 7.958 seconds. Setup/tool-path and selector mistakes are also retained.
All logs and source provenance are in composed-root-gates/receipt.json under
tests/swarm/full_material/evidence. Full root rerun remains required.
The canonical carrier run separately verified six effects before arm-follow
was refused RESOURCE_SCOPE; that is not a complete canonical handoff.
