# ROS 2 adapter workspace

`engram_ros` is the lifecycle-managed ROS 2 intake seam. It subscribes to one
exact configured topic and type while active, retains a bounded owned copy of
serialized bytes with RMW provenance and a frozen configured binding, and
exposes them through `try_take()`. The subscription callback does no decoding,
hashing, Protobuf construction, gRPC calls, or transform resolution.

The optional M3-008C development profile accepts only the bounded custom
`engram_ros/msg/ExactEventWire` carrier. Its `event_wire` member is one
already-authored and signed exact `engram.v1.EventEnvelope` serialization. A
dedicated worker outside the ROS executor unwraps the CDR carrier, performs a
bounded structural preflight, reads only the identifiers required to bind the
local append request, and preserves the original inner bytes and Draft batch
hash across retries. It never constructs, normalizes, signs, or re-encodes an
Event.

The same adapter-internal `CapturedRosInput` shape also receives exact stored
bytes from `DirectMcapReader`, which opens MCAP through the pinned Lyrical
rosbag2 storage stack without replaying through DDS. Both paths retain the
configured topic, interface type, serialization format, optional type hash,
source-binding label, and exact serialized bytes. `same_captured_content()`
compares only those frozen facts. It is deliberately not `ros-semantic-v1` or
EventEnvelope equality and it excludes live/recorded transport provenance.

Configuration is fail-closed. `input.topic`, `input.type`,
`input.source_binding_id`, and an explicit `clock.uncertainty_ms` in the
unsigned 32-bit range are required; explicit zero is retained without
interpreting it as certainty.
This value is a configuration assertion, not authenticated clock authority.
The configured source-binding ID is a non-authoritative RobotManifest binding
label; it is not the application source identity decoded by the future mapper.
`queue.max_items`, `queue.max_bytes`, and `queue.max_message_bytes` bound the
adapter's retained owned message copies. Admission returns typed `accepted`,
`inactive`, `queue_full`, `oversize`, and invalid configuration results.
Deactivation removes the volatile subscription before a later activation;
cleanup also releases retained items.

The relay is disabled when all of `relay.endpoint`, `relay.tenant_id`,
`relay.site_id`, `relay.principal_id`, `relay.robot_id`, `relay.purpose`, and
`relay.span_id` are empty. Setting only part of that group fails configuration.
The four IDs use canonical UUID text, `relay.span_id` is a non-zero 16-digit
hexadecimal W3C span ID, and `relay.endpoint` must be numeric loopback. A
positive `relay.deadline_ms` bounds each attempt. Relay mode additionally
requires `input.type=engram_ros/msg/ExactEventWire` and enough queue capacity
for the bounded carrier including its CDR envelope.

The generic ROS subscription allocates its serialized sample in RMW/rclcpp
before this callback can enforce `queue.max_message_bytes`. Therefore these
queue settings are not a process-wide receive-memory limit. Until the adapter
has an accepted portable bound at the middleware/type-support layer, deploy it
only with an independently enforced DDS/RMW maximum sample and resource policy
at or below `queue.max_message_bytes`; hostile or unconstrained DDS publishers
are outside this local candidate's safety boundary.

Build and run the package tests from the repository root with the exact ROS 2
Lyrical Base image pinned in the Dockerfile:

```sh
docker build --progress=plain -f adapters/ros2/Dockerfile .
```

The rosbag2 public reader surfaces stored bytes, topic metadata, and timestamps,
but not a physical MCAP record coordinate or per-message channel association;
in the pinned runtime it also surfaced sequence zero for a fixture written with
sequence seven. `DirectMcapReader` therefore records a matched-record index
and an optional sequence without inventing missing provenance. Topic filtering
is not delegated to rosbag2: the adapter scans storage order and matches exact
topic names itself after independently validating stored metadata. It fails
closed on missing, ambiguous, or mismatched topic/type/format/hash facts.
An empty type hash remains explicit and matches only an equally empty configured
hash; it is not claimed to satisfy the Draft RFC's proposed non-empty-hash rule.

Because the rosbag2 public reader can log a storage problem without exposing it
as an exception, exhaustion is reported as `storage_exhausted_unverified`, not
clean EOF. Every detected read, size, allocation, or configuration failure is
terminal and stable until the reader is reopened. Callers must not make earlier
outputs durable based on this unverified exhaustion result.

The M3-008C profile proves only the exact-wire carrier path to the explicit
loopback, local-development engramd ingress. `ACCEPTED` and `DUPLICATE` are the
only durable outcomes; rejection and quarantine are terminal, while ambiguous
transport/storage outcomes retry the identical pending bytes. The adapter has
no durable spool, so an unresolved adapter-process shutdown is surfaced rather
than represented as acknowledgement.

This slice still stops before conventional ROS-to-EMP conversion, independent
live/MCAP semantic construction, artifact identity and preflight limits, tf2
lookup, clock authority, service/action invocation, or transform fallback. A
future production artifact reader must use the pinned low-level MCAP API (or an
equivalent reviewed adapter) to retain version-tagged record coordinates,
enforce file/chunk/metadata bounds before upstream allocation, verify one
authorized immutable artifact through EOF, and quarantine partial reads. In
particular this boundary cannot fabricate an identity transform, clock
certainty, application identity, or durable acknowledgement.
