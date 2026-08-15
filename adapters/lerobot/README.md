# LeRobotDataset v3 adapter

This adapter verifies a bounded local LeRobotDataset v3 snapshot, retains each
source file as hash-bound Evidence bytes, orders episode/frame rows by their
declared relational identity, and exposes each frame as a deterministic Arrow
IPC `RobotObservation`. Exact export reconstructs every retained source file
byte-for-byte, including unknown metadata and media artifacts.

The implementation pins LeRobot `v0.6.1` at commit
`7e241bd630a3719a56157a497ce5d08f244784f1`, dataset format `v3.0`, and
PyArrow `25.0.0`. See the [official v3 dataset documentation](https://huggingface.co/docs/lerobot/lerobot-dataset-v3).

Run the round-trip and canonical-bridge suite with:

```bash
just lerobot-adapter-test
```

LeRobot `timestamp` is preserved inside the frame row as relative dataset time;
it is never promoted to EMP `observed_at`. A later recording job must provide
an explicit source-time binding before sending the generated observation to the
generic adapter. EMP `frame_start` and `frame_end` also remain unset because
their public clock and inclusivity semantics are unresolved.

The current exact exporter operates on an imported, retained snapshot. Hub
episode selection, deletion-lineage enforcement, newly materialized
memory/validation columns, streaming multi-gigabyte Evidence storage, and
video decode/re-encode are later tasks; no information is discarded or
silently rewritten in this candidate.
