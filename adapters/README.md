# Robot adapters

Robot-specific inputs translate into canonical EMP objects here. Adapters may
not redefine canonical semantics.

- [`mcap/`](mcap/) contains the policy-neutral fixture lane for the future MCAP
  evidence catalog. Its product semantics and implementation remain proposed
  and `TODO`.
- [`generic-grpc/`](generic-grpc/) exposes the minimal observation/outcome RPC
  and owns canonical Event construction, signing, exact-wire retry, and
  loopback append.
- [`lerobot/`](lerobot/) imports bounded LeRobotDataset v3 snapshots into
  ordered observation facts and retained Evidence artifacts, then reconstructs
  the exact source bytes for lossless export.
- [`ros2/`](ros2/) contains the Lyrical lifecycle-managed, bounded exact-byte
  intake candidate. Canonical EMP conversion and ROS/MCAP semantic equality
  remain proposed and `TODO`.
