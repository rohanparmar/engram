# engram-skill

`engram-skill` is the pure prototype seam between a body-independent semantic
procedure and a robot's local skill manifest.

`bind(procedure, robot, target)` validates definitions, checks mobility,
manipulation, payload, sensors, effects, and safety ceilings, then either
returns a deterministic `BoundProcedure` or a typed incompatibility report.
Compatible skill selection is stable by skill ID/version, independent of
manifest input order. Optional slots may remain explicitly omitted; required
slots fail closed.

The bound result contains semantic goal/precondition/constraint/checkpoint/
recovery data, selected skill identities, source and binding hashes, and the
prototype BehaviorTree.CPP document. `SkillContract::embodiment_payload` stays
manifest-local by design, so controller gains, trajectories, calibration, and
actuator commands cannot leak into portable procedural memory through this
interface.

Run focused proof with:

```text
cargo test -p engram-skill
cargo run --quiet -p engram-skill --bin engram-skill-demo
```

Formal EMP Skill IR, immutable procedure persistence, coordinate-frame and
privacy compatibility, real BehaviorTree.CPP loading, ROS binding, execution,
Outcome linkage, and cross-embodiment benchmarks remain later tasks.
