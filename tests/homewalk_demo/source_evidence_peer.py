"""Bounded synthetic HTTP replies; not native material or receiver acceptance."""

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
import threading


@contextmanager
def peer(replies, *, vary="X-Engram-Memory-Capability, X-Engram-Evidence-Capability"):
    received = []

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            received.append((self.path, dict(self.headers)))
            index = min(len(received) - 1, len(replies) - 1)
            status, content_type, headers, body = replies[index]
            self.rfile.read(int(self.headers.get("Content-Length", "0")))
            self.send_response(status)
            if content_type is not None:
                self.send_header("Content-Type", content_type)
            self.send_header("Cache-Control", "no-store")
            self.send_header("Vary", vary if isinstance(vary, str) else vary[index])
            self.send_header("Content-Length", str(len(body)))
            for key, value in headers:
                self.send_header(key, value)
            self.end_headers()
            try:
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass

        do_POST = do_GET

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
