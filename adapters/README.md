# Robot adapters

Robot-specific inputs translate into canonical EMP objects here. Adapters may
not redefine canonical semantics.

- [`mcap/`](mcap/) contains the policy-neutral fixture lane for the future MCAP
  evidence catalog. Its product semantics and implementation remain proposed
  and `TODO`.
- [`ros2/`](ros2/) contains the Lyrical lifecycle-managed, bounded exact-byte
  intake candidate. Canonical EMP conversion and ROS/MCAP semantic equality
  remain proposed and `TODO`.
