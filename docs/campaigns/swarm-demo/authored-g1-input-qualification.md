# Authored C1 setup material

This bounded helper supplies original declarations for C1 Navigate in the
authored worksite. It prepares candidate data and provisions the existing
mission owner; it does not activate Cedar, assign work, dispatch, invoke a model,
award an Outcome or complete G1. The original source handoff remains unchanged.

## Composition and startup order

`services/inspector-api/src/swarm/authored_g1.rs` exposes
`authored_c1_navigate(&GatewayInitialize, &[SimulationWorkerBinding], Uuid,
Timestamp) -> Result<AuthoredG1Material, BootstrapError>`. The UUID is the
retained Procedure ID and the timestamp is retained manifest issuance time.
The input is the launcher's exact imported native configuration with empty
skills and its existing worker/robot/sensor identity mapping. No identity, key
or clock is generated in this production helper. It rejects another scene,
physics/model/static tuple, malformed/duplicate roster or invalid manifest.

The output contains existing canonical manifest/artifact pairs, one task and
skill binding, the verification profile and exact public preimages. Pairs and
manifest declaration preimages retain native roster order. The launcher joins
each manifest to the same robot ID and its retained private sensor key using
the existing `ManifestInput`. It retains the returned public bytes alongside
the original private `G1BootstrapInput` material for restart.

`bootstrap::prepare_native_initialize(&GatewayInitialize, &TaskDefinition,
&SimulationSkillBinding, &[ManifestInput])` constructs the exact native bytes
without a boot ID. It extracts the existing C1 binding/digest/resource logic;
native initialization and final owner profile validation remain authoritative.
It rejects already populated skills and invalid binding/lease bounds.

The launcher first prepares and retains those bytes, initializes the actual
native host, obtains its authenticated boot, then supplies that boot to
`G1BootstrapCandidate::build`. Final construction invokes the same pure native
preparation and must reproduce the retained bytes exactly. There is no invented
boot or Rust clock epoch. A fresh authenticated gateway clock remains necessary
at later dispatch. The coordinator owns the public module exports and launcher.
The six original candidate accessors also carry the coordinator's `must_use`
annotations so exported library compilation retains its Clippy contract.

## Exact authored scope and provenance

The tuple comes from `demo/swarm/physics/g1-profile.json`, the imported
`demo/swarm/assets/authored-worksite-v1` package and the native geometry metadata
in `demo/swarm/robots/g1-visuals.json`. The helper compares the supplied hashes
and exact static recipe bytes; it does not use the visual export as an authority
manifest. The existing native importer/initializer independently revalidates
the imported files and actual composed model.

The raw physics JSON SHA-256 is
`de2ebc10b1fe9ef3908711ddab5ca9159e77ddb893ab9c0804085b62321b10ee`.
Its semantic `WorldProfile.sha256` is
`652557cecd867388de21a7b643735a9b4299c20373e9b873630c3af5690a3973`.
Those distinct identities retain their existing meanings. Source/scene/model
hashes and exact source copies are retained in the qualification packet.

Only C1 exposes the selected Navigate Procedure and wheel-drive capability.
Every base declares its actual odometry and three geometric proximity sensors.
C3 has no ordinary skill. Frame names match the original native geometry's
world/base/wheel identities; no dynamic world-to-base transform is frozen as an
immutable manifest fact. No arms, lift, payload, custody, commissioning, trained
local model, certificate, signature or cloud capability is claimed.

`demo/swarm/missions/g1-c1-navigate-v1.json` is the exact named goal and verifier
preimage, including its final newline. Its SHA-256 is both the goal digest and
the declared verifier-profile digest. The Procedure is the owner's supported
single parameterless effector slot: its opaque `content_hash` remains empty;
the binding computes SHA-256 over its exact protobuf bytes.

The destination is the profile's work-c1 XY=(1,-2), with the profile's yaw.
Navigate uses planar XY; the target's zero Z is unused by this verifier, not a
claimed chassis altitude. Speed is 0.65 m/s, dt is 1/500 second and the duration
is bounded to 5000 ticks/10 seconds. The only authored task resource is
`zone.work-c1`; the existing owner also reserves the task and robot.

Verifier tolerances match the source profile by exact floating-point bits. Its
stopped interval is 100 ticks; maximum age is 50 ticks, applied by the owner to
the newest observation. The explicit 0.02 m uncertainty ceiling is a modeled
acceptance limit. Native xbody pose/velocity are ideal, noiseless and zero
latency. These declarations do not establish calibration, wheel-odometry drift,
complete ray coverage, global planning or physical hardware ratings.

## Manifest identity limits

Each `RobotManifest.content_hash` is SHA-256 over the returned exact local JSON
declaration preimage. That named local format binds the robot/issuance/Procedure
and source artifact identities. It does not define the protocol's unspecified
canonical hash/signature preimage. `SafetyProfile.content_hash` is SHA-256 over
the same named mission artifact, whose stop conditions distinguish controlled
contact/obstacle braking from native fault pause; it does not claim an instant
hardware stop. The separate `ArtifactVersion.content_hash` is the existing
validated known-field protobuf storage SHA-256. Signatures/certificates remain
absent and database registration retains `integrity_verified=false`.

The candidate Cedar bundle is still separate reviewable data. Local candidate
source admission, operator role and passing setup tests confer no human policy
approval. The helper never calls `configure_execution_policy`; the coordinator
must obtain approval for the final exact operative bundle/run before activation.

## Observed qualification and limits

Pure tests check exact authored mappings/bounds, actual geometry frame names,
local versus storage identities, invalid issuance/source/roster refusal and
boot-independent byte identity. The actual process proof initializes the
original native worksite from the Rust-prepared bytes, authenticates a driver
read, checks actual boot/current tick/four C1 sensors, then constructs the final
candidate from that real boot. That native process ends after the read: the test
does not dispatch using its ended session.

The same candidate then provisions all seven actual PostgreSQL registrations
and repeats exact setup. Database checks confirm zero operative policies, zero
execution requests and zero integrity-verified manifests. Existing bootstrap
tests, including failure paths and cold read/rebuild, remain in the full suite.
Synthetic OS-random fixture identities/keys are confined to tests; production
imports no test fixture. No private credential enters the retained packet.

Evidence under `tests/swarm/bootstrap/evidence/authored-input-review.*` includes
the missing-API red, the native-proof evidence-path error and its correction,
Clippy findings and corrections, terminal checks and fixed source snapshots.
Root gates, independent review, ongoing native/model orchestration, success and
failure Outcomes, viewer acceptance and operative approval remain separate
coordinator-owned requirements. No LIVE time was consumed by this slice.
