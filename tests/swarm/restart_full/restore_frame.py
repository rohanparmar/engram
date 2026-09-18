"""Public synthetic Python wire for the private resting-restore contract."""

import hashlib
from pathlib import Path

from engram.demo.v1 import swarm_pb2 as pb
from frozen_frame import build as frozen_frame


def build() -> tuple[bytes, bytes]:
    frame = pb.GatewayFrame.FromString(frozen_frame())
    cut = frame.reply.frozen_cut
    old_boot = cut.original_boot_id
    new_boot = bytes.fromhex("01a0b000000070008000000000000006")
    binding = pb.SimulationRestoreBinding(
        schema_version="engram.swarm-demo/resting-restore.v1",
        transition_id=frame.request_id,
        scope=pb.Scope(
            tenant_id=bytes.fromhex("01a0b000000070008000000000000010"),
            site_id=bytes.fromhex("01a0b000000070008000000000000011"),
            purpose="resting-restore-test",
            mission_id=bytes.fromhex("01a0b000000070008000000000000012"),
            run_id=cut.time.run_id,
        ),
        frozen_cut=cut,
        seal_sha256=b"S" * 32,
        canonical_mission_sequence=12,
        canonical_watermark_sha256=b"W" * 32,
        expected_generation=1,
        next_generation=2,
        replacement_boot_id=new_boot,
        execution_profile_sha256=b"P" * 32,
        expected_policy_epoch=1,
        next_policy_epoch=2,
        replacement_policy_sha256=b"B" * 32,
        source_policy_sha256=b"A" * 32,
        authority_epoch=1,
    )
    wire = binding.SerializeToString(deterministic=True)
    frame.gateway_boot_id = new_boot
    frame.reply.restored.CopyFrom(
        pb.GatewayRestoreState(
            transition_id=binding.transition_id,
            binding_sha256=hashlib.sha256(wire).digest(),
            phase=pb.GATEWAY_RESTORE_PHASE_PREPARE,
            dispatch_blocked=True,
        )
    )
    assert binding.frozen_cut.original_boot_id == old_boot != new_boot
    return frame.SerializeToString(deterministic=True), wire


if __name__ == "__main__":
    frame, binding = build()
    assert frame == Path(__file__).with_name("restore-frame.pb").read_bytes()
    assert binding == Path(__file__).with_name("restore-binding.pb").read_bytes()
    print("PASS: Python restore reply and binding retain distinct original/replacement boots")
