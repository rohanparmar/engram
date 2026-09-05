# Local Homewalk profiles

These exact-byte JSON inputs are new Engram-owned C-03 implementation drafts,
not recovered source documents and not qualified deployment configuration.
`LOCAL_UNQUALIFIED` and `SIMULATED` are mandatory. Unknown and duplicate fields
fail closed. SHA-256 covers the whole file including whitespace. Existing Event,
procedure/binding and world-projection hash profiles are unchanged.

## World semantics

The existing seven predicate/profile pairs remain independent:

| Predicate | Existing projection profile | Applicability and supporting evidence |
|---|---|---|
| owned_by | OWNED_BY_V1 | Human teaching/review, with conflicting reports retained; pixels do not prove ownership |
| normal_location | NORMAL_LOCATION_V1 | Taught default/preference, never overwritten by an observed location |
| observed_at | OBSERVED_AT_V1 | Last-seen anchor with exact source frame, time and qualified evidence; not eternal current location |
| inside | INSIDE_V1 | Supported containment observation, not inferred from a label |
| on | ON_V1 | Supported surface/contact relation, not merely image co-occurrence |
| in_room | IN_ROOM_V1 | Evidence-backed room membership with source/frame lineage |
| traversable | TRAVERSABLE_V1 | Boolean local observation with a finite world-valid interval; current clearance/body checks still required |

Ownership and natural-language permission markers cannot create Authority.
Missing clock/frame/identity/geometry qualification cannot become an actionable
fact. `maximum_observation_age_ns` contains independent optional nonnegative
integer nanosecond bounds. `null` or absent means unknown, not unlimited or zero.
The same rule applies to `maximum_clock_uncertainty_ns`. Declaring a bound or
parsing a pin is not proof that its measurement/qualification exists. Actual
source-bound validation and action-time applicability are E-05/E-08/E-14 duties.
No existing belief status or starter adjudicator meaning changes here.

## Recovery configuration

`artifacts` has at most one pin per role: scene, runtime, robot_manifest, model,
prompt, tool_schema, primitive_catalog, clock_qualification, frame_qualification,
quality_profile. Each pin has `role`, an ASCII graphic `version` (1..256 bytes)
and lowercase 64-digit `sha256`. Hashes reference exact retained artifact bytes;
the canonical robot manifest uses its explicitly named local storage bytes, not
the unverified protocol-declared content hash. No endpoint, executable, token,
code, motor trace or simulator private ID is accepted in this document.

The shipped catalog is empty: no new primitive is enabled. Missing model,
runtime, scene, robot, quality and catalog inputs remain explicit. The evaluation
plan preserves the original minimum of 40 held-out triples; positive steps,
model-token and wall-time budgets must be supplied before evaluation. They are
unknown here. Automatic activation is forbidden by this unqualified profile.
Neither model promotion nor a stable protocol release is performed.

## Canonical body declaration

`BodyRequirements::decode_exact` accepts the closed
`engram.homewalk-body-requirements/v1` profile: required `sensors`, `effectors`,
`skills`, `coordinate_frames` arrays (distinct 1..256-byte ASCII tokens, at most
256 per list), canonical nonzero `privacy_class`, optional
`minimum_payload_grams`, optional positive `available_clearance_width_mm`.
Quantities must be exactly representable nonnegative integers at most 2^53-1.
An omitted quantity is not a requirement; the trusted procedure/scene owner must
derive all required quantities, not accept a planner dropping them.

The additive canonical RobotManifest `payload_and_reach_limits` extension is
`homewalk_limits_v1`, a Struct containing only `maximum_payload_grams` and
`minimum_clearance_width_mm` numeric integers with explicit units. The latter
is the body's required route width including its declared clearance envelope.
No legacy opaque key is guessed or converted. Required missing, fractional,
unrecognized or insufficient values reject structural compatibility. Sensors,
effectors and skills must be AVAILABLE; DEGRADED is not AVAILABLE. Frame and
privacy requirements must match the canonical manifest.
Every required sensor's privacy declaration must also match the requested class.
Global robot support cannot widen a sensor's narrower declaration. This local
profile uses exact class equality, not an invented ordering between privacy
categories; transfer across different classes remains conservatively unresolved.

Passing this structural check establishes neither the truth of the declaration
nor a binding/Decision. E-11/E-13/E-14 must also check actual measured receipts,
current scoped active-manifest generation/storage digest, exact Skill IR source
and binding, profiles, scene/runtime/model/prompt/tools, policy and memory state.
A changed digest must invalidate a dependent cached Decision at its owner; a
different file hash alone is not evidence that dispatch cache invalidation ran.

The current files intentionally cannot qualify captured/live mode. Preserve
`LIVE_PREREQUISITES_NOT_QUALIFIED` until owner-verified prerequisites exist.

## Opt-in Homewalk source profile

`homewalk-source-profile.json` is a synthetic local example, not credentials or
an automatically registered source. Pin a private edited copy with
`ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_FILE` and
`ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_SHA256` in the local Hub. Both are required;
the separate `ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE`/`SHA256` pair is also required.
Tenant/site/operator/purpose must match the running Hub. The empty simulator
allowlist rejects every robot; capture/HUMAN/MODEL never borrow robot identities.
Execution mode constrains simulation, not the provenance/qualification of an
uploaded capture. The profile does not mint keys, activate policy or grant
permission. Keep it separate from the frozen fixture source policy.
