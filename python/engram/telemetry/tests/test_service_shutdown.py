from __future__ import annotations

import contextlib
import importlib.util
import io
import os
import types
import unittest
from pathlib import Path
from unittest import mock

SERVICE_PATH = Path(__file__).parents[4] / "services" / "hello-telemetry" / "main.py"
SPEC = importlib.util.spec_from_file_location("engram_hello_telemetry_main", SERVICE_PATH)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("could not load the private telemetry service")
SERVICE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(SERVICE)


class _Provider:
    def get_tracer(self, _name: str) -> object:
        return object()

    def get_meter(self, _name: str) -> object:
        return object()


class _Runtime:
    def __init__(self, events: list[str], *, shutdown_error: BaseException | None = None) -> None:
        self.tracer_provider = _Provider()
        self.meter_provider = _Provider()
        self._events = events
        self._shutdown_error = shutdown_error

    def emit_log(self, _record: object) -> None:
        return

    def shutdown(self) -> None:
        self._events.append("shutdown")
        if self._shutdown_error is not None:
            raise self._shutdown_error


class _Receipt:
    def __init__(self, events: list[str]) -> None:
        self._events = events

    def render_transport_receipt(self) -> str:
        self._events.append("render")
        return "safe-runtime-receipt"


class ServiceShutdownTest(unittest.IsolatedAsyncioTestCase):
    async def test_success_is_rendered_only_after_shutdown_completes(self) -> None:
        events: list[str] = []
        runtime = _Runtime(events)

        async def chain(**_kwargs: object) -> _Receipt:
            events.append("chain")
            return _Receipt(events)

        output = io.StringIO()
        with (
            mock.patch.dict(
                os.environ, {"ENGRAM_TELEMETRY_PSEUDONYM_KEY_HEX": "11" * 32}, clear=False
            ),
            mock.patch.object(
                SERVICE,
                "collect_build_info",
                return_value=types.SimpleNamespace(release_version="0.1.0"),
            ),
            mock.patch.object(SERVICE.OtlpHttpRuntime, "create", return_value=runtime),
            mock.patch.object(SERVICE, "HelloSignals", return_value=object()),
            mock.patch.object(SERVICE, "run_hello_chain", side_effect=chain),
            contextlib.redirect_stdout(output),
        ):
            self.assertEqual(await SERVICE.run(), 0)

        self.assertEqual(events, ["chain", "shutdown", "render"])
        self.assertEqual(output.getvalue(), "safe-runtime-receipt\n")

    async def test_shutdown_failure_suppresses_success_receipt(self) -> None:
        events: list[str] = []
        runtime = _Runtime(events, shutdown_error=RuntimeError("shutdown failed"))

        async def chain(**_kwargs: object) -> _Receipt:
            events.append("chain")
            return _Receipt(events)

        output = io.StringIO()
        with (
            mock.patch.dict(
                os.environ, {"ENGRAM_TELEMETRY_PSEUDONYM_KEY_HEX": "11" * 32}, clear=False
            ),
            mock.patch.object(
                SERVICE,
                "collect_build_info",
                return_value=types.SimpleNamespace(release_version="0.1.0"),
            ),
            mock.patch.object(SERVICE.OtlpHttpRuntime, "create", return_value=runtime),
            mock.patch.object(SERVICE, "HelloSignals", return_value=object()),
            mock.patch.object(SERVICE, "run_hello_chain", side_effect=chain),
            contextlib.redirect_stdout(output),
        ):
            with self.assertRaisesRegex(RuntimeError, "shutdown failed"):
                await SERVICE.run()

        self.assertEqual(events, ["chain", "shutdown"])
        self.assertEqual(output.getvalue(), "")

    async def test_primary_failure_is_not_masked_by_shutdown_failure(self) -> None:
        events: list[str] = []
        primary = LookupError("primary transport failure")
        runtime = _Runtime(events, shutdown_error=RuntimeError("secondary shutdown failure"))

        async def chain(**_kwargs: object) -> _Receipt:
            events.append("chain")
            raise primary

        output = io.StringIO()
        with (
            mock.patch.dict(
                os.environ, {"ENGRAM_TELEMETRY_PSEUDONYM_KEY_HEX": "11" * 32}, clear=False
            ),
            mock.patch.object(
                SERVICE,
                "collect_build_info",
                return_value=types.SimpleNamespace(release_version="0.1.0"),
            ),
            mock.patch.object(SERVICE.OtlpHttpRuntime, "create", return_value=runtime),
            mock.patch.object(SERVICE, "HelloSignals", return_value=object()),
            mock.patch.object(SERVICE, "run_hello_chain", side_effect=chain),
            contextlib.redirect_stdout(output),
        ):
            with self.assertRaises(LookupError) as raised:
                await SERVICE.run()

        self.assertIs(raised.exception, primary)
        self.assertEqual(events, ["chain", "shutdown"])
        self.assertEqual(output.getvalue(), "")


if __name__ == "__main__":
    unittest.main()
