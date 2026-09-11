#!/usr/bin/env python3
"""Serve the local Inspector plus one explicitly mapped public SDK module."""

import argparse
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
UI = ROOT / "ui/inspector"
SDK_URL = "/sdk/typescript/native-source/client.js"
SDK = ROOT / SDK_URL.lstrip("/")


class InspectorHandler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(UI), **kwargs)

    def translate_path(self, path):
        if path == SDK_URL:
            return str(SDK)
        return super().translate_path(path)

    def send_head(self):
        decoded = unquote(urlsplit(self.path).path)
        parts = decoded.split("/")
        if self.path == SDK_URL:
            target, boundary = SDK, ROOT / "sdk"
        elif "sdk" in parts or ".." in parts or "\\" in decoded:
            self.send_error(404)
            return None
        else:
            target, boundary = Path(self.translate_path(self.path)), UI
        # Local static assets may never escape their explicit serving boundary.
        if not target.resolve().is_relative_to(boundary.resolve()):
            self.send_error(404)
            return None
        current = target
        while current != boundary:
            if current.is_symlink():
                self.send_error(404)
                return None
            current = current.parent
        if target.is_dir() and any(
            (target / name).is_symlink() for name in ("index.html", "index.htm")
        ):
            self.send_error(404)
            return None
        return super().send_head()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port", type=int)
    args = parser.parse_args()
    if not 0 <= args.port <= 65535:
        parser.error("port must be between 0 and 65535")
    with ThreadingHTTPServer(("127.0.0.1", args.port), InspectorHandler) as server:
        print(f"listening=http://127.0.0.1:{server.server_port}/app/ownership/", flush=True)
        server.serve_forever()


if __name__ == "__main__":
    main()
