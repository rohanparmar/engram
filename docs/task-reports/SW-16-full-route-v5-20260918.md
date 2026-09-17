# Separate finite travel and corner rotation

The fresh v4 route correctly failed its first west-corridor corner at the
5000-tick deadline. A 1.83 m translation plus final 90-degree rotation reached
the frozen pose bounds only at the deadline, leaving insufficient stopped dwell.
The retained actual native log preserves the FAILED state. Its source inventory
matches commit 786e2765; no pose or success was manufactured.

The additive immutable construction-full-v5 tuple separates every empty final
corner turn from translation, alongside v4's initial reversal split. Each step
retains 5000 ticks, the unchanged 0.45 m/s command cap, unchanged physical drive
limits and unchanged stopped/pose acceptance. There is no controller tolerance,
collision, actuator, speed or deadline increase. Original stock and the full
34-parent/96-requirement goal are unchanged. The resulting material has 735
bindings and 89 tasks (54 L1 approach tasks plus service), at most 29 staged
operations per original parent. These fit the existing v6 bounds of 1024
bindings, 64 ancillary tasks, 128 total tasks and 32 stages per parent.

The real installed-launcher integration also exposed two material contract
errors. Each binding now carries exactly one operation-specific effector slot
and procedure version, matched by its robot's manifest skill version. Private
TaskDefinition resources exclude reserved task/robot names; the existing trusted
compiled bootstrap derives those exact owner resources, including cooperative
partners and service recipients. The generator does not add authority.

The exact compiled `engram-swarm prepare` command passed with this material:
735 derived bindings, 89 tasks, 835025 raw GatewayInitialize bytes, 1113636 JSON
stdout bytes, 593741 private-identity input bytes and 589990 material JSON bytes.
The native frame remains below its existing 1 MiB bound. The JSON stdout exceeds
the old wrapper's 1 MiB bound; the coordinator owns the explicit full-only 2 MiB
wrapper change. No wire frame or legacy allowance is widened here.

Seven route/material/native scene/importer checks passed in 4.328 s after the
new corner and reserved-resource REDs. The scene again contains exact 81 body
identities, 111 compiled primitives, 28 CAD meshes and nine fixed fixtures.
Exact raw logs and the v4 failure/source inventory are archived under
`tests/swarm/full_material/evidence/route-v5`. A fresh v5 native run is currently
executing the entire original plan through public bounded commands. Passing
individual stages is physical component evidence, not canonical acceptance or
a completed final goal. Root gates, independent review, connected owner/native
acceptance and headed renderer checks remain separately reported.
