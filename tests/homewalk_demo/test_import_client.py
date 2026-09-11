"""Public import client against a real loopback HTTP peer; synthetic wire oracle."""

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import threading
import socket
import subprocess
import sys
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_client import reconcile_verified_import  # noqa: E402
from engram.v1.common_pb2 import Scope  # noqa: E402

CAPABILITY = "synthetic-import-capability-0123456789"


def corpus():
    value = json.loads(
        (ROOT / "specs/homewalk-demo/v1/fixtures/verified-responses.json").read_text()
    )
    return (
        bytes.fromhex(value["request_wire_hex"]),
        Scope.FromString(bytes.fromhex(value["scope_wire_hex"])),
        bytes.fromhex(next(case["wire_hex"] for case in value["cases"] if not case["error"])),
    )


@contextmanager
def peer(body, status=200, extra=(), on_request=None, framing="length"):
    received = []

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self):
            received.append(
                (
                    self.command,
                    self.path,
                    dict(self.headers),
                    self.rfile.read(int(self.headers.get("Content-Length", "0"))),
                )
            )
            if on_request:
                on_request()
            self.send_response(status)
            self.send_header("Content-Type", "application/x-protobuf")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Vary", "X-Engram-Import-Capability")
            if framing == "length":
                self.send_header("Content-Length", str(len(body)))
            elif framing.startswith("chunked"):
                self.send_header(
                    "Transfer-Encoding", "chunked " if framing == "chunked-ows" else "chunked"
                )
            elif framing == "close":
                self.send_header("Connection", "close")
            for name, value in extra:
                self.send_header(name, value)
            self.end_headers()
            try:
                if framing.startswith("chunked"):
                    for offset in range(0, len(body), 127):
                        chunk = body[offset : offset + 127]
                        self.wfile.write(f"{len(chunk):x}\r\n".encode() + chunk + b"\r\n")
                    self.wfile.write(b"0\r\n\r\n")
                else:
                    self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                # A bounded client deliberately closes rejected response bodies.
                pass

        do_GET = do_POST

        def log_message(self, *_args):
            pass

    server = HTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_port}", received
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


class ImportClientTests(unittest.TestCase):
    def test_remote_400_preserves_distinct_fresh_typed_failure(self):
        from engram.homewalk_client import ImportClientError
        from engram.v1 import common_pb2 as c, homewalk_demo_pb2 as p

        command, scope, _ = corpus()
        profiles = [
            (p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT, c.ENGRAM_ERROR_CODE_INVALID_ARGUMENT),
            (
                p.HOMEWALK_FAILURE_REASON_UNSUPPORTED_CONTRACT,
                c.ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH,
            ),
        ]
        for reason, code in profiles:
            wire = p.HomewalkFailure(reason=reason, code=code, retryable=False).SerializeToString()
            with peer(wire, 400) as (base, _):
                with self.assertRaises(ImportClientError) as caught:
                    reconcile_verified_import(base, CAPABILITY, "key", command, scope)
            error = caught.exception
            self.assertEqual(
                (error.failure.reason, error.failure.code, error.failure.retryable),
                (reason, code, False),
            )
            error.failure.Clear()
            self.assertEqual(error.failure.SerializeToString(), wire)
            self.assertEqual(str(error), "REMOTE_FAILURE")
        self.assertIsNone(ImportClientError("INVALID_ARGUMENT").failure)

    def test_descriptor_exhaustion_is_typed_before_dispatch(self):
        child = subprocess.run(
            [sys.executable, str(Path(__file__).resolve()), "--exhaust-fds"],
            capture_output=True,
            timeout=10,
            check=False,
        )
        self.assertEqual(child.returncode, 0, child.stderr.decode())
        self.assertEqual(child.stdout, b"descriptor exhaustion: typed known refusal\n")

    def test_ambiguous_framing_and_chunked_overflow_refuse(self):
        from engram.homewalk_client import ImportClientError

        command, scope, wire = corpus()
        for extra in [
            (("Content-Length", str(len(wire))),),
            (("Transfer-Encoding", "chunked"),),
            (("Transfer-Encoding", "gzip, chunked"),),
        ]:
            with self.subTest(extra=extra), peer(wire, extra=extra) as (base, received):
                with self.assertRaises(ImportClientError) as caught:
                    reconcile_verified_import(base, CAPABILITY, "key", command, scope)
                self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
                self.assertTrue(caught.exception.outcome_unknown)
                self.assertEqual(len(received), 1)
        with peer(b"x" * 1_048_577, framing="chunked") as (base, received):
            with self.assertRaises(ImportClientError) as caught:
                reconcile_verified_import(base, CAPABILITY, "key", command, scope)
        self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
        self.assertTrue(caught.exception.outcome_unknown)
        self.assertEqual(len(received), 1)

    def test_get_rejects_post_only_failure_status(self):
        from engram.homewalk_client import ImportClientError, get_verified_import
        from engram.v1 import common_pb2 as c, homewalk_demo_pb2 as p

        command, scope, _ = corpus()
        wire = p.HomewalkFailure(
            reason=p.HOMEWALK_FAILURE_REASON_DIGEST_CONFLICT, code=c.ENGRAM_ERROR_CODE_HASH_MISMATCH
        ).SerializeToString()
        with peer(wire, 409) as (base, _):
            with self.assertRaises(ImportClientError) as caught:
                get_verified_import(
                    base, CAPABILITY, "01950000-0000-7000-8000-000000000001", command, scope
                )
        self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
        self.assertFalse(caught.exception.outcome_unknown)

    def test_standard_chunked_and_close_delimited_receipts(self):
        from engram.homewalk_client import ImportClientError, get_verified_import
        from engram.v1.homewalk_demo_pb2 import HomewalkImportReceipt
        from uuid import UUID

        command, scope, wire = corpus()
        identity = str(UUID(bytes=HomewalkImportReceipt.FromString(wire).import_id))
        for framing in ("chunked", "chunked-ows", "close"):
            with self.subTest(framing=framing), peer(wire, framing=framing) as (base, received):
                result = reconcile_verified_import(base, CAPABILITY, "exact-key", command, scope)
                self.assertEqual(result.original_wire, wire)
                self.assertEqual(len(received), 1)
            with peer(b"", 404, framing=framing) as (base, _):
                with self.assertRaises(ImportClientError) as caught:
                    get_verified_import(base, CAPABILITY, identity, command, scope)
                self.assertEqual(caught.exception.code, "NOT_VISIBLE")

    def test_connection_refusal_is_known_before_dispatch(self):
        from engram.homewalk_client import ImportClientError

        command, scope, _ = corpus()
        with socket.socket() as reserved:
            reserved.bind(("127.0.0.1", 0))
            reserved.listen()
            base = f"http://127.0.0.1:{reserved.getsockname()[1]}"
        # A closed listener returns refusal; a bound, non-listening socket can
        # silently drop SYNs on macOS and is instead a connect-timeout scenario.
        with self.assertRaises(ImportClientError) as caught:
            reconcile_verified_import(base, CAPABILITY, "key", command, scope, timeout_seconds=1)
        self.assertEqual(caught.exception.code, "NETWORK_ERROR")
        self.assertFalse(caught.exception.outcome_unknown)

    def test_scope_is_frozen_and_get_is_bound_to_exact_import(self):
        from engram.homewalk_client import ImportClientError, get_verified_import

        command, scope, wire = corpus()
        with peer(wire, on_request=scope.Clear) as (base, _):
            self.assertEqual(
                reconcile_verified_import(base, CAPABILITY, "key", command, scope).original_wire,
                wire,
            )
        _, scope, _ = corpus()
        with peer(wire) as (base, _):
            with self.assertRaises(ImportClientError) as caught:
                get_verified_import(
                    base, CAPABILITY, "01950000-0000-7000-8000-000000000001", command, scope
                )
        self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
        self.assertFalse(caught.exception.outcome_unknown)

    def test_typed_remote_failure_requires_exact_status_correspondence(self):
        from engram.homewalk_client import ImportClientError
        from engram.v1 import common_pb2 as c, homewalk_demo_pb2 as p

        command, scope, _ = corpus()
        for status, reason, code, retryable in [
            (
                400,
                p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT,
                c.ENGRAM_ERROR_CODE_INVALID_ARGUMENT,
                False,
            ),
            (
                400,
                p.HOMEWALK_FAILURE_REASON_UNSUPPORTED_CONTRACT,
                c.ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH,
                False,
            ),
            (
                403,
                p.HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE,
                c.ENGRAM_ERROR_CODE_UNAUTHORIZED,
                False,
            ),
            (
                409,
                p.HOMEWALK_FAILURE_REASON_DIGEST_CONFLICT,
                c.ENGRAM_ERROR_CODE_HASH_MISMATCH,
                False,
            ),
            (
                408,
                p.HOMEWALK_FAILURE_REASON_RUNTIME_UNAVAILABLE,
                c.ENGRAM_ERROR_CODE_RETRYABLE,
                True,
            ),
            (
                503,
                p.HOMEWALK_FAILURE_REASON_RUNTIME_UNAVAILABLE,
                c.ENGRAM_ERROR_CODE_RETRYABLE,
                True,
            ),
            (
                413,
                p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT,
                c.ENGRAM_ERROR_CODE_INVALID_ARGUMENT,
                False,
            ),
            (
                415,
                p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT,
                c.ENGRAM_ERROR_CODE_INVALID_ARGUMENT,
                False,
            ),
        ]:
            wire = p.HomewalkFailure(
                reason=reason, code=code, retryable=retryable
            ).SerializeToString()
            with self.subTest(status=status), peer(wire, status) as (base, received):
                with self.assertRaises(ImportClientError) as caught:
                    reconcile_verified_import(base, CAPABILITY, "key", command, scope)
                self.assertEqual(
                    (caught.exception.code, caught.exception.status), ("REMOTE_FAILURE", status)
                )
                self.assertEqual(caught.exception.outcome_unknown, status in (408, 503))
                self.assertEqual(len(received), 1)
        for wire in [wire, wire + b"\x20\x01", b"x" * 1025]:
            with peer(wire, 403) as (base, _):
                with self.assertRaises(ImportClientError) as caught:
                    reconcile_verified_import(base, CAPABILITY, "key", command, scope)
                self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
                self.assertTrue(caught.exception.outcome_unknown)

    def test_total_deadline_includes_dripped_headers_and_body(self):
        from engram.homewalk_client import ImportClientError

        command, scope, wire = corpus()
        for framing in ("headers", "length", "chunked", "close"):
            listener = socket.socket()
            listener.bind(("127.0.0.1", 0))
            listener.listen()
            base = f"http://127.0.0.1:{listener.getsockname()[1]}"
            header = (
                f"HTTP/1.1 200 OK\r\nContent-Length: {len(wire)}\r\n"
                "Content-Type: application/x-protobuf\r\nCache-Control: no-store\r\n"
                "Vary: X-Engram-Import-Capability\r\n\r\n"
            ).encode()
            if framing == "chunked":
                header = header.replace(
                    f"Content-Length: {len(wire)}".encode(), b"Transfer-Encoding: chunked"
                )
            elif framing == "close":
                header = header.replace(
                    f"Content-Length: {len(wire)}".encode(), b"Connection: close"
                )

            def serve():
                with listener, listener.accept()[0] as connection:
                    connection.recv(65536)
                    try:
                        if framing != "headers":
                            connection.sendall(header)
                        if framing == "chunked":
                            connection.sendall(f"{len(wire):x}\r\n".encode())
                        for byte in wire if framing != "headers" else header:
                            connection.sendall(bytes([byte]))
                            time.sleep(0.02)
                    except OSError:
                        pass

            thread = threading.Thread(target=serve)
            thread.start()
            started = time.monotonic()
            try:
                with self.assertRaises(ImportClientError) as caught:
                    reconcile_verified_import(
                        base, CAPABILITY, "key", command, scope, timeout_seconds=0.15
                    )
                self.assertEqual(caught.exception.code, "TIMEOUT")
                self.assertTrue(caught.exception.outcome_unknown)
                self.assertLess(time.monotonic() - started, 0.8)
            finally:
                thread.join(10)
                self.assertFalse(thread.is_alive())

    def test_get_visibility_and_strict_response_refusals(self):
        from engram.homewalk_client import ImportClientError, get_verified_import
        from engram.v1.homewalk_demo_pb2 import HomewalkImportReceipt

        command, scope, wire = corpus()
        import uuid

        identity = str(uuid.UUID(bytes=HomewalkImportReceipt.FromString(wire).import_id))
        with peer(wire) as (base, received):
            result = get_verified_import(base, CAPABILITY, identity, command, scope)
            self.assertEqual(result.original_wire, wire)
        self.assertEqual(received[0][0:2], ("GET", "/v2/homewalk/imports/" + identity))
        self.assertEqual(received[0][3], b"")
        with peer(b"", 404) as (base, _):
            with self.assertRaises(ImportClientError) as caught:
                get_verified_import(base, CAPABILITY, identity, command, scope)
        self.assertEqual(caught.exception.code, "NOT_VISIBLE")
        self.assertFalse(caught.exception.outcome_unknown)
        for status, body, extra in [
            (302, wire, ()),
            (200, b"private-invalid-wire", ()),
            (200, wire, (("Content-Encoding", "gzip"),)),
            (200, wire, (("Content-Type", "application/x-protobuf"),)),
            (404, b"", ()),
            (200, b"x" * 1_048_577, ()),
        ]:
            with self.subTest(status=status), peer(body, status, extra) as (base, received):
                with self.assertRaises(ImportClientError) as caught:
                    reconcile_verified_import(base, CAPABILITY, "key", command, scope)
                self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
                self.assertTrue(caught.exception.outcome_unknown)
                self.assertEqual(len(received), 1)
                self.assertNotIn("private", str(caught.exception))

    def test_invalid_input_never_dispatches(self):
        from engram.homewalk_client import ImportClientError

        command, scope, wire = corpus()
        invalid_scope = Scope()
        unknown_scope = Scope()
        unknown_scope.CopyFrom(scope)
        unknown_scope.MergeFromString(b"\xa0\x06\x01")
        with peer(wire) as (base, received):
            for origin, token, key, body, expected in [
                (base + "/", CAPABILITY, "key", command, scope),
                ("https://127.0.0.1", CAPABILITY, "key", command, scope),
                ("http://[::1]invalid", CAPABILITY, "key", command, scope),
                ("http://127.0.0.1:0", CAPABILITY, "key", command, scope),
                (base, "secret\ninvalid", "key", command, scope),
                (base, CAPABILITY, "bad key", command, scope),
                (base, CAPABILITY, "key", command, invalid_scope),
                (base, CAPABILITY, "key", command, unknown_scope),
                (base, CAPABILITY, "key", b"invalid", scope),
            ]:
                with self.subTest(origin=origin), self.assertRaises(ImportClientError) as caught:
                    reconcile_verified_import(origin, token, key, body, expected)
                self.assertEqual(caught.exception.code, "INVALID_ARGUMENT")
                self.assertFalse(caught.exception.outcome_unknown)
                self.assertNotIn(token, repr(caught.exception))
            self.assertEqual(received, [])

    def test_exact_post_and_immutable_receipt(self):
        command, scope, wire = corpus()
        with peer(wire) as (base, received):
            result = reconcile_verified_import(base, CAPABILITY, "exact-key", command, scope)
        self.assertEqual(result.original_wire, wire)
        parsed = result.receipt
        parsed.Clear()
        self.assertTrue(result.receipt.import_id)
        self.assertEqual(len(received), 1)
        method, path, headers, body = received[0]
        self.assertEqual((method, path, body), ("POST", "/v2/homewalk/imports", command))
        self.assertEqual(headers["Idempotency-Key"], "exact-key")
        self.assertEqual(headers["X-Engram-Import-Capability"], CAPABILITY)
        self.assertEqual(headers["X-Engram-Homewalk-Contract"], "engram.homewalk-import/v2")
        self.assertNotIn(CAPABILITY, repr(result))


def descriptor_exhaustion_child():
    import errno
    import os
    import resource
    from engram.homewalk_client import ImportClientError

    command, scope, _ = corpus()
    # Imports and corpus reads happen before lowering the
    # child-only soft limit. The parent process and its resources are untouched.
    original = resource.getrlimit(resource.RLIMIT_NOFILE)
    descriptors = []
    try:
        resource.setrlimit(resource.RLIMIT_NOFILE, (64, original[1]))
        while True:
            try:
                descriptors.append(os.open(os.devnull, os.O_RDONLY))
            except OSError as error:
                assert error.errno == errno.EMFILE
                break
        try:
            reconcile_verified_import("http://127.0.0.1:1", CAPABILITY, "key", command, scope)
        except ImportClientError as error:
            assert error.code == "NETWORK_ERROR"
            assert error.outcome_unknown is False
            assert error.status is None
            assert str(error) == "NETWORK_ERROR"
        else:
            raise AssertionError("descriptor exhaustion must refuse before dispatch")
    finally:
        for descriptor in descriptors:
            os.close(descriptor)
        resource.setrlimit(resource.RLIMIT_NOFILE, original)
    print("descriptor exhaustion: typed known refusal")


if __name__ == "__main__":
    if sys.argv[1:] == ["--exhaust-fds"]:
        descriptor_exhaustion_child()
    else:
        unittest.main()
