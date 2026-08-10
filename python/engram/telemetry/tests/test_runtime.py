from __future__ import annotations

import os
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest import mock

from opentelemetry.exporter.otlp.proto.http import Compression

from engram.telemetry.identity import SafeIdentity
from engram.telemetry.redaction import LogEvent, LogLevel, SafeJsonLog
from engram.telemetry.runtime import (
    OtlpHttpRuntime,
    RuntimeConfigurationError,
    _run_bounded_call,
    _validate_local_collector,
)


class _RecordingServer(ThreadingHTTPServer):
    requests: list[tuple[str, dict[str, str], bytes]]

    def __init__(self) -> None:
        super().__init__(("127.0.0.1", 0), _RecordingHandler)
        self.requests = []


class _RecordingHandler(BaseHTTPRequestHandler):
    server: _RecordingServer

    def do_POST(self) -> None:  # noqa: N802
        length = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(length)
        self.server.requests.append((self.path, dict(self.headers), body))
        self.send_response(200)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_CONNECT(self) -> None:  # noqa: N802
        self.server.requests.append(("CONNECT", dict(self.headers), b""))
        self.send_response(502)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def log_message(self, _format: str, *args: object) -> None:
        return


class RuntimeConfigurationTest(unittest.TestCase):
    def test_only_reviewed_local_collector_endpoints_are_accepted(self) -> None:
        self.assertEqual(
            _validate_local_collector("http://127.0.0.1:4318"),
            "http://127.0.0.1:4318",
        )
        self.assertEqual(
            _validate_local_collector("http://otel-collector:4318/"),
            "http://otel-collector:4318",
        )
        self.assertEqual(
            _validate_local_collector("http://localhost:49152"),
            "http://localhost:49152",
        )
        for unsafe in (
            "https://collector.example:4318",
            "http://10.0.0.2:4318",
            "http://user:secret@127.0.0.1:4318",
            "http://127.0.0.1:4318?token=secret",
            "http://otel-collector:4317",
            "http://127.0.0.1",
            "http://127.0.0.1:65536",
            "http://127.0.0.1:4318/v1/traces",
        ):
            with self.subTest(unsafe=unsafe), self.assertRaises(RuntimeConfigurationError):
                _validate_local_collector(unsafe)

        for unsafe_timeout in (False, 0, -1, 11, "3"):
            with (
                self.subTest(unsafe_timeout=unsafe_timeout),
                self.assertRaises(RuntimeConfigurationError),
            ):
                OtlpHttpRuntime.create(
                    service_name="test",
                    service_version="0.1.0",
                    shutdown_timeout_seconds=unsafe_timeout,  # type: ignore[arg-type]
                )

    def test_exporters_ignore_proxy_credentials_and_unbounded_otel_environment(self) -> None:
        collector = _RecordingServer()
        proxy = _RecordingServer()
        collector_thread = threading.Thread(target=collector.serve_forever, daemon=True)
        proxy_thread = threading.Thread(target=proxy.serve_forever, daemon=True)
        collector_thread.start()
        proxy_thread.start()
        collector_url = f"http://127.0.0.1:{collector.server_port}"
        proxy_url = f"http://127.0.0.1:{proxy.server_port}"
        sentinel = "raw-ambient-credential-sentinel"
        hostile = {
            "HTTP_PROXY": proxy_url,
            "HTTPS_PROXY": proxy_url,
            "ALL_PROXY": proxy_url,
            "NO_PROXY": "",
            "http_proxy": proxy_url,
            "https_proxy": proxy_url,
            "all_proxy": proxy_url,
            "no_proxy": "",
            "OTEL_EXPORTER_OTLP_ENDPOINT": "http://203.0.113.1:65535",
            "OTEL_EXPORTER_OTLP_HEADERS": f"authorization={sentinel}",
            "OTEL_EXPORTER_OTLP_TIMEOUT": "999999",
            "OTEL_EXPORTER_OTLP_COMPRESSION": "gzip",
            "OTEL_EXPORTER_OTLP_CLIENT_CERTIFICATE": sentinel,
            "OTEL_EXPORTER_OTLP_CLIENT_KEY": sentinel,
            "OTEL_PYTHON_EXPORTER_OTLP_HTTP_CREDENTIAL_PROVIDER": sentinel,
            "OTEL_PYTHON_EXPORTER_OTLP_HTTP_TRACES_CREDENTIAL_PROVIDER": sentinel,
            "OTEL_EXPORTER_OTLP_TRACES_HEADERS": f"authorization={sentinel}",
            "OTEL_TRACES_SAMPLER": "always_off",
            "OTEL_SDK_DISABLED": "true",
            "OTEL_RESOURCE_ATTRIBUTES": f"service.instance.id={sentinel}",
            "OTEL_BSP_EXPORT_TIMEOUT": "999999999",
            "OTEL_BLRP_EXPORT_TIMEOUT": "999999999",
            "OTEL_METRIC_EXPORT_INTERVAL": "999999999",
        }
        runtime: OtlpHttpRuntime | None = None
        try:
            with mock.patch.dict(os.environ, hostile, clear=False):
                runtime = OtlpHttpRuntime.create(
                    service_name="runtime-test",
                    service_version="0.1.0",
                    collector_base_url=collector_url,
                    shutdown_timeout_seconds=2.5,
                )
                self.assertEqual(len({id(session) for session in runtime._sessions}), 3)
                self.assertTrue(all(not session.trust_env for session in runtime._sessions))
                for exporter, path, session in zip(
                    runtime._exporters,
                    ("/v1/traces", "/v1/metrics", "/v1/logs"),
                    runtime._sessions,
                    strict=True,
                ):
                    self.assertEqual(exporter._endpoint, f"{collector_url}{path}")
                    self.assertEqual(exporter._timeout, 2.0)
                    self.assertEqual(exporter._compression, Compression.NoCompression)
                    self.assertIs(exporter._session, session)
                    self.assertIsNone(exporter._client_cert)
                    self.assertNotIn(sentinel, repr(exporter.__dict__))

                tracer = runtime.tracer_provider.get_tracer("runtime-test")
                with tracer.start_as_current_span("runtime-test"):
                    runtime.emit_log(
                        SafeJsonLog(
                            level=LogLevel.INFO,
                            service="runtime-test",
                            version="0.1.0",
                            identity=SafeIdentity.from_raw(
                                key=b"\x11" * 32,
                                site_id="runtime-test-site",
                            ),
                            reason_code="RUNTIME_TEST",
                            event=LogEvent.HELLO_COMPLETED,
                        )
                    )
                runtime.meter_provider.get_meter("runtime-test").create_counter(
                    "engram.runtime.test"
                ).add(1)
                runtime.shutdown()
                runtime = None

            paths = {path for path, _, _ in collector.requests}
            self.assertEqual(paths, {"/v1/traces", "/v1/metrics", "/v1/logs"})
            self.assertEqual(proxy.requests, [])
            serialized_headers = repr([headers for _, headers, _ in collector.requests])
            self.assertNotIn(sentinel, serialized_headers)
            self.assertNotIn("Authorization", serialized_headers)
            self.assertNotIn(
                sentinel.encode("ascii"), b"".join(body for _, _, body in collector.requests)
            )
        finally:
            if runtime is not None:
                try:
                    runtime.shutdown()
                except BaseException:
                    pass
            collector.shutdown()
            proxy.shutdown()
            collector.server_close()
            proxy.server_close()
            collector_thread.join(timeout=1)
            proxy_thread.join(timeout=1)

    def test_synchronous_shutdown_call_is_hard_bounded_and_value_free(self) -> None:
        never = threading.Event()
        started = time.monotonic()
        self.assertFalse(_run_bounded_call(never.wait, timeout_seconds=0.02))
        self.assertLess(time.monotonic() - started, 0.2)

        def fail() -> None:
            raise RuntimeError("raw-shutdown-sentinel")

        self.assertFalse(_run_bounded_call(fail, timeout_seconds=0.02))
        self.assertTrue(_run_bounded_call(lambda: None, timeout_seconds=0.02))


if __name__ == "__main__":
    unittest.main()
