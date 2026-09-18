# SW-18 full-goal carrier commissioning material

Bounded objective: prepare the qualified carrier-v3 component for the actual
installed owner path without relaxing its full-goal admission contract.
Source: campaign SW-15/SW-18/SW-25 and simulation specification sections 2/6.

The offline helper retains the original 34 construction/inspection parents,
96 requirements and all 89 task names, adding one independent C2 approach task.
Only solar-04.base's chain changes: pickup, two loaded A1 legs, fork placement,
C2 carry, empty A1 follow, retrieval, then the original floor finish. The first
seven stages cannot complete the parent. The exact v3 commissioned starts are
disclosed; this is not original-start campaign qualification.

All seven manifests, model/profile/scene identity, inspection source profile and
nominal worker references are rebuilt from the exact tuple. Carrier provenance
is initially empty and is derived by the compiled launcher from C2's current
manifest. No approval, policy, grant or physical effect is created here.

The public material seam failed first because the helper did not exist. The
first implementation run found a wrongly written expected floor identifier;
the original authored `solar-04.base.floor-goal` corrected the test. The material
check then passed. The compiled launcher plus material checks both pass:
2 tests, 6.365 seconds (8.200 seconds outer wrapper). Ruff format/check pass.
The archive receipt at `tests/swarm/carrier/evidence/full-material/receipt.json`
retains all four runs and exact source/binary hashes. Runs used 2aef3cd9 plus
the recorded new files; they are not mislabeled as clean-source executions.

Both review axes and combined root fmt/lint/test remain pending. Canonical
carrier execution, full construction, browser, LIVE and held-out acceptance
remain separate gates. The earlier combined lint failure was invalidated by
overlapping documentation integration and will be repeated on a frozen tree.

The actual canonical launch first refused IMPORTED_SCENE_MISMATCH before any
dispatch: this helper hashed the source pretty JSON, while the importer retains
sorted compact JSON plus newline. The helper now binds those exact imported
bytes. A real asset-import plus native bootstrap-validation regression reproduces
the mismatch and passes after correction. All 28 material/launcher/mission-tool
cases pass in 11.939 seconds; initial temporary-path and wrong-module setup
failures are retained in the imported-scene receipt. This correction changes no
physics, goal or authority. Fixed reviews and combined root gates remain pending.
