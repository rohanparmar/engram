"""Private gateway variants do not extend model intent authority."""

from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "gen/python"))
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402


class GatewayContracts(unittest.TestCase):
    def test_authenticated_session_and_reply_have_exact_variants(self):
        frame = wire.GatewayFrame(
            schema_version="engram.swarm-demo/gateway.v1",
            credential_name="driver",
            sequence=9007199254740993,
            request_id=b"i" * 16,
            gateway_boot_id=b"b" * 16,
            session_nonce=b"s" * 32,
            authentication_tag=b"a" * 32,
        )
        frame.hello.client_nonce = b"c" * 32
        self.assertEqual(frame.WhichOneof("payload"), "hello")
        frame.reply.gateway_monotonic_ns = 9007199254740993
        frame.reply.hello.client_nonce = b"c" * 32
        self.assertEqual(frame.WhichOneof("payload"), "reply")
        self.assertFalse(frame.HasField("hello"))
        self.assertEqual(frame.reply.WhichOneof("result"), "hello")
        self.assertEqual(wire.GatewayFrame.FromString(frame.SerializeToString()), frame)
        self.assertNotIn("grant", wire.WorkerIntent.DESCRIPTOR.fields_by_name)
        self.assertNotIn("authentication_tag", wire.WorkerIntent.DESCRIPTOR.fields_by_name)


if __name__ == "__main__":
    unittest.main()
