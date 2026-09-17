"""Only authenticated gateway replies carry the current native safety cut."""

import unittest

from engram.demo.v1 import swarm_pb2 as wire


class GatewayStatusContract(unittest.TestCase):
    def test_authenticated_reply_preserves_fault_and_large_native_tick(self):
        reply = wire.GatewayReply(gateway_monotonic_ns=9007199254740993)
        reply.ack.SetInParent()
        reply.status.time.epoch = 1
        reply.status.time.tick = 9007199254740992
        reply.status.dispatch_fault = True
        reply.status.configuration_sha256 = b"s" * 32
        restored = wire.GatewayReply.FromString(reply.SerializeToString(deterministic=True))
        self.assertTrue(restored.status.dispatch_fault)
        self.assertEqual(restored.status.time.tick, 9007199254740992)
        self.assertEqual(restored.WhichOneof("result"), "ack")
        self.assertFalse(wire.GatewayReply().HasField("status"))


if __name__ == "__main__":
    unittest.main()
