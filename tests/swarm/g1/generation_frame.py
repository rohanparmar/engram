"""Python deterministic wire fixture for the Rust generation reply reader."""

from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "gen/python"))
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402

frame = wire.GatewayFrame(
    schema_version="engram.swarm-demo/gateway.v1",
    credential_name="operator",
    sequence=2,
    request_id=bytes.fromhex("01800000000070008000000000000001"),
    gateway_boot_id=bytes.fromhex("01800000000070008000000000000002"),
    session_nonce=b"n" * 32,
    reply=wire.GatewayReply(
        gateway_monotonic_ns=9007199254740993,
        status=wire.GatewayStatus(
            time=wire.SimulationTime(epoch=1, tick=9007199254740992),
            dispatch_fault=True,
            configuration_sha256=b"c" * 32,
        ),
        generation=wire.GatewayGenerationState(
            transition_id=bytes.fromhex("01800000000070008000000000000003"),
            current_generation=1,
            dispatch_blocked=True,
        ),
    ),
)
path = Path(__file__).with_name("generation-frame.pb")
encoded = frame.SerializeToString(deterministic=True)
if sys.argv[1:] == ["--write"]:
    path.write_bytes(encoded)
else:
    assert path.read_bytes() == encoded, "generation wire fixture drift"
print("Python generation reply canonical wire verified")
