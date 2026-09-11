"""Shared stdlib loopback wire peer; no import-owner or protobuf dependency."""

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
import threading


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
