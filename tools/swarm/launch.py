"""Owned authored-native startup using the compiled canonical Engram launcher.

Private source identities are retained before startup. This module invokes no
model and activates no Cedar policy. NativeRun keeps one real world alive for
the subsequently attached owner/API process; context exit preserves artifacts.
"""

from __future__ import annotations

import asyncio
import base64
import contextlib
import hashlib
import json
import os
from pathlib import Path
import secrets
import stat
import time

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.bootstrap import serve_native
from engram_swarm.sim.gateway_wire import uuid7
from tools.swarm import import_assets as assets


class LaunchError(ValueError):
    """Stable launcher failure; private inputs and child diagnostics stay private."""


def encoded(document) -> bytes:
    return json.dumps(document, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def runtime_directory(root: Path, name: str) -> Path:
    """Create or reopen a private owned runtime directory without following links."""
    with assets.directory(root) as parent:
        try:
            os.mkdir(name, mode=0o700, dir_fd=parent)
        except FileExistsError:
            pass
        with assets.directory(name, root_fd=parent) as directory:
            info = os.fstat(directory)
            if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o700:
                raise LaunchError("PRIVATE_RUNTIME_DIRECTORY_REQUIRED")
    return root / name


def new_identity(purpose: str, *, valid_for_seconds: int) -> dict:
    """Create local source material once; LIVE accounting is a separate owner."""
    if type(valid_for_seconds) is not int or not 0 < valid_for_seconds <= 86_400:
        raise LaunchError("INVALID_SOURCE_VALIDITY")

    def signer():
        return {"actor_id": str(uuid7()), "seed": list(secrets.token_bytes(32))}

    now = int(time.time())
    return {
        "schema_version": "engram.swarm-demo/private-run.v1",
        **{
            name: str(uuid7())
            for name in (
                "tenant_id",
                "site_id",
                "mission_id",
                "run_id",
                "operator_actor_id",
                "supervisor_actor_id",
                "procedure_id",
                "authority_grant_id",
            )
        },
        "purpose": purpose,
        "source": signer(),
        "driver": signer(),
        "verifier": signer(),
        "not_before": now,
        "not_after": now + valid_for_seconds,
        "robots": [
            {
                "name": name,
                "robot_id": str(uuid7()),
                "worker_actor_id": str(uuid7()),
                "sensor": signer(),
            }
            for name in ("C1", "C2", "C3", "A1", "L1", "I1", "S1")
        ],
    }


def retain(root: Path, name: str, content: bytes) -> None:
    """Retain exact owned bytes or compare a retry; never overwrite old input."""
    with assets.directory(root) as descriptor:
        info = os.fstat(descriptor)
        if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o700:
            raise LaunchError("PRIVATE_WORKSPACE_REQUIRED")
        try:
            with assets.local_file(descriptor, name, write=True) as output:
                output.write(content)
                output.flush()
                os.fsync(output.fileno())
        except FileExistsError:
            with assets.local_file(descriptor, name) as source:
                info = os.fstat(source.fileno())
                if (
                    info.st_uid != os.getuid()
                    or stat.S_IMODE(info.st_mode) != 0o600
                    or info.st_nlink != 1
                    or source.read(len(content) + 1) != content
                ):
                    raise LaunchError("RETAINED_INPUT_CONFLICT") from None
                os.fsync(source.fileno())
        os.fsync(descriptor)


async def run_cli(binary: Path, operation: str, document) -> dict:
    """Bound actual compiled child lifetime and output; no private argv/env."""
    if not binary.is_absolute() or binary.resolve() != binary:
        raise LaunchError("ABSOLUTE_LAUNCH_BINARY_REQUIRED")
    data = encoded(document)
    identity = document.get("identity", document)
    limit = 2_097_152 if identity.get("native_variant") == "construction-full" else 65_536
    if len(data) > limit:
        raise LaunchError("PRIVATE_INPUT_LIMIT")
    child = await asyncio.create_subprocess_exec(
        str(binary),
        operation,
        stdin=asyncio.subprocess.PIPE,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE,
    )

    async def send():
        child.stdin.write(data)
        await child.stdin.drain()
        child.stdin.close()

    async def bounded_read(stream, maximum):
        try:
            await stream.readexactly(maximum + 1)
        except asyncio.IncompleteReadError as end:
            return end.partial
        raise LaunchError("COMPILED_LAUNCHER_REFUSED")

    pending = [
        asyncio.create_task(send()),
        asyncio.create_task(
            bounded_read(
                child.stdout,
                2_097_152 if identity.get("native_variant") == "construction-full" else 1_048_576,
            )
        ),
        asyncio.create_task(bounded_read(child.stderr, 8_192)),
        asyncio.create_task(child.wait()),
    ]

    async def exchange():
        _, output, _, code = await asyncio.gather(*pending)
        if code != 0:
            raise LaunchError("COMPILED_LAUNCHER_REFUSED")
        try:
            return assets.strict_json(output)
        except assets.ImportFailure:
            raise LaunchError("COMPILED_LAUNCHER_INVALID_OUTPUT") from None

    try:
        return await asyncio.wait_for(exchange(), timeout=10)
    except (OSError, asyncio.TimeoutError):
        raise LaunchError("COMPILED_LAUNCHER_UNAVAILABLE") from None
    finally:
        for task in pending:
            task.cancel()
        await asyncio.gather(*pending, return_exceptions=True)
        if child.returncode is None:
            child.kill()
        # Drain after termination too: Process.wait can otherwise wait forever
        # for a paused stdout transport, even though its child has been reaped.
        await child.communicate()


class NativeRun:
    """One initialized world; re-entry requires fresh-start-safe native storage."""

    def __init__(self, workspace: Path, scene_root: Path, binary: Path, identity: dict):
        self.workspace, self.scene_root, self.binary = workspace, scene_root, binary
        self.identity = identity
        self.host = None
        self.candidate = None
        self.initialize = None
        self.boot_id = None
        self.credentials = None

    async def __aenter__(self):
        if not self.workspace.is_absolute() or self.workspace.resolve() != self.workspace:
            raise LaunchError("ABSOLUTE_PRIVATE_WORKSPACE_REQUIRED")
        # Validate through the canonical compiled constructor before any host.
        prepared = await run_cli(self.binary, "prepare", self.identity)
        self.initialize = base64.b64decode(prepared["native_initialize"], validate=True)
        digest = hashlib.sha256(self.initialize).digest()
        if prepared["configuration_sha256"] != digest.hex():
            raise LaunchError("PREPARATION_DIGEST_MISMATCH")
        retain(self.workspace, "identity.private.json", encoded(self.identity))
        retain(self.workspace, "initialize.pb", self.initialize)
        native = self.workspace / "native"
        with assets.directory(self.workspace) as root:
            try:
                os.mkdir("native", mode=0o700, dir_fd=root)
            except FileExistsError:
                pass
            with assets.directory("native", root_fd=root) as child:
                info = os.fstat(child)
                if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o700:
                    raise LaunchError("PRIVATE_NATIVE_DIRECTORY_REQUIRED")
        # Existing credential bytes are reused; no new key silently replaces a
        # retained native identity after a partial startup.
        with assets.directory(self.workspace) as root:
            try:
                with assets.local_file(root, "gateway.private.json") as source:
                    self.credentials = assets.strict_json(source.read(8193))
            except FileNotFoundError:
                actors = {
                    "operator": self.identity["operator_actor_id"],
                    "driver": self.identity["driver"]["actor_id"],
                    "presentation": str(uuid7()),
                }
                self.credentials = {
                    "schema_version": "engram.swarm-demo/gateway-bootstrap.v1",
                    "private_dir": str(native),
                    "credentials": [
                        {
                            "name": name,
                            "role": name.upper(),
                            "actor_id": actor,
                            "secret_hex": secrets.token_hex(32),
                        }
                        for name, actor in actors.items()
                    ],
                }
        retain(self.workspace, "gateway.private.json", encoded(self.credentials))
        read_fd, write_fd = os.pipe()
        try:
            with os.fdopen(write_fd, "wb") as output:
                output.write(encoded(self.credentials))
        except BaseException:
            os.close(read_fd)
            raise
        ready = asyncio.get_running_loop().create_future()
        self.host = asyncio.create_task(
            serve_native(
                read_fd,
                self.scene_root,
                wire.GatewayInitialize.FromString(self.initialize),
                digest,
                lambda boot, reply: ready.set_result((boot, reply)),
            )
        )
        try:
            done, _ = await asyncio.wait(
                {ready, self.host}, timeout=35, return_when=asyncio.FIRST_COMPLETED
            )
            if ready not in done:
                raise LaunchError("NATIVE_READINESS_FAILED")
            self.boot_id, reply = ready.result()
            if reply.ready.configuration_sha256 != digest:
                raise LaunchError("NATIVE_READINESS_MISMATCH")
            driver = next(c for c in self.credentials["credentials"] if c["name"] == "driver")
            self.candidate = await run_cli(
                self.binary,
                "bind",
                {
                    "identity": self.identity,
                    "driver": {
                        "socket_path": str(native / "gateway.sock"),
                        "credential_name": "driver",
                        "secret": list(bytes.fromhex(driver["secret_hex"])),
                        "peer_uid": os.getuid(),
                    },
                },
            )
            if self.candidate["gateway_boot_id"] != self.boot_id.hex():
                raise LaunchError("ACTUAL_BOOT_MISMATCH")
            retain(self.workspace, "candidate.json", encoded(self.candidate))
            return self
        except BaseException:
            await self.__aexit__(None, None, None)
            raise

    async def __aexit__(self, _kind, _value, _traceback):
        if self.host is not None:
            self.host.cancel()
            with contextlib.suppress(asyncio.CancelledError):
                await self.host
            self.host = None


class BackendRun:
    """Canonical owner and API child, attached to the one actual NativeRun."""

    def __init__(
        self,
        native: NativeRun,
        *,
        database_url: str,
        setup_url: str,
        approved_policy_sha256=None,
        ui_root: Path | None = None,
        live: bool = False,
        restart: dict | None = None,
    ):
        self.native = native
        self.database_url, self.setup_url = database_url, setup_url
        self.approved_policy_sha256 = approved_policy_sha256
        self.ui_root, self.live = ui_root, live
        self._restart = None if restart is None else dict(restart)
        self.browser_state_path = None
        self._presentation_token = secrets.token_hex(32)
        self.child = None
        self.ready = None
        self._errors = None
        self._sessions = None

    def _gateway(self, role):
        credential = next(c for c in self.native.credentials["credentials"] if c["name"] == role)
        return {
            "socket_path": str(self.native.workspace / "native/gateway.sock"),
            "credential_name": role,
            "secret": list(bytes.fromhex(credential["secret_hex"])),
            "peer_uid": os.getuid(),
        }

    async def __aenter__(self):
        if self.native.host is None or self.native.host.done():
            raise LaunchError("NATIVE_NOT_RUNNING")
        root = self.native.workspace
        for name in ("reports", "observations", "supervisor-operations", "worker-operations"):
            runtime_directory(root, name)
        self._sessions = {
            "supervisor": secrets.token_hex(32),
            "workers": [secrets.token_hex(32) for _ in self.native.identity["robots"]],
        }
        document = {
            "identity": self.native.identity,
            "driver": self._gateway("driver"),
            "operator": self._gateway("operator"),
            "database_url": self.database_url,
            "setup_url": self.setup_url,
            "candidate_sha256": self.native.candidate["candidate_sha256"],
            "approved_policy_sha256": self.approved_policy_sha256,
            "supervisor_token": self._sessions["supervisor"],
            "worker_tokens": self._sessions["workers"],
            "run_directory": str(root),
            "live": self.live,
            "presentation": None
            if self.ui_root is None
            else {
                "gateway": self._gateway("presentation"),
                "scene_root": str(self.native.scene_root),
                "ui_root": str(self.ui_root),
                "token": self._presentation_token,
            },
        }
        expected_generation = 1
        if self._restart is not None:
            from uuid import UUID

            try:
                transition = UUID(self._restart["transition_id"])
                generation = self._restart["expected_generation"]
                if (
                    set(self._restart) != {"transition_id", "expected_generation"}
                    or transition.version != 7
                    or str(transition) != self._restart["transition_id"]
                    or type(generation) is not int
                    or not 0 < generation < 2**64 - 1
                ):
                    raise ValueError("restart binding")
            except (ValueError, KeyError, TypeError, AttributeError):
                raise LaunchError("INVALID_RESTART_TRANSITION") from None
            expected_generation = generation + 1
            document["restart"] = self._restart
            retain(
                root,
                f"generation-transition-{transition}.json",
                encoded(
                    {
                        "restart": self._restart,
                        "candidate_sha256": self.native.candidate["candidate_sha256"],
                        "configuration_sha256": self.native.candidate["configuration_sha256"],
                    }
                ),
            )
        self.model_activity(0)
        raw = encoded(document)
        if len(raw) > (
            2_097_152
            if self.native.identity.get("native_variant") == "construction-full"
            else 65_536
        ):
            raise LaunchError("PRIVATE_INPUT_LIMIT")
        # A session-specific retained file avoids overwriting credentials on a
        # later backend attachment. It is not canonical mission state.
        retain(root, f"backend-{uuid7()}.private.json", raw)
        self.child = await asyncio.create_subprocess_exec(
            str(self.native.binary),
            "serve",
            stdin=asyncio.subprocess.PIPE,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
            limit=8192,
        )
        try:
            self._errors = asyncio.create_task(self._drain_errors())
            self.child.stdin.write(raw)
            await self.child.stdin.drain()
            self.child.stdin.close()
            line = await asyncio.wait_for(self.child.stdout.readline(), timeout=30)
            self.ready = assets.strict_json(line)
            if (
                self.ready.get("schema_version") != "engram.swarm-demo/backend-ready.v1"
                or self.ready.get("candidate_sha256") != self.native.candidate["candidate_sha256"]
                or self.ready.get("mission_id") != self.native.identity["mission_id"]
                or type(self.ready.get("coordinator_generation")) is not int
                or self.ready["coordinator_generation"] != expected_generation
            ):
                raise LaunchError("BACKEND_READINESS_MISMATCH")
            if self.ui_root is not None:
                complete = base64.b64decode(self.ready["runtime_configuration"], validate=True)
                retain(root, "runtime-configuration.json", complete)
                name = f"browser-{uuid7()}.private.json"
                retain(
                    root,
                    name,
                    encoded(
                        {
                            "cookies": [
                                {
                                    "name": "engram_swarm_presentation",
                                    "value": self._presentation_token,
                                    "domain": "127.0.0.1",
                                    "path": "/",
                                    "httpOnly": True,
                                    "secure": False,
                                    "sameSite": "Strict",
                                    "expires": min(
                                        time.time() + 1800, self.native.identity["not_after"]
                                    ),
                                }
                            ],
                            "origins": [],
                        }
                    ),
                )
                self.browser_state_path = root / name
            return self
        except BaseException:
            await self.__aexit__(None, None, None)
            raise

    async def _drain_errors(self):
        # Child errors are static; retain bounded diagnostics privately on exit.
        result = bytearray()
        while block := await self.child.stderr.read(1024):
            if len(result) + len(block) > 8192:
                self.child.kill()
                raise LaunchError("BACKEND_DIAGNOSTIC_LIMIT")
            result.extend(block)
        return bytes(result)

    def model_activity(self, count: int):
        if type(count) is not int or not 0 <= count <= 4:
            raise LaunchError("INVALID_MODEL_ACTIVITY")
        # Mutable presentation telemetry only, never mission authority.
        with assets.directory(self.native.workspace) as parent:
            name = f"activity-{uuid7()}.json"
            with assets.local_file(parent, name, write=True) as output:
                output.write(encoded(count))
                output.flush()
                os.fsync(output.fileno())
            os.replace(name, "model-activity.json", src_dir_fd=parent, dst_dir_fd=parent)
            os.fsync(parent)

    def mission_tools(self, role: str, *, robot_name: str | None = None):
        from uuid import UUID
        from engram_swarm.agents.mission_tools import MissionTools

        if (
            role not in {"supervisor", "worker"}
            or self.ready is None
            or (role == "supervisor" and robot_name is not None)
        ):
            raise LaunchError("INVALID_MODEL_ROLE")
        identity = self.native.identity
        index = next(
            (
                i
                for i, member in enumerate(identity["robots"])
                if robot_name is None or member["name"] == robot_name
            ),
            None,
        )
        if index is None:
            raise LaunchError("INVALID_MODEL_ROLE")
        robot = identity["robots"][index]
        robot_id = UUID(robot["robot_id"]).bytes
        initialize = wire.GatewayInitialize.FromString(self.native.initialize)
        roster = sorted({bytes(skill.binding.robot_id) for skill in initialize.skills})
        staged = initialize.execution_profile_version in {
            "engram.swarm-demo/execution-profile.v5",
            "engram.swarm-demo/execution-profile.v6",
            "engram.swarm-demo/execution-profile.v7",
        }
        carrier = initialize.execution_profile_version == "engram.swarm-demo/execution-profile.v7"
        full = (
            carrier
            or initialize.execution_profile_version == "engram.swarm-demo/execution-profile.v6"
        )
        service_primaries = sorted(
            {
                bytes(rule.binding.robot_id)
                for rule in initialize.skills
                if rule.binding.HasField("service")
                and rule.binding.service.recipient_robot_id == robot_id
            }
        )
        primaries = sorted(
            {
                bytes(rule.binding.robot_id)
                for rule in initialize.skills
                if (
                    rule.binding.HasField("cooperative")
                    and rule.binding.cooperative.partner_robot_id == robot_id
                )
                or (
                    carrier
                    and rule.binding.HasField("carrier")
                    and rule.binding.carrier.carrier_robot_id == robot_id
                )
            }
        )
        operations = sorted(
            {
                skill.binding.request.WhichOneof("operation")
                for skill in initialize.skills
                if skill.binding.robot_id == robot_id
                or (
                    staged
                    and skill.binding.HasField("cooperative")
                    and skill.binding.cooperative.partner_robot_id == robot_id
                )
                or (
                    full
                    and skill.binding.HasField("service")
                    and skill.binding.service.recipient_robot_id == robot_id
                )
                or (
                    carrier
                    and skill.binding.HasField("carrier")
                    and skill.binding.carrier.carrier_robot_id == robot_id
                )
            }
        )
        if role == "worker" and not operations:
            raise LaunchError("WORKER_SKILL_UNAVAILABLE")
        directory_name = (
            f"worker-{robot['robot_id']}-operations"
            if role == "worker" and index != 0
            else f"{role}-operations"
        )
        generation = self.ready["coordinator_generation"]
        return MissionTools(
            origin=self.ready["origin"],
            bearer_token=self._sessions["supervisor"]
            if role == "supervisor"
            else self._sessions["workers"][index],
            scope=initialize.scope,
            role=role,
            robot_id=robot_id,
            actor_id=UUID(
                identity["supervisor_actor_id"]
                if role == "supervisor"
                else robot["worker_actor_id"]
            ).bytes,
            coordinator_generation=generation,
            retained_generation_recovery=generation > 1,
            staged=staged,
            full=full,
            planning_enabled=full and role == "supervisor",
            cooperative_primary_ids=primaries if role == "worker" else (),
            service_primary_ids=service_primaries if role == "worker" else (),
            operation_directory=runtime_directory(self.native.workspace, directory_name),
            assignment_robot_ids=roster if role == "supervisor" and len(roster) > 1 else None,
            skill_operations=(
                operations
                if role == "worker" and any(op not in {"navigate", "park"} for op in operations)
                else ("navigate", "park")
            ),
        )

    async def __aexit__(self, _kind, _value, _traceback):
        if self.child is not None and self.child.returncode is None:
            self.child.terminate()
            try:
                await asyncio.wait_for(self.child.wait(), timeout=5)
            except asyncio.TimeoutError:
                self.child.kill()
                await self.child.wait()
        if self._errors is not None:
            errors = await self._errors
            if errors:
                retain(self.native.workspace, f"backend-{uuid7()}.stderr", errors)
            self._errors = None


async def run_live_g1(backend: BackendRun, *, codex_binary: Path, budget_path: Path):
    """Run the two G1 model roles under the existing cumulative operator cap.

    This is explicitly LIVE. A missing approval refuses before budget or model
    startup; there is no fixture fallback. Only canonical context closes G1.
    """
    from engram_swarm.agents.budget import LiveBudget
    from engram_swarm.agents.codex import CodexDriver, ToolCall

    if backend.ready is None or not backend.ready.get("policy_activated") or not backend.live:
        raise LaunchError("OPERATOR_POLICY_APPROVAL_REQUIRED")
    supervisor = backend.mission_tools("supervisor")
    worker = backend.mission_tools("worker")
    with LiveBudget.reserve(budget_path, total_seconds=1800, window_seconds=300) as budget:
        driver = CodexDriver.live(binary=codex_binary, budget=budget, turn_seconds=60)
        receipts = []
        for role, goal, tools in (
            (
                "supervisor",
                "Read the current Engram mission context. Assign the ready C1 navigation task using its current task and robot revisions. Stop after the assignment receipt. Assignment does not mean the task succeeded.",
                supervisor,
            ),
            (
                "worker",
                "Read your current Engram worker context. Request the assigned navigation skill using exactly the available skill and current revisions. Stop after the request receipt. A request or controller report does not mean verified success.",
                worker,
            ),
        ):
            budget.require_time()
            if backend.child.returncode is not None or backend.native.host.done():
                raise LaunchError("RUNTIME_STOPPED")
            backend.model_activity(1)
            try:
                result = await driver.run(goal=goal, role=role, tools=tools.tools())
            finally:
                backend.model_activity(0)
            receipt = {"role": role, "receipt": result.receipt, "final_text": result.final_text}
            retain(backend.native.workspace, f"live-{role}-{uuid7()}.json", encoded(receipt))
            receipts.append(receipt)
        for attempt in range(30):
            budget.require_time()
            if backend.child.returncode is not None or backend.native.host.done():
                raise LaunchError("RUNTIME_STOPPED")
            context = await supervisor.tools()[0].handler(
                ToolCall(
                    "launcher",
                    "verification",
                    str(attempt),
                    {"afterTaskName": "", "expectedMissionSequence": "0", "maxTasks": 16},
                )
            )
            tasks = context.get("context", {}).get("tasks", [])
            if tasks and all(task.get("state") == "TASK_STATE_VERIFIED" for task in tasks):
                elapsed = budget.finish()
                result = {
                    "schema_version": "engram.swarm-demo/live-g1-result.v1",
                    "canonical_context": context,
                    "live_seconds": elapsed,
                    "browser_acceptance": "NOT_RUN",
                }
                retain(backend.native.workspace, f"live-result-{uuid7()}.json", encoded(result))
                return result
            await asyncio.sleep(1)
        budget.finish()
        raise LaunchError("CANONICAL_VERIFICATION_NOT_OBSERVED")


async def run_live_fleet(backend: BackendRun, *, goal: str, codex_binary: Path, budget_path: Path):
    """Run installed worker contexts within one existing cumulative LIVE window.

    Exact policy approval must already be bound by BackendRun. This entry point
    never substitutes fixture models. It returns operational progress only;
    independent construction evaluation and campaign acceptance stay separate.
    """
    from uuid import UUID
    from engram_swarm.agents.budget import LiveBudget
    from engram_swarm.agents.codex import CodexDriver
    from engram_swarm.agents.fleet import run_fleet

    if backend.ready is None or not backend.ready.get("policy_activated") or not backend.live:
        raise LaunchError("OPERATOR_POLICY_APPROVAL_REQUIRED")
    initialized = wire.GatewayInitialize.FromString(backend.native.initialize)
    if initialized.execution_profile_version not in {
        "engram.swarm-demo/execution-profile.v4",
        "engram.swarm-demo/execution-profile.v5",
        "engram.swarm-demo/execution-profile.v6",
    }:
        raise LaunchError("INSTALLED_FLEET_PROFILE_REQUIRED")
    installed = {bytes(skill.binding.robot_id) for skill in initialized.skills}
    installed.update(
        bytes(rule.binding.cooperative.partner_robot_id)
        for rule in initialized.skills
        if rule.binding.HasField("cooperative")
    )
    installed.update(
        bytes(rule.binding.service.recipient_robot_id)
        for rule in initialized.skills
        if rule.binding.HasField("service")
    )
    workers = {
        UUID(robot["robot_id"]).bytes: backend.mission_tools("worker", robot_name=robot["name"])
        for robot in backend.native.identity["robots"]
        if UUID(robot["robot_id"]).bytes in installed
    }
    if not workers or set(workers) != installed:
        raise LaunchError("INSTALLED_WORKER_ROSTER_MISMATCH")
    supervisor = backend.mission_tools("supervisor")

    def retained(receipt):
        retain(backend.native.workspace, f"fleet-model-{uuid7()}.json", encoded(receipt))

    def require_runtime():
        if backend.child.returncode is not None or backend.native.host.done():
            raise LaunchError("RUNTIME_STOPPED")

    async def runtime_guard():
        while True:
            require_runtime()
            await asyncio.sleep(0.1)

    require_runtime()
    with LiveBudget.reserve(budget_path, total_seconds=1800, window_seconds=300) as budget:
        driver = CodexDriver.live(binary=codex_binary, budget=budget, turn_seconds=60)
        work = asyncio.create_task(
            run_fleet(
                goal=goal,
                driver=driver,
                supervisor=supervisor,
                workers=workers,
                max_seconds=budget.require_time() - 2,
                record_receipt=retained,
                activity=backend.model_activity,
            )
        )
        guard = asyncio.create_task(runtime_guard())
        try:
            done, _ = await asyncio.wait({work, guard}, return_when=asyncio.FIRST_COMPLETED)
            if guard in done:
                guard.result()
            result = await work
        finally:
            for task in (work, guard):
                if not task.done():
                    task.cancel()
            await asyncio.gather(work, guard, return_exceptions=True)
            backend.model_activity(0)
            elapsed = budget.finish()
        result.update(schema_version="engram.swarm-demo/live-fleet-result.v1", live_seconds=elapsed)
        retain(backend.native.workspace, f"fleet-result-{uuid7()}.json", encoded(result))
        return result


def private_document(path: Path, *, limit=65_536):
    """Read a bounded owned local config without following links."""
    if not path.is_absolute() or path.resolve() != path:
        raise LaunchError("ABSOLUTE_PRIVATE_CONFIG_REQUIRED")
    with assets.directory(path.parent) as parent:
        with assets.local_file(parent, path.name) as source:
            info = os.fstat(source.fileno())
            if (
                info.st_uid != os.getuid()
                or stat.S_IMODE(info.st_mode) != 0o600
                or info.st_nlink != 1
                or not 0 < info.st_size <= limit
            ):
                raise LaunchError("PRIVATE_CONFIG_REQUIRED")
            return assets.strict_json(source.read(limit + 1))


def operator_approval(path: Path, candidate: dict) -> str:
    """Validate the operator's exact retained approval; never create one."""
    approval = private_document(path)
    if (
        set(approval) != {"candidate_sha256", "cedar_policy_sha256", "operator_approved"}
        or approval["operator_approved"] is not True
        or approval["candidate_sha256"] != candidate["candidate_sha256"]
        or approval["cedar_policy_sha256"] != candidate["cedar_policy_sha256"]
    ):
        raise LaunchError("OPERATOR_APPROVAL_MISMATCH")
    return approval["cedar_policy_sha256"]


class BrowserRun:
    """A separate owned browser, provisioned by the trusted launcher."""

    def __init__(self, backend: BackendRun, cli: Path):
        self.backend, self.cli = backend, cli
        self.session = f"swarm-{uuid7()}"
        self.recording_path = backend.native.workspace / f"{self.session}.webm"
        self.recording = False

    async def command(self, *arguments):
        import shutil

        async def bounded_read(stream, limit):
            try:
                await stream.readexactly(limit + 1)
            except asyncio.IncompleteReadError as end:
                return end.partial
            raise LaunchError("BROWSER_COMMAND_FAILED")

        node = shutil.which("node")
        if node is None or not self.cli.is_absolute() or self.cli.resolve() != self.cli:
            raise LaunchError("PINNED_BROWSER_CLI_REQUIRED")
        child = await asyncio.create_subprocess_exec(
            node,
            str(self.cli),
            f"-s={self.session}",
            *arguments,
            cwd=self.backend.native.workspace,
            stdin=asyncio.subprocess.DEVNULL,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
        )
        try:
            output, _, code = await asyncio.wait_for(
                asyncio.gather(
                    bounded_read(child.stdout, 1_048_576),
                    bounded_read(child.stderr, 65_536),
                    child.wait(),
                ),
                timeout=30,
            )
            if code:
                raise LaunchError("BROWSER_COMMAND_FAILED")
            # CLI-generated cookie-loading code may contain private values.
            # Never forward its output into model context or public logs.
            return output
        finally:
            if child.returncode is None:
                child.kill()
                await child.wait()

    async def __aenter__(self):
        if self.backend.browser_state_path is None or not self.backend.ready.get("viewer_url"):
            raise LaunchError("VIEWER_SESSION_REQUIRED")
        try:
            await self.command(
                "open", "--headed", "--browser", "chrome", "--idle-timeout", "300000"
            )
            await self.command("resize", "1920", "1080")
            await self.command("state-load", str(self.backend.browser_state_path))
            await self.command("video-start", str(self.recording_path), "--size", "1920x1080")
            self.recording = True
            await self.command("goto", self.backend.ready["viewer_url"])
            retain(
                self.backend.native.workspace,
                "browser-ready.json",
                encoded({"recording_path": str(self.recording_path), "session": self.session}),
            )
            return self
        except BaseException:
            await self.__aexit__(None, None, None)
            raise

    async def __aexit__(self, _kind, _value, _traceback):
        try:
            if self.recording:
                await self.command("video-stop")
                self.recording = False
        finally:
            await self.command("close")


async def launch_config(config_path: Path, *, live: bool):
    """Explicit operator entry point; installed binaries and imported assets only."""
    config = private_document(config_path)
    required = {
        "workspace",
        "scene_root",
        "binary",
        "database_url",
        "setup_url",
        "ui_root",
        "browser_cli",
    }
    optional = {
        "codex_binary",
        "budget_path",
        "approval_path",
        "native_variant",
        "identity_path",
        "material_path",
    }
    if not required <= config.keys() or config.keys() - required - optional:
        raise LaunchError("INVALID_LAUNCH_CONFIGURATION")
    if live and not {"codex_binary", "budget_path", "approval_path"} <= config.keys():
        raise LaunchError("LIVE_CONFIGURATION_REQUIRED")
    workspace = Path(config["workspace"])
    full = config.get("native_variant") == "construction-full"
    if full:
        if not {"identity_path", "material_path"} <= config.keys():
            raise LaunchError("INSTALLED_MATERIAL_REQUIRED")
        identity = private_document(Path(config["identity_path"]))
        identity["installed_material"] = private_document(
            Path(config["material_path"]), limit=2_097_152
        )
    else:
        if "identity_path" in config or "material_path" in config:
            raise LaunchError("INSTALLED_VARIANT_REQUIRED")
        identity = new_identity(
            "swarm-construction-demo", valid_for_seconds=86_400 if live else 3600
        )
    if "native_variant" in config:
        if type(config["native_variant"]) is not str or config["native_variant"] not in {
            "g1",
            "construction-v1",
            "construction-full",
        }:
            raise LaunchError("UNSUPPORTED_NATIVE_VARIANT")
        identity["native_variant"] = config["native_variant"]
    async with NativeRun(
        workspace, Path(config["scene_root"]), Path(config["binary"]), identity
    ) as native:
        print(
            json.dumps(
                {
                    "candidate_path": str(workspace / "candidate.json"),
                    "candidate_sha256": native.candidate["candidate_sha256"],
                    "cedar_policy_sha256": native.candidate["cedar_policy_sha256"],
                    "status": "AWAITING_OPERATOR_POLICY_APPROVAL" if live else "PREPARED",
                    "candidate_not_after_unix_seconds": identity["not_after"],
                }
            ),
            flush=True,
        )
        approved = None
        if live:
            # Keep this exact native boot alive while the operator reviews it.
            # The launcher never creates this approval record itself.
            # Review consumes no LIVE budget. Source validity remains bounded;
            # expiry requires a new candidate and a new exact approval.
            approval_path = Path(config["approval_path"])
            while True:
                if native.host.done():
                    raise LaunchError("NATIVE_STOPPED")
                if time.time() >= identity["not_after"]:
                    raise LaunchError("OPERATOR_APPROVAL_CANDIDATE_EXPIRED")
                try:
                    approved = operator_approval(approval_path, native.candidate)
                except FileNotFoundError:
                    await asyncio.sleep(1)
                    continue
                break
        async with BackendRun(
            native,
            database_url=config["database_url"],
            setup_url=config["setup_url"],
            approved_policy_sha256=approved,
            ui_root=Path(config["ui_root"]),
            live=live,
        ) as backend:
            print(json.dumps(backend.ready), flush=True)
            async with BrowserRun(backend, Path(config["browser_cli"])):
                if live:
                    runner = run_live_fleet if full else run_live_g1
                    arguments = (
                        {
                            "goal": "Complete the original 28-part construction goal with all 96 retained requirements, using the admitted plan catalogue, public observations and verified Outcomes. Preserve unknown work and exact recovery identities."
                        }
                        if full
                        else {}
                    )
                    result = await runner(
                        backend,
                        codex_binary=Path(config["codex_binary"]),
                        budget_path=Path(config["budget_path"]),
                        **arguments,
                    )
                    print(json.dumps(result), flush=True)
                else:
                    await backend.child.wait()
                    if backend.child.returncode:
                        raise LaunchError("BACKEND_STOPPED")


def main():
    import argparse

    parser = argparse.ArgumentParser(
        description="Launch the actual authored G1 world and Engram backend"
    )
    parser.add_argument(
        "--config", required=True, type=Path, help="owned mode-0600 local configuration"
    )
    parser.add_argument(
        "--live",
        action="store_true",
        help="wait for exact operator approval, then use the bounded Codex driver",
    )
    arguments = parser.parse_args()
    try:
        asyncio.run(launch_config(arguments.config, live=arguments.live))
    except (LaunchError, assets.ImportFailure) as error:
        raise SystemExit(str(error)) from None


if __name__ == "__main__":
    main()
