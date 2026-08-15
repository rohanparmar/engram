# EMP-RFC PROPOSED-M3-008: ROS 2 adapter canonical input and invocation recording

- **Status:** Draft
- **Implementation task:** `M3-008` (`TODO`)
- **Authors:** Engram contributors
- **Created:** 2026-08-15
- **Discussion:** Pending; no discussion thread has been assigned
- **Supersedes:** None
- **Superseded by:** None
- **Normative force:** None until accepted by the RFC process

## Summary

M3-008 requires configured live ROS 2 inputs and MCAP replay to produce equal
canonical event semantics. ROS transport metadata does not supply a durable
cross-process source identity, a portable sequence, or Engram clock
uncertainty. The task also does not say whether mapping services and actions
means invoking, serving, or observing them.

This Draft proposes three linked candidate choices:

1. both live subscriptions and direct MCAP reads construct one versioned,
   transport-neutral `CanonicalRosInput` before calling the same pure mapper;
2. the first supported mapping profile requires application-level event,
   source-session, and sequence material that is present in both paths, plus an
   authenticated and fresh clock-uncertainty attestation; and
3. service and action support means authorized **invocation** through generic
   clients, with request, result, timeout, and cancellation state recorded as
   events. It does not mean passive protocol sniffing or hosting generic ROS
   service/action servers.

These are review candidates, not accepted EMP semantics. This document changes
no protocol, generated binding, runtime, task status, or locked decision. The
dependencies `M3-002`, `M3-007`, and `M1-005` also remain `TODO` in the task
graph.

### Non-normative implementation note — M3-008B

The bounded M3-008B candidate implements a smaller pre-mapping seam named
`CapturedRosInput`, not the proposed `CanonicalRosInputV1`. Live DDS and a
rosbag2-backed direct MCAP reader populate the same frozen binding plus exact
serialized bytes while retaining separate transport provenance. This proves a
real shared byte-content path but does not decide any OPEN identity, mapping,
clock, transform, artifact, or Event-equality question in this Draft.

The pinned Lyrical rosbag2 public reader exposes stored bytes and topic metadata
but drops physical MCAP record coordinates and commonly surfaces sequence zero.
It also permits an absent type-description hash. The candidate therefore uses
only a matched-record index, treats sequence as optional, and preserves an
empty hash without claiming it satisfies the proposed non-empty-hash rule. A
rosbag2 exhaustion is explicitly unverified rather than represented as clean
EOF, and every detected failure is terminal until reopen. A
production direct-artifact adapter remains future work: it must use the pinned
low-level MCAP API or an equivalent reviewed interface, bind coordinates to an
authorized artifact digest, validate channel/schema/QoS/hash facts, enforce
resource bounds before upstream allocations, and quarantine partial reads
until verified EOF.

### Non-normative implementation note — M3-008C

On 2026-08-15 the user authorized one bounded implementation objective: an
`ExactEventWire` relay whose ROS application envelope carries one
already-authored exact `EventEnvelope` wire. The relay may bound and unwrap
that wire, compute `AppendEvents` framing metadata, and resend the identical
bytes. It must not construct, normalize, re-encode, sign, or infer Event
fields. This authorization does not accept `CanonicalRosInputV1`,
`ros-semantic-v1`, conventional ROS mappings, clock/tf2/invocation semantics,
or this RFC.

`ExactEventWire` is a local byte-preserving implementation type. Its contents
remain candidate input: byte preservation alone is not evidence of canonical
meaning, source policy, integrity, authority, or durability. Only engramd may
return the bounded local admission result, and only `ACCEPTED` or `DUPLICATE`
resolves that candidate durably for this development profile.

## Motivation

The task requires `rclcpp` lifecycle nodes, configured topic/service/action
mapping, tf2 and clock uncertainty capture, local engramd gRPC writes, live/MCAP
semantic equivalence, restart behavior, and transform-missing evidence. The
current machine contract requires robot events to carry a complete
`robot_id`/`robot_boot_id`/`source_sequence` tuple and treats
`clock_uncertainty_ms` as source-owned. It does not define a ROS-specific way
to obtain either value.

The official Lyrical RMW contract permits an unsupported publication sequence
and guarantees a publisher GID only within its local context. The normal
Lyrical rosbag2 recorder path does not retain that RMW sequence in the message
it writes. Replaying a bag through DDS also creates a new receive context.
Consequently, DDS identity, DDS sequence, callback arrival order, and a replay
receive timestamp cannot be Engram identity or equality inputs. See the
[Lyrical RMW metadata contract](https://github.com/ros2/rmw/blob/6ee021878d4fd2f62098e10cda1bfc2d8304e02c/rmw/include/rmw/types.h)
and the
[Lyrical rosbag2 recorder source](https://github.com/ros2/rosbag2/blob/9dbf706e65dc2bffda19bc67cdc33371982a5339/rosbag2_transport/src/rosbag2_transport/recorder.cpp).

ROS time and tf2 also do not provide a bound for Engram's
`clock_uncertainty_ms`. Message age measures transport or processing delay, not
clock error, and zero is a factual claim rather than an unknown-value marker.
The adapter therefore needs an Engram-owned clock authority and freshness
rule.

Finally, generic topic, service, and action APIs are different contracts. The
Lyrical tree supplies a serialized
[`GenericSubscription`](https://github.com/ros2/rclcpp/blob/76dd3604043681ad204bffe6e2611218591b3d6f/rclcpp/include/rclcpp/generic_subscription.hpp),
an introspection-backed
[`GenericClient`](https://github.com/ros2/rclcpp/blob/76dd3604043681ad204bffe6e2611218591b3d6f/rclcpp/include/rclcpp/generic_client.hpp),
and a
[`GenericClient` for actions](https://github.com/ros2/rclcpp/blob/76dd3604043681ad204bffe6e2611218591b3d6f/rclcpp_action/include/rclcpp_action/generic_client.hpp).
Those APIs do not establish who may invoke an effect or what event constitutes
a physical outcome.

An RFC is necessary because choosing identity, equality, clock authority, or
effect invocation semantics would affect public event meaning, compatibility,
and physical-action safety. Code must not settle those choices implicitly.

## Detailed design

Everything in this section is a candidate profile whose decisions remain
**OPEN**. `MUST`, `SHOULD`, and `MAY` describe what would be required if the
profile were accepted; they do not create current normative force.

### 1. Contract boundary and lifecycle

The adapter would be a C++20 `rclcpp_lifecycle::LifecycleNode`. ROS 2 remains an
adapter; EMP Protobuf and local engramd gRPC remain the machine boundary. The
adapter would never write the site database directly.

The proposed lifecycle boundary is:

| State or transition | Candidate behavior |
|---|---|
| Construction | Establish local object invariants only; create no data-plane subscription and make no engramd call. |
| Configure | Validate the complete mapping manifest, exact type support and type hash, source binding, clock authority, tf2 requirements, queue limits, and engramd channel. Any missing required authority fails configuration. |
| Inactive | Admit no managed-topic input and issue no functional service/action call. Topic QoS, not Engram, determines what ROS retains while inactive. |
| Activate | Revalidate clock freshness, then atomically open the current lifecycle generation for admission. |
| Deactivate | Atomically close admission, disable callbacks, then bounded-drain or durably hand off already accepted work under an explicit policy. |
| Cleanup | Release subscriptions, clients, tf2 state, queues, workers, and channels so a new configure starts without stale state. |
| Error or shutdown | Close admission, preserve already durable work, report the typed failure, and complete bounded cleanup. |

This follows the
[ROS managed-node lifecycle design](https://design.ros2.org/articles/node_lifecycle.html)
and the reviewed
[Lyrical lifecycle-node API](https://github.com/ros2/rclcpp/blob/76dd3604043681ad204bffe6e2611218591b3d6f/rclcpp_lifecycle/include/rclcpp_lifecycle/lifecycle_node.hpp).
The exact transition deadlines and drain policy remain open.

A subscription callback would perform only bounded capture and nonblocking
enqueue. Decode, semantic mapping, tf2 waiting, hashing, Protobuf construction,
engramd RPC, retries, and durable acknowledgement would execute outside ROS
executor callbacks. Queue admission would be bounded by item count, aggregate
bytes, single-message bytes, and age. ROS executor order would never be treated
as canonical order. The official
[Lyrical executor documentation](https://github.com/ros2/ros2_documentation/blob/a2e2c279b5ef9305e9379bc00636ea00f91857b1/source/Concepts/Intermediate/About-Executors.rst)
states that the executor observes readiness rather than a complete queue and
does not provide the ordering contract Engram needs.

### 2. `CanonicalRosInput` candidate

`CanonicalRosInput` would be an adapter-internal, immutable value. It would not
be added to EMP Protobuf by this RFC. Live subscriptions and direct rosbag2
storage reads would populate exactly the same version before invoking one pure,
versioned mapper:

```text
map_ros_input(
  CanonicalRosInputV1,
  AcceptedRosMappingProfile,
  AcceptedClockAttestation,
  ExactTransformInputs,
) -> RosEventCandidateV1 | TypedFailure
```

The proposed value contains the following facts. A value with a missing
required field is invalid; absence is not converted to an empty string, zero,
or inferred default. `CanonicalRosInput` is the common raw-input interface; the
shared mapper, rather than either transport adapter, decodes application
identity and semantic time from its exact bytes.

| Field group | Candidate contents |
|---|---|
| Contract | literal `engram.ros.canonical-input/v1`; mapping profile ID, version, and content digest |
| Endpoint | exact resolved topic; exact ROS interface type; serialization format; non-empty ROS type-description hash |
| Payload | owned exact serialized message bytes and exact byte length |
| Configured binding | immutable RobotManifest source-binding ID and mapping-profile digest; no mutable discovery-derived authority |
| Transport provenance | source/send timestamp when supplied; original receive/log timestamp; offered QoS metadata; live or direct-MCAP origin |
| Capture coordinates | direct-MCAP channel and physical-record coordinates when present; absent for an unrecorded live input rather than fabricated |

The shared mapper would decode application event ID, application source ID,
robot boot/session ID, source sequence, and observed time from reviewed fields
in the exact configured message schema. The immutable RobotManifest mapping
would bind the registered robot/source identities, exact endpoint, type hash,
field selectors, clock domain, and allowed event mapping. The mapper would
require message identity to match that binding. A ROS message cannot grant
Authority by claiming an ID.

The initial narrow profile would support only message types that carry all of
the following in a form the reviewed mapper can decode identically from live
bytes and MCAP bytes:

- a stable application event UUIDv7;
- a stable registered application source UUIDv7;
- a robot boot/session UUIDv7; and
- a source sequence that is monotonic and unique across that robot boot, as
  required by the current EventEnvelope idempotency tuple.

Conventional message types that lack this material would be unsupported by the
initial profile. A companion envelope, side channel, deterministic derivation,
or adapter-assigned sequence would require a later accepted profile. Topic
name, publisher GID, an optional RMW sequence, MCAP physical order, or mutable
discovery state would not substitute for application identity.

This strict profile exposes a current domain tension: independent application
publishers commonly have per-source sequences, while EventEnvelope uniqueness
is robot-boot-wide. Review must either require a robot-boot-wide allocator,
define a compatible session model, or change the public identity contract
through the EventEnvelope RFC process. This Draft does not choose a hidden
composition rule.

The direct-MCAP path would use rosbag2 storage APIs to read exact bytes and
metadata into `CanonicalRosInput`. `ros2 bag play` would remain a separate DDS
integration test, not the semantic-equality oracle. Lyrical's MCAP mapping
preserves log time, publish time, sequence, serialized bytes, channel metadata,
and the topic type hash, subject to the limitations documented in the
[Lyrical MCAP storage source](https://github.com/ros2/rosbag2/blob/9dbf706e65dc2bffda19bc67cdc33371982a5339/rosbag2_storage_mcap/src/mcap_storage.cpp).

### 3. Semantic-equality profile

The phrase “canonical events equal” is currently ambiguous because
`recorded_at`, HLC state, trace identity, durable evidence coordinates, and
signatures can legitimately differ between a first live admission and later
raw-evidence replay. This Draft proposes equality over a named
`ros-semantic-v1` projection, not byte equality of independently created full
EventEnvelope values.

For each input, both paths would have to produce byte-identical deterministic
serialization of:

- application event ID and the complete
  `(robot_id, robot_boot_id, source_sequence)` idempotency tuple;
- registered `source_actor_id`;
- mapping profile ID, version, and digest;
- exact ROS type, type-description hash, serialization format, and a digest of
  the exact serialized ROS bytes;
- Event `observed_at` and the accepted clock-attestation identity, epoch,
  sample sequence, clock domain, and uncertainty bound;
- Event type, schema version, typed canonical payload, causal parents, privacy
  class, and retention class; and
- exact transform inputs or the same typed transform failure.

The comparison would key collections by the stable application identity tuple
and then compare each projection. Input arrival order, DDS GID, RMW sequence,
live callback generation, adapter queue position, MCAP record offset, MCAP
channel ID, and ROS receive/log time would be transport provenance and excluded.

The following EventEnvelope or operational values would also be excluded only
because they are owned after semantic mapping or are run-local:

- `recorded_at` and the local HLC value assigned at first durable ownership;
- transport trace/span identifiers;
- append receipt, retry, and connection metadata; and
- an evidence locator that exists only because one path reads an MCAP object.

`clock_uncertainty_ms` itself is not excluded. Both paths must resolve the same
historical attestation and therefore the same uncertainty. An MCAP-derived
evidence reference may be compared in a separate evidence-association profile
after [the M1-005 semantics](proposed-m1-005-mcap-evidence-catalog.md) are
accepted.

This profile would not permit “approximately equal,” field-by-field floating
tolerances, unordered JSON comparison, or decode-and-discard of unknown fields.
Payload canonicalization and transform numeric representation must be specified
per mapping profile. A difference returns a stable diagnostic naming the first
contract field that differs.

Review must decide whether this semantic projection satisfies M3-008 or whether
the acceptance criterion requires full EventEnvelope byte identity. If full
identity is required, the RFC must additionally assign deterministic ownership
for `recorded_at`, HLC, trace ID, evidence references, integrity metadata, and
signing without weakening the current EventEnvelope admission contract.

### 4. Clock-uncertainty authority and freshness

Clock uncertainty would come only from an authenticated, site-accepted clock
authority. tf2, ROS time, `/clock`, message age, callback delay, NTP/PTP presence,
or a configuration literal would not by itself be authority for the value.

The proposed clock-attestation snapshot contains at least:

```text
authority_id
authority_epoch
clock_domain
source_session_id
sample_sequence
valid_from
valid_until
maximum_error_ms
issued_at
integrity_profile
signature_or_authenticated_channel_receipt
```

The active RobotManifest/source binding would name the permitted clock domain
and accepted authority/profile. A site policy would set the maximum snapshot
age, maximum uncertainty, rollback behavior, and emergency-disable state.

The candidate live behavior is fail closed:

1. Configure verifies the authority identity, epoch, integrity, clock-domain
   binding, freshness limits, and representable uncertainty. Failure prevents
   configuration.
2. Activate requires a current attestation. Each admitted callback generation
   holds an immutable reference to the attestation used for mapping.
3. A monotonic local timer measures attestation age. Every mapping rechecks
   expiry and emergency-disable state before producing an event candidate.
4. Missing, unauthenticated, unknown-epoch, rolled-back, expired, mismatched, or
   over-limit authority closes admission atomically and produces a typed
   diagnostic. New input produces no canonical event and no zero-uncertainty
   substitute. Approved raw-evidence quarantine may preserve the source bytes,
   but quarantine does not mean event acceptance.
5. Recovery requires an accepted fresh snapshot and an explicit lifecycle
   transition. A new snapshot cannot be applied retroactively to inputs whose
   observation interval it did not cover.

For direct MCAP mapping, the recording or a digest-bound companion artifact
would preserve the historical attestation that covered capture time. Replay
would validate the historical validity interval and integrity; it would not
use today's clock sample. The replay wall-clock age of an otherwise valid
historical attestation is irrelevant. A missing historical attestation fails
closed rather than receiving a newly invented uncertainty.

An explicit attested value of zero would remain distinguishable from missing
authority and would be admitted only if the accepted site policy permits that
authority to assert zero. The envelope uncertainty and HLC source-clock
uncertainty remain distinct fields under the current EventEnvelope proposal.
Review must define whether one attestation supplies both or whether independent
authorities are required.

### 5. tf2 inputs and failures

A mapping that depends on transforms would declare exact source frame, target
frame, observation time, maximum wait, and transform-age requirements. The
adapter would capture both `/tf` and `/tf_static`; the static subscription would
use transient-local durability. The proposed mapper receives the exact
transform chain and timestamps used, not ambient mutable tf2 state.

Transform lookup would run outside subscription callbacks with a bounded queue
and deadline. Empty frame, unavailable transform, out-of-cache data,
connectivity failure, extrapolation, contradictory mapping, queue overflow, and
timeout would remain distinct typed results. None would become an identity
transform. The official Lyrical
[`MessageFilter` source](https://github.com/ros2/geometry2/blob/ee32a86f7808d6326893253ab83cec70c338a4b3/tf2_ros/include/tf2_ros/message_filter.hpp)
documents its queueing and failure surface, while the
[`Buffer` implementation](https://github.com/ros2/geometry2/blob/ee32a86f7808d6326893253ab83cec70c338a4b3/tf2_ros/src/buffer.cpp)
shows why blocking timeout lookup does not belong in the callback.

The initial profile would emit no semantic event when a required transform is
missing. Whether the raw input is rejected or quarantined remains a policy
decision; either outcome must be externally visible and reproduce identically
from the fixture.

### 6. Topic mapping

Every topic mapping would bind:

- an exact resolved topic and exact interface type;
- a required type-description hash and serialization format;
- one accepted source binding and mapping-profile digest;
- exact selectors for application identity, observed time, payload, and frame;
- QoS compatibility requirements;
- queue and transform bounds;
- privacy and retention classes; and
- the permitted Event type/schema triple.

Discovery could diagnose a mismatch but would not rewrite the binding. Unknown
types, fields, schemas, or type hashes fail before activation. The generic
subscription callback would own the bytes before returning; the reviewed
Lyrical API does not justify a zero-copy claim.

### 7. Service and action invocation — proposed choice

For the first M3-008 profile, “map configured services and actions” would mean
the adapter acts as an asynchronous **client** for explicitly requested
invocations. It would neither:

- passively sniff implementation topics and infer an authoritative request,
  result, cancellation, or outcome; nor
- host a generic service or action server on behalf of Engram.

An invocation must carry a stable application invocation ID, exact mapping
version, deadline, caller/source binding, and any authority reference required
by the accepted action policy. The adapter does not create Authority and does
not convert a learned proposal into permission. A protected invocation with
missing, expired, mismatched, or revoked authority fails closed before ROS is
called.

The proposed recording model is append-only:

| Interface | Events or evidence recorded |
|---|---|
| Service | invocation requested; request accepted for dispatch; response received; timeout/transport failure; cancellation or abandonment where the API permits it |
| Action | goal requested; goal accepted/rejected; bounded feedback evidence; cancellation requested; cancellation acknowledged/rejected/unknown; result received; timeout/transport failure; final result unknown after an unresolved restart boundary |

Every later record causally references the invocation request. Request bytes,
response/result bytes, exact interface type/hash, mapping version, timestamps,
and transport status are retained under the accepted privacy/evidence policy.
Action feedback volume is bounded and may be stored as raw evidence with
semantic summary events rather than one event per sample.

A ROS service response or action result records interface completion; it does
not by itself prove a physical-world effect. Physical outcome requires ordinary
post-observation evidence and the separate Outcome contract. Cancellation
request is likewise distinct from cancellation acknowledgement and from proof
that motion stopped.

Calls would be asynchronous, deadline-bound, and isolated from subscription and
lifecycle callback groups. Timed-out generic-service requests would be removed
from the pending set. Generic action goal handles would stop callbacks on
teardown or any path without a result callback, matching the documented
Lyrical API lifetime requirements.

Retries require an application invocation ID and an interface-specific
idempotency contract. The adapter must not automatically retry an invocation
that may have produced a physical effect. When restart leaves completion
unknown, it records `OUTCOME_UNKNOWN` or the accepted typed equivalent and
requires reconciliation rather than silently invoking again.

Serving and observation are credible later profiles, not compatibility aliases
for invocation. Each would require its own authority boundary, identity,
completeness guarantees, event schemas, lifecycle, and tests.

### 8. engramd restart and durable ownership

The adapter would call local engramd asynchronously with bounded backoff and
jitter. Connection loss cannot block a ROS executor callback. The term
“accepted” would be reserved for the existing durable edge ownership boundary;
RAM enqueue means only “captured for processing.”

On engramd restart, the adapter would resend only work whose durable state and
idempotency material make replay safe. It would never report acknowledged-event
loss as success and never create a second canonical effect for the same stable
application identity. Adapter-process restart is a separate failure mode. If
survival across that boundary is required, the implementation would use the
accepted edge durability contract rather than create an adapter-local database.

Queue-full, oversize, expired, mapping failure, type mismatch, transform
failure, clock-authority failure, RPC retry, duplicate, and acknowledgement
outcomes would each be externally visible. Exact limits and error codes remain
open.

## Compatibility

This Draft is documentation only. It adds no current compatibility obligation.

If accepted, `CanonicalRosInput` and `ros-semantic-v1` would be explicitly
versioned. Mapping-profile content would be digest-bound and immutable once
used to create an event. Unknown canonical-input, mapping, clock-attestation,
or equality-profile versions would fail closed. A new profile would coexist
with the old profile for its declared support window; it would not reinterpret
old events in place.

The proposal assumes the Draft EventEnvelope identity and time semantics in
[`0000-event-envelope-admission.md`](0000-event-envelope-admission.md). That RFC
is still pending. If it changes, this proposal must be revised before
acceptance. M1-005 selector, evidence-locator, nanosecond, and MCAP profile
decisions also remain open and cannot be imported by assumption.

ROS distribution names, apt repositories, package versions, and container tags
are not protocol negotiation. Implementation would pin accepted build/runtime
artifacts through Engram's lock and dependency-update process. Unknown ROS
types or hashes do not receive best-effort fallback mapping.

## Security, privacy, and safety

Application IDs inside a ROS message are claims to match against an
authenticated source binding, not credentials. DDS discovery metadata and
topic names do not grant source or action Authority. Non-development transport
must satisfy Engram's workload-identity and mTLS policy, and Event admission
must still pass the accepted schema, integrity, source-policy, privacy, and
retention gates.

The threat model must include spoofed source fields, type-hash substitution,
malicious serialized input, decompression and allocation abuse, stale or
forged clock attestations, replayed sequence values, callback races, queue
exhaustion, tf2 poisoning, MCAP substitution, unauthorized invocation, response
confusion, cancellation races, and crash-after-effect ambiguity.

Every input and intermediate queue is bounded. Unknown mapping, identity,
clock, transform, authority, or result state remains explicit and
non-actionable. Raw payload, transform, feedback, and MCAP evidence access obey
site sovereignty, privacy, retention, correction, and deletion policy. Metrics
and diagnostics contain stable reason codes and bounded identifiers, not raw
private payloads or bearer capabilities.

No service response, action result, transform, model output, or replay event can
authorize a physical action merely by existing. Deterministic policy and
current Authority remain ahead of physical dispatch, and protected effects are
reauthorized at the accepted commit boundary.

Acceptance requires non-conflicted protocol, robotics, edge, security/privacy,
and physical-action-safety reviewers. The RFC process and any locked-policy
approval apply before implementation can claim these semantics.

## Validation and observability

If accepted, the minimum evidence would include:

### Live/direct-MCAP equivalence

- One fixed Lyrical MCAP fixture with exact message definitions, type hashes,
  offered QoS, application identity/session/sequence, equal timestamps,
  duplicate input, `/tf`, `/tf_static`, `/clock` when simulated time is used,
  a digest-bound historical clock attestation, and an intentionally missing
  transform.
- Live injection and direct storage reading produce byte-identical
  `ros-semantic-v1` projections and idempotency tuples for every supported
  mapping.
- A separate `ros2 bag play` test proves DDS and QoS integration while excluding
  newly created receive metadata from the equality oracle.
- Negative cases cover missing/mismatched type hash, application identity,
  session, sequence, clock attestation, mapping version, and transform.
- Duplicate, reordered, and equal-time inputs prove ordering depends on stable
  application material rather than callback or physical-file order.

### Lifecycle and restart

- No callback is admitted before activation or after deactivation begins.
- Deactivation under concurrent callbacks completes within the accepted bound.
- Configure-cleanup-configure does not retain stale subscription, tf2, client,
  clock, queue, or mapping state.
- engramd restart before and after acknowledgement produces no acknowledged
  loss and no duplicate canonical effect.
- Queue item/byte/age bounds and every overflow disposition are observable.

### Clock and transform failure

- Missing, forged, wrong-domain, rolled-back, stale, expired, and over-limit
  attestations fail closed without emitting zero uncertainty.
- Historical replay uses the capture-time attestation and rejects a current
  replacement that did not cover capture.
- Empty frame, no transform, out-of-cache, extrapolation, queue-full, timeout,
  and `/tf_static` late join produce their exact typed result and no fabricated
  identity transform.

### Invocation recording

- Service request/response, timeout, and pending-request cleanup retain one
  invocation identity and causal chain.
- Action goal, feedback, cancellation request/acknowledgement, result, timeout,
  and restart-unknown paths retain distinct states.
- A missing or stale protected-action authority prevents dispatch.
- Crash-after-dispatch does not trigger an automatic retry that may duplicate a
  physical effect.
- A ROS success result does not satisfy physical outcome without the required
  post-observation evidence.

Metrics would include received, enqueued, mapped, sent, acknowledged,
duplicate, queue-full, oversize, type mismatch, identity mismatch, mapping
failure, transform failure, clock-authority failure, invocation requested,
invocation dispatched, cancellation requested, result unknown, and retry age.
Every lifecycle generation, mapping digest, authority epoch, and failure reason
would be traceable without logging private payloads.

### Research provenance and limits

The implementation constraints above were checked on 2026-08-15 against
official primary sources:

| Source | Reviewed version | Use | License note |
|---|---|---|---|
| ROS 2 documentation | Lyrical commit `a2e2c279b5ef9305e9379bc00636ea00f91857b1` | release, platforms, QoS, executors | CC BY 4.0 repository license |
| `rclcpp`, lifecycle, and action | Lyrical commit `76dd3604043681ad204bffe6e2611218591b3d6f` | exact generic and lifecycle APIs | Apache-2.0 |
| `rmw` | Lyrical commit `6ee021878d4fd2f62098e10cda1bfc2d8304e02c` | metadata guarantees and gaps | Apache-2.0 |
| `geometry2` / `tf2_ros` | Lyrical commit `ee32a86f7808d6326893253ab83cec70c338a4b3` | transform QoS, wait, and failure behavior | BSD terms declared for `tf2_ros` |
| `rosbag2` / MCAP plugin | release `0.33.3`, commit `3d239b4198b34fbcf4eb966feef2f94a6c03ec63`; later Lyrical review at `9dbf706e65dc2bffda19bc67cdc33371982a5339` | direct storage and recorder semantics | Apache-2.0 repository license |
| MCAP C++ | `v2.1.3`, commit `1420296ffcfdcde4b6894c0c1aba0ad083f93dde` | low-level messages, channels, schemas, and record coordinates | MIT |

The official
[Lyrical release page](https://github.com/ros2/ros2_documentation/blob/a2e2c279b5ef9305e9379bc00636ea00f91857b1/source/Releases/Release-Lyrical-Luth.rst)
and
[supported-platform matrix](https://github.com/ros2/ros2_documentation/blob/a2e2c279b5ef9305e9379bc00636ea00f91857b1/source/Releases/lyrical/supported-platforms.rst)
identify Ubuntu 26.04 Resolute on amd64 and arm64 as the Tier-1 baseline. Exact
package and image digests are dated dependency facts, not semantic decisions;
they belong in the repository lock authority when implementation begins.

The pinned arm64 runtime contained rosbag2 and MCAP vendor packages at `0.33.3`.
Its public rosbag2 MCAP path returned exact fixture bytes but did not surface a
writer-supplied nonzero sequence. MCAP C++ `v2.1.3` also has an apparent
file-order versus indexed-reader `RecordOffset` field-order inconsistency for
chunked records; any future coordinate must be version-tagged and verified by
an exact-image fixture rather than exposed as an unqualified physical offset.

Confidence is high for the cited API behavior. Source gaps remain high-impact:
ROS does not define Engram clock authority, stable live/MCAP identity, canonical
event equality, or Engram action authority. This RFC proposes those contracts
rather than attributing them to upstream.

## Migration

None while this RFC is Draft.

If accepted before a production adapter exists, implementation can begin with
the narrow application-envelope profile and no data migration. Deployment
would proceed in this order:

1. accept and activate compatible EventEnvelope, source-policy, RobotManifest,
   MCAP evidence, clock-authority, and mapping profiles;
2. pin and verify the Lyrical build/runtime supply chain;
3. deploy the adapter inactive and validate its exact configuration;
4. activate topic capture only;
5. validate live/direct-MCAP equality and restart receipts; and
6. separately enable each service/action invocation mapping after its action
   authority and rollback review.

Rollback disables invocation first, closes topic admission, durably resolves or
explicitly fails accepted work, and returns the node to inactive/cleanup. Old
events and raw evidence remain immutable. A rollback never remaps them under a
new profile or rewrites historical uncertainty.

## Alternatives

### Use DDS GID and publication sequence as durable identity

Rejected for this candidate because the official RMW contract does not make
that pair portable across processes/machines, sequence support is optional,
and normal Lyrical recording does not preserve it. It remains an unresolved
diagnostic-provenance option, not an identity option.

### Assign identity and sequence from adapter arrival order

Rejected because executor scheduling and MCAP physical order are different
facts. Restart, reordering, and different callback interleavings would create
different idempotency material.

### Accept conventional ROS messages without an application envelope

Deferred. A companion identity stream, trusted manifest allocation, or
deterministic identity derivation may improve compatibility, but each needs a
separate loss/reorder/restart and authority contract. The narrow candidate
prefers an explicit unsupported result to invented identity.

### Compare complete EventEnvelope bytes

Not selected by this candidate because first durable record time, HLC, trace,
evidence association, integrity, and signing ownership are not currently shared
between live and later raw-MCAP mapping. This remains an open interpretation of
the task acceptance criterion.

### Replay MCAP through DDS as the equality oracle

Not selected because playback creates a new receive context. It remains
valuable as a separate end-to-end QoS integration test.

### Infer clock uncertainty from receive delay, message age, or tf2

Rejected because those measure different phenomena and could turn unknown
clock quality into false precision.

### Default missing uncertainty to zero or a configured constant

Rejected because zero and a fixed bound are factual claims requiring a current
authority. Missing authority remains missing.

### Use the current clock authority when replaying historical MCAP

Rejected because a present-day sample does not establish the historical clock
bound at capture time.

### Passively observe service and action protocol traffic

Not selected. Observation cannot by itself prove completeness, caller
authority, cancellation state, or authoritative result, and ROS action protocol
topics are not a generic action contract.

### Host generic service and action servers

Not selected. Serving creates a different public control and authority boundary.
The reviewed Lyrical API also exposes a generic action client but no equivalent
generic action server. A server profile would need a separate RFC or accepted
extension.

### Combine invocation, observation, and serving in one mapping mode

Rejected because the modes have different principals, completeness guarantees,
failure states, and physical effects. A configuration spelling must not erase
those differences.

### Persist an independent adapter database

Not selected. Durable ownership belongs to the accepted edge ledger and
engramd contract; a second store would create another recovery and consistency
authority.

## Unresolved questions

Every item below requires evidence or an authorized human choice:

1. Does `ros-semantic-v1` satisfy “canonical events equal,” or must live and
   direct-MCAP runs produce byte-identical complete EventEnvelope values?
2. Is the narrow application-envelope profile acceptable, including its event
   UUIDv7, source UUIDv7, robot boot UUIDv7, and robot-boot-wide sequence?
3. How do multiple independent publishers obtain one robot-boot-wide monotonic
   sequence without weakening the current EventEnvelope identity contract?
4. Which RobotManifest fields bind endpoint, type hash, source identity,
   application selectors, mapping digest, clock domain, and invocation rights?
5. Is a non-empty type-description hash mandatory, and what reviewed fallback,
   if any, is permitted for legacy recordings that lack it?
6. Which component issues clock attestations, how are they authenticated and
   activated, what are the freshness/uncertainty limits, and how do rollback,
   revocation, and emergency disable work?
7. Does one attestation govern both Event uncertainty and HLC source-clock
   uncertainty, or do those values require independent authorities?
8. Is stale clock state a configure failure, lifecycle error, degraded inactive
   state, per-input rejection, quarantine, or a specified combination?
9. What digest-bound historical clock artifact is stored with MCAP, and how is
   it retained, redacted, relocated, and validated?
10. Which first topic/message mappings are supported, and what exact payload,
    transform, numeric canonicalization, privacy, and retention rules apply?
11. Which timestamp is application `observed_at`, what clock domain names it,
    and how are simulated-time startup and equal timestamps handled?
12. Are missing required transforms rejected or quarantined, and what are the
    exact wait, age, cache, and queue bounds?
13. Does review accept invocation-only service/action support for M3-008, with
    passive observation and serving reserved for later profiles?
14. Which service and action invocations are protected, which authority receipt
    must bind them, and where is the commit-time reauthorization boundary?
15. What are the event type/schema triples for invocation request, dispatch,
    response, feedback, cancellation, result, timeout, and unknown outcome?
16. Which interfaces are safe to retry, and what application idempotency proof
    is required before retrying anything that may cause a physical effect?
17. What topic queue, callback, transform, RPC, retry, feedback, shutdown, and
    lifecycle deadlines are accepted for the first profile?
18. Which existing edge durable handoff API owns captured work, and exactly when
    may adapter telemetry use the word “accepted”?
19. Which open M1-005 timestamp, ordering, locator, integrity, and compatibility
    decisions must be settled before the equivalence fixture is authoritative?
20. Which Lyrical package/image digests, architectures, support window, SBOM,
    license evidence, and vulnerability gates are accepted for implementation?
21. Which protocol, robotics, edge, security/privacy, and physical-action-safety
    reviewers are non-conflicted and required for acceptance?

## Decision

**Pending.** No maintainer acceptance, permanent EMP-RFC number, protocol
release, RobotManifest change, clock-authority policy, source-of-truth change,
or physical-action approval is represented by this Draft.
