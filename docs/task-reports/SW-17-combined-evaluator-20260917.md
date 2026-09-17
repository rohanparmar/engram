# SW-17 declared service inventory

Status: IN_PROGRESS; independent evaluator compatibility only.

The explicit combined construction/service manifest permits exactly its ten
physical battery pack bodies alongside the original 28 CAD parts. The evaluator
recompiles the pinned installed source to establish pack geometry, mass, inertia,
collision masks and connector identities. It does not learn expected geometry
from the evaluated World. Legacy construction evaluation retains its original
inventory. The result records the selected service manifest.

The new combined test and five original evaluator tests passed in 147.246 seconds.
The combined test rejects a wrong manifest and changed pack geometry, accepts the
declared loose-part inventory, and retains failed physical goal checks and
NOT_EVALUATED operational inspection. A subsequent combined rerun with 18 model
tool tests passed 19 tests in 5.923 seconds. These are development checks;
full assembly, canonical inspection and final acceptance are not established.

Standards review found that mutable geometry ownership needed an explicit check.
The signature now refuses a pack geometry assigned to another body; the native
mutation regression passed in 2.519 seconds.
