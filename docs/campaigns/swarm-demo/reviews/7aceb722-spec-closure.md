Spec closure — configured HTTP scope

Base: c92cf6e46440ae894684dc3e16783090076d57c5.
Head: 7aceb722dd5244ceff72ed2ec10ee1286731a294 (direct-parent, correction-only diff).
Read-only fixed-source and evidence review; no tests or builds rerun.

The configured-run P2 from `/tmp/engram-http-c92cf6e4-spec.md` is closed. No new defect or scope creep found.

INTERFACES §1 requires “exact version, stable ID and scope/lineage” and identities from authenticated configuration; §4 includes run_id in simulation identity. `context.rs:26–69` adds a narrow owner check against the admitted immutable mission definition, comparing the complete Scope rather than only mission ID. Existing public-role, current source, worker binding/generation and manifest checks are reused. The operation returns no projection or authority and does not widen privileged `read` access or depend on a context-page byte budget.

`mission.rs:523` invokes this check while holding the owner before either assignment or skill mutation and before native clock sampling. The actual mutation retains its separate transactional current-authority check. The precheck does not replace canonical admission or authorize a later dispatch; its cross-transaction comparison concerns an immutable definition.

Retained real TCP/PostgreSQL reds show wrong-run assignment and skill returning202, advancing mission sequence and retaining receipts; skill sampled the clock. Greens return403/SCOPE_DENIED with complete MissionSnapshot equality, original-key found=false and zero clock calls. All23 route tests pass (5.33s), including valid requests, recovery, expiry/revocation and response budgets.

Verified packet SHA256 2a6cb05179ff8f9be8c9e40450c5dd43b794d8386b34120c13afdf55c23fd84a, uncompressed digest, all375 files, five exact fixed-source copies and11 dependencies. Original evidence archive and manifest remain byte-identical. Scope assertions and observed red/green values agree with the retained source.

The controlled clock fixture is still component evidence. SW-13’s live-model/native-effect/viewer acceptance, operative approval and root integration remain separate; this closure makes no LIVE/G1 claim.
