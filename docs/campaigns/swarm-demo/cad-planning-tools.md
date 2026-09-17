# Bounded CAD planning tools

The supervisor adapter now exposes the existing native Design inspection and
nominal full-plan validator through strict `inspect_cad` and `propose_plan`
tools. The installed Codex app-server exercised these tools with a forced local
provider, actual CadQuery/OCCT geometry, and no provider credentials. This is
LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE, not model-generated or canonical acceptance.

Each proposed node names one frozen part or assembly inspection, workers and
predecessors. Its required part/pose/mate/stability/inspection obligations are
resolved from the immutable CAD goal; model input cannot supply a reduced
requirements list, capability grant or completion state. The full goal remains
28 parts, six assemblies, 34 task nodes and 96 required checks. The compact
proposal fits the driver's existing 8192-byte bound. Inspection pages preserve
exact parts/mates, SI assembly-local geometry, goal identity and all requirements.

Nominal validation reuses the original kernel checks: support dependencies,
acyclicity, finite stock, complete coverage, manifest-bound nominal payload and
reach, required two-arm panel support and inspection capabilities. The result
always states `committed: false`, `physicalEffectVerified: false` and runtime
feasibility NOT_CHECKED. Its digest binds the exact proposal, design, trusted
nominal capabilities and stock. It stores no authoritative plan/projection.

Six focused cases passed in 3.715 seconds at the final source snapshot. They
cover all paged requirements, two different full proposals, deterministic retry,
missing/duplicate/cyclic/support-free/solo-panel/changed-goal rejection, authority
and requirement injection, invalid names/cursors/nonfinite inputs and missing
or duplicate stock. The real installed driver passed a complete proposal to the
CAD handler and returned its nominal result without credentials. These tests
use explicit nominal test capabilities, not claims that current G1 bases have
arms. Nine relevant source files matched before/after the final check. Scoped
Ruff format/lint passed. Intermediate red/green source preimages were not saved;
the retained outputs and final source-bound run are distinguished.

[Evidence packet](evidence/cad-planning-tools-20260917.tar.gz) and
[hash manifest](evidence/cad-planning-tools-20260917.json) retain the attempts,
source snapshots, synthetic provider output and installed driver identity.

Canonical plan admission, revision persistence, real capability resolution,
current energy/route feasibility, runtime activation and LIVE alternative-plan
qualification remain required SW-14 integration work. The existing G1 launcher
is unchanged and does not advertise these tools. Full root gates and independent
review belong to the combined delivery checkpoint; no repeated full suite ran.

Review closure: independent Standards and Spec reviews of `ee93446a` found one
input-compatibility defect: JSON-schema integer `1.0` was valid but Python slicing
rejected it. The adapter now normalizes the validated limit to `int`. The public
tool regression failed before the fix and passed afterward; scoped format/lint
also passed. [Correction evidence](evidence/cad-review-closure-20260917.json)
retains outputs and corrected source. The red source preimage was not retained.
No additional full-suite run was performed for this one-line correction.
