#!/usr/bin/env python3
"""Loopback-only recorded renderer fixture, never an authorized mission service."""

import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import mimetypes
from pathlib import Path
import re
import time
from urllib.parse import urlsplit

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--snapshot", required=True, type=Path)
parser.add_argument("--asset-root", required=True, type=Path)
parser.add_argument("--dist", required=True, type=Path)
parser.add_argument("--port", required=True, type=int)
args = parser.parse_args()
manifest = json.loads((args.asset_root / "scene-package.json").read_text())
allowed = {"scene-package.json", *(a["path"] for a in manifest["assets"])}


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        route = urlsplit(self.path).path
        if re.fullmatch(r"/v0/swarm/missions/[0-9a-f-]{36}/stream", route):
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            try:
                while True:
                    fixture = json.loads(args.snapshot.read_text())
                    if fixture["mode"] != "RUN_MODE_DETERMINISTIC" or not any(
                        "RECORDED_NATIVE_PHYSICS_FIXTURE" in e["summary"] for e in fixture["events"]
                    ):
                        raise ValueError("fixture requires explicit deterministic recorded label")
                    self.wfile.write(f"event: snapshot\ndata: {json.dumps(fixture)}\n\n".encode())
                    self.wfile.flush()
                    time.sleep(0.5)
            except (BrokenPipeError, ConnectionResetError):
                pass
            return
        prefix = f"/v0/swarm/assets/{args.asset_root.name}/"
        if route.startswith(prefix) and route[len(prefix) :] in allowed:
            target = args.asset_root / route[len(prefix) :]
        elif route == "/":
            target = args.dist / "index.html"
        elif re.fullmatch(r"/assets/[A-Za-z0-9_.-]+", route):
            target = args.dist / route.lstrip("/")
        else:
            self.send_error(404)
            return
        if not target.is_file():
            self.send_error(404)
            return
        data = target.read_bytes()
        self.send_response(200)
        self.send_header(
            "Content-Type", mimetypes.guess_type(target)[0] or "application/octet-stream"
        )
        self.send_header("Content-Length", str(len(data)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(data)


print(f"RECORDED_NATIVE_PHYSICS_FIXTURE http://127.0.0.1:{args.port}", flush=True)
ThreadingHTTPServer(("127.0.0.1", args.port), Handler).serve_forever()
