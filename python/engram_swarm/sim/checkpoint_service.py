"""Closed mobile-service state capsule for private continuation v2."""

from dataclasses import dataclass, fields
import math

from engram_swarm.controllers.battery_service import ExchangeCommand, MobileBatteryService
from engram_swarm.controllers.manipulation import LiftCommand, ManipulationCommand
from .energy import PackState
from .mechanisms import connector_name
from .profiles import PhysicsError


@dataclass(frozen=True)
class MobileServiceState:
    tick: int
    command: ExchangeCommand | None
    phase: str
    reason: str | None
    accepted_tick: int | None
    journal: list
    old_pack_at_isolation: dict | None
    replacement_before: dict | None
    postcheck_measurements: dict
    current: str | None
    stage: str
    mobile_command: ExchangeCommand | None
    mobile_accepted_tick: int | None
    mobile_journal: list
    stable_since: int | None
    linear: float
    fork_key: str | None
    model_sha256: str


def capture(service):
    return MobileServiceState(
        **{f.name: getattr(service, f.name, None) for f in fields(MobileServiceState)}
    )


def require(condition, reason):
    if not condition:
        raise PhysicsError("INVALID_CHECKPOINT", reason)


def _commands(world, identity):
    result = {}
    for suffix, kind, pack, destination in (
        ("old-pick", "pickup", "pack-C1", None),
        ("old-place", "place", "pack-C1", "depleted-1"),
        ("new-pick", "pickup", "pack-spare-1", None),
        ("new-place", "place", "pack-spare-1", "C1-replacement"),
    ):
        key = identity + ":" + suffix
        result[key] = ManipulationCommand(key, "S1", kind, pack, 0, destination, 15000)
    height = world._battery_layout.configuration["approach_fork_height_m"]
    for suffix, target in (
        ("approach-clearance", height),
        ("departure-clearance", height),
        ("lift-test", 0.05),
        ("lift-return", 0),
    ):
        key = identity + ":" + suffix
        result[key] = LiftCommand(key, "C1", target, 4000)
    return result


def _pack_snapshot(snapshot, pack, custody):
    require(
        type(snapshot) is dict
        and set(snapshot) == {f.name for f in fields(PackState)}
        and snapshot["pack_id"] == pack
        and snapshot["custody"] == custody
        and all(
            type(value) in (float, int)
            and math.isfinite(value)
            and (name == "temperature_c" or value >= 0)
            for name, value in snapshot.items()
            if name not in {"pack_id", "custody"}
        ),
        "SERVICE_PACK_SNAPSHOT",
    )


def _references(world, state, expected):
    mechanism = world._manipulation
    prefix = state.mobile_command.execution_id + ":"
    active = [
        (execution.command.robot_name, key)
        for key, execution in mechanism.executions.items()
        if key.startswith(prefix)
        and execution.phase not in {"COMPLETED", "HELD", "PLACED", "STOPPED", "FAILED"}
    ]
    require(
        len(dict(active)) == len(active)
        and mechanism.active == dict(active)
        and all(
            key in {state.current, state.fork_key}
            and key in expected
            and expected[key].robot_name == name
            for name, key in active
        ),
        "SERVICE_ACTIVE_MANIPULATION",
    )
    for name in ("C1", "S1"):
        history = [e for e in mechanism.executions.values() if e.command.robot_name == name]
        if history:
            latest = max(history, key=lambda e: e.accepted_tick)
            require(mechanism.latest.get(name) == latest.command.execution_id, "SERVICE_LATEST")
    attached = []
    for pack, suffix in (("pack-C1", "old-pick"), ("pack-spare-1", "new-pick")):
        identity = world._model.equality(connector_name("S1", pack, 0)).id
        if world._data.eq_active[identity]:
            attached.append(prefix + suffix)
    held = mechanism.attachments.get("S1")
    require(
        len(attached) <= 1 and attached == ([] if held is None else [held.command.execution_id]),
        "SERVICE_ATTACHMENT",
    )


def validate(world, state):
    require(type(state) is MobileServiceState, "SERVICE_STATE_TYPE")
    require(state.tick == world.tick, "SERVICE_CLOCK")
    command = state.mobile_command
    require(
        type(command) is ExchangeCommand
        and (command.recipient, command.replacement_pack, command.depleted_cradle)
        == ("C1", "pack-spare-1", "depleted-1")
        and type(state.mobile_accepted_tick) is int
        and 0 <= state.mobile_accepted_tick <= world.tick,
        "SERVICE_COMMAND",
    )
    require(state.command is None or state.command == command, "SERVICE_COMMAND")
    require((state.accepted_tick is None) == (state.command is None), "SERVICE_CLOCK")
    require(
        state.accepted_tick is None
        or state.mobile_accepted_tick <= state.accepted_tick <= world.tick,
        "SERVICE_CLOCK",
    )
    require(
        state.stable_since is None
        or state.mobile_accepted_tick <= state.stable_since <= world.tick,
        "SERVICE_CLOCK",
    )
    require(
        state.stage
        in {
            "CLEAR_FORK",
            "APPROACH_STAND",
            "DEPLOY_STAND",
            "STAND_HELD",
            "EXCHANGE",
            "DEPARTURE_CLEARANCE",
            "LOWER_STAND",
            "DEPART_STAND",
            "RELEASED",
            "UNKNOWN",
        },
        "SERVICE_STAGE",
    )
    require(
        state.phase
        in {
            "IDLE",
            "ISOLATED",
            "UNLATCH_OLD",
            "PICK_OLD",
            "OLD_ATTACHED",
            "OLD_HELD",
            "PLACE_OLD",
            "VERIFY_OLD_STAGING",
            "OLD_STAGED",
            "PICK_NEW",
            "NEW_ATTACHED",
            "NEW_HELD",
            "PLACE_NEW",
            "VERIFY_NEW_PLACEMENT",
            "LATCH_NEW",
            "CONNECTED_POSTCHECK",
            "POSTCHECK_RETURN",
            "COMPLETED",
            "UNKNOWN",
            "CANCELLING",
        },
        "SERVICE_PHASE",
    )
    require(state.fork_key is not None, "SERVICE_EXECUTION_REFERENCE")
    require(
        state.current is not None or state.phase in {"IDLE", "ISOLATED", "UNLATCH_OLD", "UNKNOWN"},
        "SERVICE_EXECUTION_REFERENCE",
    )
    for key in (state.current, state.fork_key):
        require(
            key is None
            or key.startswith(command.execution_id + ":")
            and key in world._manipulation.executions,
            "SERVICE_EXECUTION_REFERENCE",
        )
    expected = _commands(world, command.execution_id)
    for key, execution in world._manipulation.executions.items():
        if key.startswith(command.execution_id + ":"):
            require(
                key in expected and execution.command == expected[key], "SERVICE_COMMAND_BINDING"
            )
    require(
        state.fork_key
        in {
            command.execution_id + ":approach-clearance",
            command.execution_id + ":departure-clearance",
        },
        "SERVICE_EXECUTION_REFERENCE",
    )
    suffix = {
        "PICK_OLD": "old-pick",
        "OLD_ATTACHED": "old-pick",
        "PLACE_OLD": "old-place",
        "VERIFY_OLD_STAGING": "old-place",
        "PICK_NEW": "new-pick",
        "NEW_ATTACHED": "new-pick",
        "PLACE_NEW": "new-place",
        "VERIFY_NEW_PLACEMENT": "new-place",
        "LATCH_NEW": "new-place",
        "CONNECTED_POSTCHECK": "lift-test",
        "POSTCHECK_RETURN": "lift-return",
        "COMPLETED": "lift-return",
    }.get(state.phase)
    require(
        suffix is None or state.current == command.execution_id + ":" + suffix,
        "SERVICE_EXECUTION_REFERENCE",
    )
    _pack_snapshot(state.replacement_before, "pack-spare-1", "cradle-pack-spare-1")
    if state.command is not None:
        _pack_snapshot(state.old_pack_at_isolation, "pack-C1", "C1")
    else:
        require(state.old_pack_at_isolation is None, "SERVICE_PACK_SNAPSHOT")
    measurements = state.postcheck_measurements
    require(
        set(measurements)
        <= {"start_tick", "peak_tick", "peak_position_m", "return_tick", "return_position_m"},
        "SERVICE_POSTCHECK",
    )
    require(
        ("peak_tick" in measurements) == ("peak_position_m" in measurements)
        and ("return_tick" in measurements) == ("return_position_m" in measurements),
        "SERVICE_POSTCHECK",
    )
    connected = state.phase in {"CONNECTED_POSTCHECK", "POSTCHECK_RETURN", "COMPLETED"}
    require(not (connected or measurements) or "start_tick" in measurements, "SERVICE_POSTCHECK")
    require(
        (state.phase not in {"POSTCHECK_RETURN", "COMPLETED"} or "peak_tick" in measurements)
        and (state.phase != "COMPLETED" or "return_tick" in measurements),
        "SERVICE_POSTCHECK",
    )
    require(
        all(
            type(measurements[name]) in (int, float) and math.isfinite(measurements[name])
            for name in ("peak_position_m", "return_position_m")
            if name in measurements
        ),
        "SERVICE_POSTCHECK",
    )
    prior = state.accepted_tick
    for name in ("start_tick", "peak_tick", "return_tick"):
        if name in measurements:
            tick = measurements[name]
            require(
                type(tick) is int and prior is not None and prior <= tick <= world.tick,
                "SERVICE_POSTCHECK",
            )
            prior = tick
    for journal, sequenced in ((state.journal, True), (state.mobile_journal, False)):
        prior = state.mobile_accepted_tick
        for sequence, entry in enumerate(journal, 1):
            require(
                type(entry) is dict
                and set(entry)
                == (
                    {"sequence", "tick", "phase", "pack_custody", "active_bay_latches"}
                    if sequenced
                    else {"tick", "stage", "stand"}
                )
                and (not sequenced or entry.get("sequence") == sequence)
                and type(entry.get("tick")) is int
                and prior <= entry["tick"] <= world.tick,
                "SERVICE_JOURNAL",
            )
            prior = entry["tick"]
    require(
        bool(state.mobile_journal)
        and state.mobile_journal[0]["tick"] == state.mobile_accepted_tick
        and state.mobile_journal[0]["stage"] == "CLEAR_FORK",
        "SERVICE_JOURNAL",
    )
    if state.journal:
        require(
            state.journal[0]["tick"] == state.accepted_tick
            and state.journal[0]["phase"] == "ISOLATED",
            "SERVICE_JOURNAL",
        )
    require(
        bool(state.mobile_journal) and state.mobile_journal[-1].get("stage") == state.stage,
        "SERVICE_JOURNAL",
    )
    require(
        (state.command is None and not state.journal and state.phase == "IDLE")
        or state.command is not None
        and bool(state.journal)
        and state.journal[-1].get("phase") == state.phase,
        "SERVICE_JOURNAL",
    )
    require(
        len(state.model_sha256) == 64 and len(bytes.fromhex(state.model_sha256)) == 32,
        "SERVICE_MODEL_IDENTITY",
    )
    isolated = world._energy._service
    isolation_required = state.command is not None and (
        state.phase not in {"CONNECTED_POSTCHECK", "POSTCHECK_RETURN", "COMPLETED"}
        or state.stage == "UNKNOWN"
    )
    require(
        isolated == ({"C1": (command.execution_id, 500.0)} if isolation_required else {}),
        "SERVICE_ISOLATION",
    )
    _references(world, state, expected)


def rebind(world, state):
    validate(world, state)
    service = MobileBatteryService(world)
    for field in fields(state):
        setattr(service, field.name, getattr(state, field.name))
    world._battery_service = service
