from __future__ import annotations

import inspect
import unittest
from importlib.metadata import version

from nats.aio.client import Client as NatsClient

from engram.telemetry.nats_boundary import (
    NatsHeaderRejection,
    RawValidatedNatsHeaders,
    StrictNatsClient,
    validate_raw_nats_headers,
)

TRACEPARENT = b"00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"


def block(*lines: bytes) -> bytes:
    return b"NATS/1.0\r\n" + b"\r\n".join(lines) + b"\r\n\r\n"


class RawNatsBoundaryTest(unittest.IsolatedAsyncioTestCase):
    def test_valid_exact_header_is_normalized_before_delivery(self) -> None:
        result = validate_raw_nats_headers(block(b"traceparent: " + TRACEPARENT))
        self.assertIsNone(result.rejection)
        self.assertEqual(result, {"traceparent": TRACEPARENT.decode("ascii")})

    def test_duplicates_are_detected_before_nats_py_can_collapse_them(self) -> None:
        cases = (
            block(
                b"traceparent: " + TRACEPARENT,
                b"traceparent: " + TRACEPARENT,
            ),
            block(
                b"TraceParent: " + TRACEPARENT,
                b"traceparent: " + TRACEPARENT,
            ),
        )
        for raw in cases:
            with self.subTest(raw=raw):
                result = validate_raw_nats_headers(raw)
                self.assertEqual(result.rejection, NatsHeaderRejection.DUPLICATE)
                self.assertEqual(result, {})

    def test_malformed_mixed_case_extra_and_non_ascii_headers_fail_value_free(self) -> None:
        sentinel = b"raw-hostile-nats-sentinel"
        cases = (
            (block(b"traceparent " + TRACEPARENT), NatsHeaderRejection.MALFORMED),
            (block(b"TraceParent: " + TRACEPARENT), NatsHeaderRejection.NON_CANONICAL),
            (
                block(b"traceparent: " + TRACEPARENT, b"authorization: " + sentinel),
                NatsHeaderRejection.NON_CANONICAL,
            ),
            (
                block(b"traceparent: " + TRACEPARENT, b"tracestate: vendor=" + sentinel),
                NatsHeaderRejection.FORBIDDEN,
            ),
            (block(b"traceparent: " + TRACEPARENT + b"\xff"), NatsHeaderRejection.INVALID_TEXT),
            (block(b"tracepar\xffent: " + TRACEPARENT), NatsHeaderRejection.INVALID_TEXT),
        )
        for raw, reason in cases:
            with self.subTest(reason=reason):
                result = validate_raw_nats_headers(raw)
                self.assertEqual(result.rejection, reason)
                self.assertEqual(result, {})
                self.assertNotIn(sentinel.decode("ascii"), repr(result))

    def test_private_hook_remains_bound_to_exact_nats_py_shape(self) -> None:
        self.assertEqual(version("nats-py"), "2.15.0")
        self.assertIn("headers", inspect.signature(NatsClient._process_headers).parameters)
        self.assertIsNot(StrictNatsClient._process_headers, NatsClient._process_headers)

    async def test_rejected_verdict_is_returned_instead_of_killing_reader_path(self) -> None:
        client = StrictNatsClient()
        result = await client._process_headers(
            block(b"traceparent: " + TRACEPARENT, b"traceparent: " + TRACEPARENT)
        )
        self.assertIsInstance(result, RawValidatedNatsHeaders)
        self.assertEqual(result.rejection, NatsHeaderRejection.DUPLICATE)


if __name__ == "__main__":
    unittest.main()
