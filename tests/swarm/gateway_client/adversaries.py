"""Owned real-socket hostile reply fixtures; never MuJoCo or physical evidence."""

import json
import socket
import struct
import threading
from uuid import uuid4

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import authenticated_bytes, decode_authenticated, receive, uuid7


class ReplyAdversaries:
    def __init__(self, directory, secret, native_reply):
        self.sockets, self.threads, self.failures = [], [], []
        self.stopping = threading.Event()
        self.native_reply = native_reply
        self.directory = directory
        self.paths = {}
        for case in (
            "tag",
            "sequence",
            "request",
            "boot",
            "boot_version",
            "nonce",
            "clock",
            "oversize",
            "truncated",
            "missing_status",
            "cancellation",
        ):
            path = directory / (case + ".sock")
            listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            listener.bind(str(path))
            path.chmod(0o600)
            listener.listen(1)
            listener.settimeout(0.2)
            self.sockets.append(listener)
            self.paths[case] = str(path)
            thread = threading.Thread(target=self.serve, args=(listener, secret, case), daemon=True)
            self.threads.append(thread)
            thread.start()

    def serve(self, listener, secret, case):
        try:
            while not self.stopping.is_set():
                try:
                    connection, _address = listener.accept()
                    break
                except TimeoutError:
                    continue
            else:
                return
            with connection:
                request = decode_authenticated(receive(connection), secret)
                assert request.WhichOneof("payload") == "hello"
                response = wire.GatewayFrame(
                    schema_version=request.schema_version,
                    credential_name=request.credential_name,
                    sequence=request.sequence,
                    request_id=request.request_id,
                    gateway_boot_id=uuid7().bytes,
                    session_nonce=b"n" * 32,
                    reply=wire.GatewayReply(
                        gateway_monotonic_ns=1,
                        hello=wire.GatewayHelloReply(
                            client_nonce=request.hello.client_nonce,
                            adapter_id="engram-sim/mujoco-swarm-v1",
                            initialized=True,
                            configuration_sha256=b"c" * 32,
                        ),
                    ),
                )
                if case == "sequence":
                    response.sequence += 1
                elif case == "request":
                    response.request_id = uuid7().bytes
                elif case == "boot":
                    response.gateway_boot_id = b"x" * 16
                elif case == "boot_version":
                    response.gateway_boot_id = uuid4().bytes
                elif case == "nonce":
                    response.session_nonce = b"n" * 31
                elif case == "clock":
                    response.reply.gateway_monotonic_ns = 0
                encoded = authenticated_bytes(response, secret)
                if case == "tag":
                    changed = wire.GatewayFrame.FromString(encoded[4:])
                    changed.authentication_tag = (
                        bytes([changed.authentication_tag[0] ^ 1]) + changed.authentication_tag[1:]
                    )
                    payload = changed.SerializeToString(deterministic=True)
                    encoded = struct.pack("!I", len(payload)) + payload
                elif case == "oversize":
                    encoded = struct.pack("!I", 1_048_577)
                elif case == "truncated":
                    encoded = struct.pack("!I", 20) + b"\x0a\x01"
                connection.sendall(encoded)
                if case == "missing_status":
                    following = decode_authenticated(receive(connection), secret)
                    assert following.WhichOneof("payload") == "observe"
                    response.sequence = following.sequence
                    response.request_id = following.request_id
                    response.reply.CopyFrom(self.native_reply)
                    response.reply.ClearField("status")
                    response.reply.gateway_monotonic_ns = 2
                    connection.sendall(authenticated_bytes(response, secret))
                elif case == "cancellation":
                    connection.settimeout(2)
                    following = decode_authenticated(receive(connection), secret)
                    assert following.WhichOneof("payload") == "observe"
                    count = 1
                    path = self.directory / "cancellation-requests.json"
                    path.write_text(json.dumps({"requests": count}) + "\n")
                    self.stopping.wait(0.3)  # Deliberately withhold the first reply.
                    connection.settimeout(0.2)
                    try:
                        extra = connection.recv(1, socket.MSG_PEEK)
                    except TimeoutError:
                        extra = b""
                    if extra:
                        decode_authenticated(receive(connection), secret)
                        count += 1
                    path.write_text(json.dumps({"requests": count}) + "\n")
        except (OSError, ValueError, AssertionError) as error:
            if not self.stopping.is_set():
                self.failures.append((case, type(error).__name__))

    def close(self):
        self.stopping.set()
        for listener in self.sockets:
            listener.close()
        for thread in self.threads:
            thread.join(timeout=6)
        assert not any(thread.is_alive() for thread in self.threads), "owned reply fixture leaked"
        assert not self.failures, self.failures
