# SW-15/SW-18 explicit carrier qualification — 2026-09-18

This draft contract slice adds an opt-in execution-profile v7 carrier
qualification and observation v8 raw fork readings. A1 retains the parent task;
C2 is a separately authenticated, consented participant. The intended bounded
operations are Place onto finite forks, LoadedTransport by C2, and Pickup by A1
from verified carrier support. No delegated lift or general handoff API is added.

The original arm manipulation qualifier continues to bind the original part
and grasp. Carrier measurements contain actual part/support poses, two ordered
fork forces, lift load and separately dimensioned relative/base motion. They
contain no canonical custody or success assertion. The decision snapshot gains
an explicit v7 discriminator so denied requests also retain their history
version. Older execution/history versions must reject these fields; inspection
observation v7 remains unchanged.

Draft descriptor 0046 is additive and unreleased. Existing descriptors and
validator manifests remain immutable; the canonical v7 registration and native
admission/verification implementations are separate work in progress. Bindings
were generated only through the pinned `scripts/proto.sh generate` pipeline.
This contract checkpoint alone grants no dispatch, policy activation, physical
qualification or acceptance. Native telemetry RED/GREEN and complete vertical
qualification, compatibility, independent reviews and root gates will be
recorded as they execute. The frozen full-root gate at source 5e5e7de2 does not
qualify this new contract.
