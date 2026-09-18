"""Private exact native/database cuts; reopening grants no execution authority."""

import base64
import hashlib
import json
import sqlite3
import struct

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import _decode_wire, _uuid
from .checkpoint import export_world, export_service_world, restore_world
from .gateway_checkpoint import MAX_CUT_BYTES, atomic_cas, canonical_json, read_cas
from .gateway_wire import canonical

MAGIC = b"EGSWFR01"
VERSION = "engram.swarm-demo/gateway-frozen-continuation.v1"
STANDALONE_MAGIC = b"EGSWFR02"
STANDALONE_VERSION = "engram.swarm-demo/gateway-frozen-continuation.v2"
TABLES = {
    # Schema changes can install triggers without changing any retained row.
    "native_schema": ("type,name,tbl_name,sql", "sqlite_schema", "name"),
    "configuration": ("singleton,boot,bytes", "configuration", "singleton"),
    "grants": ("execution,lease,request,command,actor,revoked,accepted", "grants", "execution"),
    "reports": ("cursor,execution,bytes", "reports", "cursor"),
    "report_sequence": ("name,seq", "sqlite_sequence WHERE name='reports'", "name"),
    "generation_authority": (
        "singleton,generation,pending,configuration",
        "generation_authority",
        "singleton",
    ),
    "generation_transitions": (
        "identity,begin_request,actor,activation",
        "generation_transitions",
        "identity",
    ),
    "restore_transitions": ("identity,binding,actor,activation", "restore_transitions", "identity"),
}


def _require(condition, reason):
    if not condition:
        raise ValueError("INVALID_GATEWAY_CONTINUATION: " + reason)


def _cell(value):
    return {"base64": base64.b64encode(value).decode()} if type(value) is bytes else value


def check_database_size(database):
    """Bound every retained cell before materializing configuration or grants."""
    size = 0
    for columns, source, _ in TABLES.values():
        lengths = "+".join(
            f"coalesce(length(CAST({column} AS BLOB)),0)" for column in columns.split(",")
        )
        # Fixed trusted schema names only; per-row overhead also bounds empty cells.
        query = f"SELECT coalesce(sum(16+{lengths}),0) FROM {source}"
        size += database.execute(query).fetchone()[0]
        _require(size <= MAX_CUT_BYTES, "DATABASE_SIZE")


def _snapshot(database, pending=None):
    """Normalize only the currently committed checkpoint's self-reference."""
    result, size = {}, 0
    for table, (columns, source, order) in TABLES.items():
        result[table] = []
        last = None
        query = f"SELECT {columns} FROM {source} ORDER BY {order}"
        for row in database.execute(query):
            last = row
            if pending is not None and table == "reports" and row[0] == pending.report_cursor:
                row = (pending.report_cursor, pending.execution_id, canonical(pending))
            encoded = [_cell(cell) for cell in row]
            size += len(canonical_json(encoded))
            _require(size <= MAX_CUT_BYTES, "DATABASE_SIZE")
            result[table].append(encoded)
        if pending is not None and table == "reports":
            _require(
                last is not None and last[:2] == (pending.report_cursor, pending.execution_id),
                "REPORT_CURSOR",
            )
    return result


def encode(owner, pending):
    _require(
        not owner.failure and not owner.dispatch_fault and not owner.stopping.is_set(),
        "OWNER_FAULT",
    )
    return _encode(
        owner,
        MAGIC,
        VERSION,
        {
            "database": _snapshot(owner.db, pending),
            "pending_report": base64.b64encode(canonical(pending)).decode(),
        },
    )


def _encode(owner, magic, version, fields):
    native = (
        export_service_world(owner.world)
        if owner.world._battery_service is not None
        else export_world(owner.world)
    )
    manifest = canonical_json(
        {
            "version": version,
            "implementation": owner.implementation,
            "wire_descriptor_sha256": hashlib.sha256(wire.DESCRIPTOR.serialized_pb).hexdigest(),
            "configuration_sha256": owner.configuration_sha256.hex(),
            "boot_id": owner.boot_id.hex(),
            "records": {
                execution.hex(): {
                    "submitted": record.submitted,
                    "native_accepted_tick": record.native_accepted_tick,
                    "uncertain": record.uncertain,
                    "stop_reason": record.stop_reason,
                }
                for execution, record in sorted(owner.grants.items())
            },
            "native_sha256": hashlib.sha256(native).hexdigest(),
            **fields,
        }
    )
    result = magic + struct.pack("!QQ", len(manifest), len(native)) + manifest + native
    _require(len(result) <= MAX_CUT_BYTES, "CUT_SIZE")
    return result


def restore(owner, config, digest):
    raw = read_cas(owner.checkpoints, digest, ".bin", MAX_CUT_BYTES)
    if raw[:8] == STANDALONE_MAGIC:
        return _restore_standalone(owner, config, digest, raw)
    manifest, native = _decode(owner, config, raw, MAGIC, VERSION, {"pending_report"})
    pending = wire.AdapterReport.FromString(
        base64.b64decode(manifest["pending_report"], validate=True)
    )
    _require(
        not pending.effect_checkpoint_sha256
        and pending.gateway_boot_id.hex() == manifest["boot_id"]
        and pending.gateway_boot_id != owner.boot_id
        and pending.phase
        in {wire.ADAPTER_PHASE_COMPLETED, wire.ADAPTER_PHASE_STOPPED, wire.ADAPTER_PHASE_FAILED},
        "REPORT_PREIMAGE",
    )
    row = owner.db.execute(
        "SELECT bytes FROM reports WHERE cursor=?", (pending.report_cursor,)
    ).fetchone()
    committed = wire.AdapterReport()
    committed.CopyFrom(pending)
    committed.effect_checkpoint_sha256 = digest
    _require(row == (canonical(committed),), "REPORT_NOT_COMMITTED")
    _require(manifest["database"] == _snapshot(owner.db, pending), "DATABASE_CHANGED")
    _install(owner, config, manifest, native, pending.time.tick)


def _decode(owner, config, raw, magic, version, fields):
    _require(len(raw) >= 24 and raw[:8] == magic, "FORMAT")
    metadata_size, native_size = struct.unpack("!QQ", raw[8:24])
    _require(
        metadata_size > 0 and native_size > 0 and 24 + metadata_size + native_size == len(raw),
        "SIZE",
    )
    metadata = raw[24 : 24 + metadata_size]
    manifest = json.loads(metadata)
    _require(canonical_json(manifest) == metadata, "CANONICAL_METADATA")
    _require(
        set(manifest)
        == {
            "version",
            "implementation",
            "wire_descriptor_sha256",
            "configuration_sha256",
            "boot_id",
            "database",
            "records",
            "native_sha256",
        }
        | fields,
        "FIELDS",
    )
    _require(
        manifest["version"] == version and manifest["implementation"] == owner.implementation,
        "IMPLEMENTATION",
    )
    _require(
        manifest["wire_descriptor_sha256"]
        == hashlib.sha256(wire.DESCRIPTOR.serialized_pb).hexdigest(),
        "WIRE_DESCRIPTOR",
    )
    encoded = canonical(config)
    _require(
        manifest["configuration_sha256"] == hashlib.sha256(encoded).hexdigest()
        and owner.old_configuration == (encoded,),
        "CONFIGURATION",
    )
    return manifest, raw[24 + metadata_size :]


def _install(owner, config, manifest, native, tick):
    _require(set(manifest["records"]) == {key.hex() for key in owner.grants}, "RECORD_SET")
    world, robots, skills, configuration_digest = owner.prepare_configuration(config)
    restored = restore_world(native, bytes.fromhex(manifest["native_sha256"]), lambda: world)
    _require(restored.tick == tick, "CUT_CLOCK")
    for identifier, record in owner.grants.items():
        state = manifest["records"][identifier.hex()]
        _require(
            type(state) is dict
            and set(state) == {"submitted", "native_accepted_tick", "uncertain", "stop_reason"},
            "RECORD_FIELDS",
        )
        _require(
            type(state["submitted"]) is bool
            and type(state["uncertain"]) is bool
            and type(state["stop_reason"]) is str,
            "RECORD_TYPES",
        )
        tick = state["native_accepted_tick"]
        _require(tick is None or type(tick) is int and 0 <= tick <= restored.tick, "ACCEPTED_CLOCK")
        _require(not state["submitted"] or record.accepted and tick is not None, "SUBMISSION")
        for name, value in state.items():
            setattr(record, name, value)
    owner.config, owner.robots, owner.skills = config, robots, skills
    owner.world, owner.configuration_sha256 = restored, configuration_digest


def freeze(owner, request, actor, require):
    """One authenticated owner-thread operation; a failed capture stays frozen."""
    encoded = canonical(request)
    if owner.freeze_request is not None:
        require(
            owner.freeze_request == (encoded, actor),
            "FREEZE_IDENTITY_CONFLICT",
            wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
        )
        require(
            owner.frozen_cut is not None,
            "FREEZE_CAPTURE_UNAVAILABLE",
            wire.ERROR_CODE_UNKNOWN_EFFECT,
        )
        try:
            read_cas(owner.checkpoints, owner.frozen_cut.cut_sha256, ".bin", MAX_CUT_BYTES)
        except OSError:
            require(False, "FREEZE_CAPTURE_UNAVAILABLE", wire.ERROR_CODE_UNKNOWN_EFFECT)
        return wire.GatewayReply(frozen_cut=owner.frozen_cut)
    require(not owner.frozen, "RESTORE_FROZEN", wire.ERROR_CODE_SCOPE_DENIED)
    _uuid(request.checkpoint_id)
    require(
        request.configuration_sha256 == owner.configuration_sha256
        and request.expected_generation == owner.generation.current
        and not owner.generation.pending,
        "FREEZE_BINDING",
        wire.ERROR_CODE_SCOPE_DENIED,
    )
    owner.freeze_request = (encoded, actor)
    owner.frozen = True
    try:
        # The owner cannot advance between quiescing, the read snapshot and export.
        owner.db.execute("BEGIN")
        check_database_size(owner.db)
        _require(not owner.failure and not owner.dispatch_fault, "OWNER_FAULT")
        cut = wire.GatewayFrozenCut(
            checkpoint_id=request.checkpoint_id,
            original_boot_id=owner.boot_id,
            configuration_sha256=owner.configuration_sha256,
            time=owner.simulation_time(owner.world.tick),
            reports=owner.generation.references(owner),
            report_cursor=owner.db.execute(
                "SELECT coalesce(max(cursor),0) FROM reports"
            ).fetchone()[0],
        )
        data = _encode(
            owner,
            STANDALONE_MAGIC,
            STANDALONE_VERSION,
            {
                "database": _snapshot(owner.db),
                "freeze_request": base64.b64encode(encoded).decode(),
                "freeze_actor": actor.hex(),
                "frozen_cut": base64.b64encode(canonical(cut)).decode(),
            },
        )
        _require(owner.checkpoint_bytes + len(data) <= 512 * 1024 * 1024, "CHECKPOINT_CAPACITY")
        cut.cut_sha256 = atomic_cas(owner.checkpoints, data, ".bin", MAX_CUT_BYTES)
        owner.checkpoint_bytes += len(data)
        owner.frozen_cut = cut
    except (ValueError, TypeError, OSError, sqlite3.Error):
        require(False, "FREEZE_CAPTURE_UNAVAILABLE", wire.ERROR_CODE_UNKNOWN_EFFECT)
    return wire.GatewayReply(frozen_cut=owner.frozen_cut)


def _restore_standalone(owner, config, digest, raw):
    manifest, native = _decode(
        owner,
        config,
        raw,
        STANDALONE_MAGIC,
        STANDALONE_VERSION,
        {"freeze_request", "freeze_actor", "frozen_cut"},
    )
    encoded = base64.b64decode(manifest["freeze_request"], validate=True)
    request = _decode_wire(encoded, wire.GatewayFreeze)
    actor = bytes.fromhex(manifest["freeze_actor"])
    _uuid(request.checkpoint_id)
    _uuid(actor)
    cut = _decode_wire(
        base64.b64decode(manifest["frozen_cut"], validate=True), wire.GatewayFrozenCut
    )
    _uuid(cut.original_boot_id)
    _require(
        not cut.cut_sha256
        and cut.checkpoint_id == request.checkpoint_id
        and cut.original_boot_id.hex() == manifest["boot_id"]
        and cut.original_boot_id != owner.boot_id
        and owner.db.execute("SELECT boot FROM configuration WHERE singleton=1").fetchone()
        == (cut.original_boot_id,)
        and cut.configuration_sha256 == request.configuration_sha256
        and cut.configuration_sha256.hex() == manifest["configuration_sha256"]
        and request.expected_generation == owner.generation.current
        and not owner.generation.pending,
        "FREEZE_PREIMAGE",
    )
    _require(manifest["database"] == _snapshot(owner.db), "DATABASE_CHANGED")
    _install(owner, config, manifest, native, cut.time.tick)
    _require(
        cut.time == owner.simulation_time(owner.world.tick)
        and list(cut.reports) == owner.generation.references(owner)
        and cut.report_cursor
        == owner.db.execute("SELECT coalesce(max(cursor),0) FROM reports").fetchone()[0],
        "FREEZE_REPORTS",
    )
    cut.cut_sha256 = digest
    owner.freeze_request, owner.frozen_cut = (encoded, actor), cut
