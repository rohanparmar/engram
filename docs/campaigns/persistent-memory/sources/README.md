# Engram + Homewalk demo build specification

A repo-grounded implementation plan for the captured-home, persistent-memory, failure-recovery and semantic-transfer demo.

**Baseline:** Engram `86278a18…` and Homewalk `fceb11b0…`. **Status:** proposed, not executed.

Start with `IMPLEMENTATION_SPEC.md`. `INTERFACES.md` specifies the cross-repo boundaries. `DEMO_TASKS.jsonl` contains 52 tasks with dependencies, existing/proposed paths, implementation changes, acceptance tests and approval constraints. `BUILD_ORDER.md` shows the computed dependency waves. `ACCEPTANCE_MATRIX.md` defines what must actually be demonstrated. `SOURCE_AUDIT.md` links the inspected source evidence.

Run the included structure check:

```sh
python3 validate_demo_bundle.py
```

This validates the planning bundle, not Engram or Homewalk. It checks task identities, required fields, dependencies, ordering, path hygiene, schema conformance when `jsonschema` is installed, and missing source references. It does not run repository tests, certify device support, establish reconstruction quality or measure memory advantage.

The new task IDs are a planning overlay, not canonical Homewalk IDs. Do not pass this JSONL directly to `homewalk_taskctl.py`, rewrite either normative task graph to unblock work, or equate campaign slices with full canonical task acceptance. C-01 requires explicit mapping and any necessary sequencing/RFC approvals first.

Paths and commands marked proposed are to be implemented. Existing code should be inspected again at implementation time to account for changes after the pinned heads. No repository files were modified in preparing this bundle.
