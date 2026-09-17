# Native CAD qualification

This is the bounded SW-04 CAD slice assigned on `task/SW-04-cad`. It produces
real CAD assets and static feasibility tools. It does **not** mark SW-04, A06,
A07 or G2 complete: actual robot manipulation, runtime admission, physical
cooperation and the independent final evaluator remain separate work.

The branch starts from physics commit
`7aca5abb942e822f01c29fbd8ba2caeb26d7e3e4` and includes coordinator changes at
`61ca748ce68611b5c1b2c3457686dc0b712d855b`, the fixed review base for this slice.
Earlier robot models/controllers, shared contracts, lockfiles and dispatchers
are unchanged. The coordinator owns task reports, campaign ledger, root gates
and canonical integration. The source-hashed implementation and assets below
are committed together with this report using DCO sign-off.

## Governing contracts

- [SW-04](source-v1/TASKS.jsonl), including its SW-01 dependency; the explicit
  bounded parent assignment permits this work before full campaign acceptance.
- [BUILD_PLAN](source-v1/BUILD_PLAN.md), section 1: four 4-part solar assemblies
  and two 6-part compute-rack frames, exactly 28 movable construction parts.
- [ASTRA_AND_CAD](source-v1/ASTRA_AND_CAD.md), section 4: actual CAD, bounded
  tools, fixed goal, complete DAG and separate operator revisions.
- [SIMULATION_AND_SERVICE](source-v1/SIMULATION_AND_SERVICE.md), sections 1–3:
  16 kg panel, A1/L1 10 kg arms, modeled connectors and observed physical checks.
- [INTERFACES](source-v1/INTERFACES.md), DesignManifest and SI/Z-up/xyzw rules;
  [A06/A07](source-v1/ACCEPTANCE.jsonl) govern full acceptance, not test count.
- Core Product Spec VAL-010/011/012 and the existing Outcome/Robot Manifest
  vocabulary: a declaration or command result cannot establish physical success.

## Frozen candidate package

The [original recipe](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/demo/swarm/cad/design-v1/recipe.json) creates one
connected solid per named part. The [export manifest](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/demo/swarm/cad/design-v1/export/manifest.json)
lists all 41 assets: 28 individual STEP files, full STEP/GLB overviews, recipe,
seven actual OCCT SVG views, BOM, connectors and goal. Assets total 2,457,672 bytes
excluding the manifest. The overview contains 28 distinct solids, never a fused
replacement structure.

| Binding | SHA-256 |
|---|---|
| Design | `f1a8edda6aca373e8a0587aab85b6e36572a456f91a5d7bf872b5504b9d3d764` |
| Frozen goal | `af5f4b8acfd057ae400a10f231681ad2ec8ba89dac8a7854d49096b83bcabb55` |
| Export manifest | `27a32cf8dad209083a6d983e99ec28deb75c7918c2dd15f3ad6c790d58c1d7a7` |
| Recipe | `735379dcef13082dd174c6bb217965c8b7aba15cba84e8e689cc2403cc7878fb` |
| Full STEP | `114e65bfc1ca3df8aa06ae4b64d3f20a68fce36861af4b7ebb6b7f35da66a072` |
| Full GLB | `815ddabbc3b83868732ad31e382acd8cdf825b3d3f59dd3b16aa151196eb5f79` |
| Root `uv.lock` | `e28552a7794caaf7bc9cd8d6d6d9122a93440a97f47da3653889c4bfd4459349` |

There are 28 fixed mates and 96 fixed predicates: 28 part-presence, 28 part-pose,
28 mate, six assembly-stability and six assembly-inspection requirements. Each
predicate has a stable name and CAD element reference. A plan cannot choose a
smaller denominator. The goal includes the design hash, and the design binds
module source, recipe, tolerances, toolchain and native mass properties.
Changing dimensions requires a new goal; loading with the old accepted hash
fails. Hashing is integrity binding, not operator approval.

Each solar assembly is 1.2 × 0.8 × 1.135 m. Each rack is 0.9 × 0.7 × 1.248 m.
Solar base/mast/rail masses are approximately 6.573/3.077/2.453 kg; each panel
is exactly 16 kg. Rack base, side frame, top rail and tray masses are
6.048/8.942/1.400/6.880 kg. CAD-derived centres of mass and full inertia matrices
are retained for every part in the [BOM](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/demo/swarm/cad/design-v1/export/bom.json).
Uniform aluminium and equivalent-composite panel material models are synthetic.
There is no hardware measurement or structural certification claim.

## Typed seam and trust ownership

`engram_swarm.cad.Design` holds the loaded geometry. Every bounded reply carries
`CadReference(design_sha256, goal_sha256, cad_element_name)`. The
[dataclasses](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/python/engram_swarm/cad/types.py) are internal Python types;
the coordinator owns additive proto/HTTP registration and canonical UUID mapping.
Local names use `part_name`, `assembly_name`, `mate_name` and `connector_name`.

```python
design = Design.load_default(accepted_goal_sha256=trusted_accepted_goal)
design.inspect("solar-01.panel")
design.render("solar-01", "isometric")
design.validate_mate(mate_name, support_pose, installed_pose)
design.check_clearance(tuple_of_placed_parts)
design.check_manipulation(part_name, pose, worker_names,
                          trusted_capabilities=registered_nominal_bindings)
design.validate_plan(proposal, trusted_capabilities=registered_nominal_bindings,
                     stock_part_names=trusted_inventory_names)
```

Names are from the fixed catalogue; rendering accepts four views at 640×480 and
limits output to 512 KiB. Clearance accepts at most 28 unique known parts and
checks actual native surface distance/intersection, at most 378 pairs. Poses are
finite, bounded to ±50 m and require unit quaternions. The complete proposal is
bounded to 96 tasks, 16 requirements and 28 dependencies per task; accepted
proposals use 28 placement and six inspection tasks. The validator rejects
cycles, missing/duplicate/unknown requirements, missing support/inspection
dependencies, duplicate stock/tasks and capability failures. Independent
assemblies may be sequenced differently while the goal stays fixed.

The model proposal carries no capability grants or inventory. The trusted caller
supplies worker bindings with manifest hashes, tools, payload, nominal workspace
pose/reach and cooperation support. Panel handling requires distinct A1+L1,
assembly tools, cooperation support, 8 kg nominal load share per arm and both
declared lifting frames in reach. A carrier's 30 kg transport payload cannot
substitute for a grasp arm. These are necessary static checks. Spherical reach
does not establish IK, swept clearance, actual load sharing, current authority,
resource availability or execution feasibility.

The caller must serialize native CAD operations. Only inspection, rendering and
the four validation methods belong in the bounded tool allowlist. Constructors,
raw recipes, export paths and `export_package` are trusted/offline operations.
There is no eval, shell, file-reading, model, database or simulator tool here.
Gateway tool registration and rejection probes are coordinator work.

The nominal workspace bindings in tests are explicitly synthetic fixtures.
They must not qualify the existing G1 base-only Robot Manifests as manipulators.
All physical-effect fields returned by CAD checks are false. CAD cannot write
canonical Events/Outcomes, enable constraints, move bodies or close a mission.

## Native evidence and research

Observed environment: macOS 26.5 arm64, Python 3.12.13, CadQuery 2.8.0,
`cadquery-ocp` 7.9.3.1.1 (`OCP.__version__` 7.9.3.1). The worktree's own virtual
environment used the cached frozen root setup; no contracts virtual environment
or shared Cargo target was consumed. No CAD downloads were needed in this slice.

The [CadQuery import/export documentation](https://cadquery.readthedocs.io/en/latest/importexport.html)
defines explicit STEP units, assembly GLB and SVG export. The installed 2.8.0
`occ_impl/exporters/assembly.py` and `occ_impl/shapes.py` were inspected directly.
A native 1000×500×100 mm probe showed that GLB preserves numeric model units;
this implementation scales geometry/locations by 0.001 before export. The
exporter then applies the documented-in-source Rx(-90°) root rotation. Binary
GLB vertices and node transforms, not accessor bounds alone, are decoded in tests.

OCCT mass-property integrals are converted from mm⁵ using
`I_kg_m2 = geometric_integral_mm5 × (mass_kg / volume_mm3) × 1e-6`.
The installed CadQuery docstring's dimensional wording is not used as proof:
an independent analytic rectangular-ring inertia calculation and fresh native
STEP-reader integrals agree. The fresh reader uses OCCT `STEPControl_Reader`
directly, rather than rebuilding the design from its recipe.

CadQuery's installed license is Apache-2.0, as is the installed OCP binding
metadata. OCCT has separate
[LGPL-2.1 terms](https://raw.githubusercontent.com/Open-Cascade-SAS/OCCT/V7_9_3/LICENSE_LGPL_21.txt)
with the [OCCT exception](https://raw.githubusercontent.com/Open-Cascade-SAS/OCCT/V7_9_3/OCCT_LGPL_EXCEPTION.txt),
verified from upstream tag `V7_9_3`.
Original outputs are covered by the repository license; no dependency binaries
or third-party geometry are copied into this asset package.

Ten native tests pass. They verify exact inventory, independent STEP reimport,
mass/inertia/GLB agreement, saved-file checksums, all saved mate connector/contact
relationships, all 96 predicate references, actual SVG output, coordinate
transforms, bounded inputs, intersections, heavy-panel restrictions and frozen
goal/plan rejection paths. Grasp frames are checked against actual surfaces of
reimported STEP solids. The saved package is tested in addition to fresh exports.

Red/green commands, complete stdout/stderr and exit codes are retained under
[development receipts](https://github.com/rohanparmar/engram/tree/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/demo/swarm/cad/development-receipts).
The export command and native summary are in
[qualification evidence](https://github.com/rohanparmar/engram/tree/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/demo/swarm/cad/qualification-evidence).
The first saved-file verification attempt failed because the test reader used
`gp_XYZ.Magnitude` rather than the installed `Modulus`; that failed receipt is
retained. The corrected reader passed. No geometry or tolerance was relaxed.
The first staged whitespace check also flagged native STEP/SVG whitespace and
verbatim unittest streams. Its complete output is retained. Scoped Git attributes
classify those generated assets and exact streams as binary evidence; the bytes
and manifest hashes remain unchanged. Python, recipe, manifest and document
source text retain ordinary formatting checks.

## Reproduction and review

```bash
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python .venv/bin/python -m unittest discover \
  -s tests/swarm/cad -v
.venv/bin/ruff format --check python/engram_swarm/cad tests/swarm/cad \
  demo/swarm/cad/qualify.py
.venv/bin/ruff check python/engram_swarm/cad tests/swarm/cad demo/swarm/cad/qualify.py
git diff --check
```

All narrow commands above passed. The offline exporter creates a new directory;
see [asset instructions](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/demo/swarm/cad/README.md). STEP timestamps may
change regenerated byte hashes; the committed package is separately immutable
and geometric agreement is checked independently.

Standards review against `61ca748ce68611b5c1b2c3457686dc0b712d855b` found no
remaining defect in the assigned paths after native-query completion/validity
guards and invalid mass/tolerance checks were added. The interface remains one
deep CAD module using existing native geometry and stdlib graph validation.
No source-of-truth, generated protocol, root dependency or existing physics file
was changed. Evidence gaps: root `just fmt`, `just lint`, `just test` and
`just swarm-test SW-04` are deliberately left to the coordinator; this lane
does not own their dispatch or full acceptance. Both review axes were performed
locally because the assignment forbids subagents; independent review is pending.

Spec review confirms the original inventory, exported geometry, complete frozen
goal and bounded static checks. Remaining acceptance is explicit: operator
acceptance of the design and scene anchors; canonical tool/proto/manifest wiring;
real arm/controller reach, dynamic cooperative lift and latch qualification;
public-sensor inspection and independent final evaluator; live model-generated
sequence alternatives and held-out layout/energy adaptation. Two deterministic
proposal orders are regression fixtures only. The previous target-zone alias
integration gap remains unchanged. Hollow geometry must be preserved during
later collision cooking, and no overview pose may be turned into construction
success.
