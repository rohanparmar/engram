# E-05 Homewalk memory integration

Status: in progress; user-assigned integration, not campaign acceptance.
Base: `4c434a67f26f92a29d45c78b87ab7e7f858ea780`. Initial checkout clean; fetched
remote main matches. Open PR221 at `c3a9a8e` owns hosted validation repairs; its
branch/worktree is preserved and not folded into this integration.

The shared executable handoff and acceptance cases live in the existing
[native import client contract](../../specs/homewalk-demo/v1/native-import-client.md#shared-producer-to-memory-integration--12-september-2026).
Homewalk coordination source `f4dee5c` is acknowledged. No producer return fixture
or cross-repository runner result is available in the inspected handoffs.

Agreed test seam: user-requested public configured receiver and fresh authorized
client. Compose existing canonical identity, Claim, source/evidence and current
consent owners. PROPOSED teaching remains human attribution; observations need
their own source/measurement qualification. No forced Belief promotion.

Initial evidence: clean worktree, fetched heads, open PR inventory, Homewalk
handoff/PR65, and source inspection of receiver/qualification/teaching/read owners.
Documentation checkpoint has no implementation acceptance. Required gates remain
narrow seam tests, `just fmt`, `just lint`, `just test`, restart/authorization
acceptance and independent fixed-point review. Joint cases remain NOT_RUN.

Initial compatibility/safety/provenance: documentation only; no contract, generated
binding, policy, consent, migration, physical dispatch, model promotion, dependency
or capture redistribution change.
