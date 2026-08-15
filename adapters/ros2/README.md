# ROS 2 adapter workspace

`engram_ros` is the lifecycle-managed ROS 2 intake seam. It subscribes to one
exact configured topic and type while active, retains a bounded owned copy of
serialized bytes with RMW timestamps and shared immutable configured-binding
metadata, and exposes them through `try_take()` for the canonical worker. The
subscription does no decoding, hashing, Protobuf construction, gRPC calls, or
transform resolution.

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

This slice intentionally stops before EMP conversion, hashing, durable append,
engramd/gRPC delivery, MCAP equivalence, tf2 lookup, or transform fallback. In
particular it cannot fabricate an identity transform: no transform is produced
at this boundary.
