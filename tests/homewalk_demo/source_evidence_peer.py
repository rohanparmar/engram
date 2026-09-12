"""Bounded synthetic HTTP replies; not native material or receiver acceptance."""

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
import threading


@contextmanager
def peer(replies):
    received = []

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            received.append((self.path, dict(self.headers)))
            status, content_type, headers, body = replies[min(len(received) - 1, len(replies) - 1)]
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Cache-Control", "no-store")
            self.send_header("Vary", "X-Engram-Memory-Capability, X-Engram-Evidence-Capability")
            self.send_header("Content-Length", str(len(body)))
            for key, value in headers:
                self.send_header(key, value)
            self.end_headers()
            try:
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass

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
