"""Reproduce the public synthetic Python wire used by Rust canonical encoding."""

from pathlib import Path

from engram.demo.v1 import swarm_pb2 as pb


def build() -> bytes:
    def identity(n: int) -> bytes:
        return bytes.fromhex(f"01a0b000000070008000{n:012x}")

    time = pb.SimulationTime(
        run_id=identity(3), epoch=1, tick=20130, dt_numerator=1, dt_denominator=500
    )
    frame = pb.GatewayFrame(
        schema_version="engram.swarm-demo/gateway.v1",
        credential_name="operator",
        sequence=7,
        request_id=identity(1),
        gateway_boot_id=identity(2),
        session_nonce=b"N" * 32,
        reply=pb.GatewayReply(
            gateway_monotonic_ns=9007199254740993,
            status=pb.GatewayStatus(time=time, dispatch_fault=True, configuration_sha256=b"C" * 32),
            frozen_cut=pb.GatewayFrozenCut(
                checkpoint_id=identity(4),
                cut_sha256=b"D" * 32,
                original_boot_id=identity(2),
                configuration_sha256=b"C" * 32,
                time=time,
                reports=[
                    pb.GatewayExecutionReconciliation(
                        execution_id=identity(5), report_cursor=9, report_sha256=b"R" * 32
                    )
                ],
                report_cursor=9,
            ),
        ),
    )
    return frame.SerializeToString(deterministic=True)


if __name__ == "__main__":
    assert build() == Path(__file__).with_name("frozen-frame.pb").read_bytes()
    print("PASS: exact Python deterministic frozen reply wire")
