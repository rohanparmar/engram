# ROS 2 adapter workspace

`engram_ros` is the lifecycle-managed ROS 2 intake seam. It subscribes to one
exact configured topic and type while active, retains bounded owned serialized
bytes with RMW timestamps and source metadata, and exposes them through
`try_take()` for the canonical worker. The subscription does no decoding,
hashing, Protobuf construction, gRPC calls, or transform resolution.

Configuration is fail-closed. `input.topic`, `input.type`, `input.source_id`,
and a nonzero `clock.uncertainty_ms` are required. `queue.max_items`,
`queue.max_bytes`, and `queue.max_message_bytes` bound retained data. Admission
returns typed `accepted`, `inactive`, `queue_full`, `oversize`, and invalid
configuration results. Deactivation removes the volatile subscription before a
later activation; cleanup also releases retained items.

Build and run the package tests from the repository root with the exact ROS 2
Lyrical Base image pinned in the Dockerfile:

```sh
docker build --progress=plain -f adapters/ros2/Dockerfile .
```

This slice intentionally stops before EMP conversion, hashing, durable append,
engramd/gRPC delivery, MCAP equivalence, tf2 lookup, or transform fallback. In
particular it cannot fabricate an identity transform: no transform is produced
at this boundary.
