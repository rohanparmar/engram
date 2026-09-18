"""Private exact native/database cuts; reopening grants no execution authority."""

import base64
import hashlib
import json
import struct

from engram.demo.v1 import swarm_pb2 as wire
from .checkpoint import export_world, export_service_world, restore_world
from .gateway_checkpoint import MAX_CUT_BYTES, canonical_json, read_cas
from .gateway_wire import canonical

MAGIC = b"EGSWFR01"
VERSION = "engram.swarm-demo/gateway-frozen-continuation.v1"
TABLES = {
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


def _snapshot(database, pending):
    """Normalize only the currently committed checkpoint's self-reference."""
    result, size = {}, 0
    for table, (columns, source, order) in TABLES.items():
        result[table] = []
        last = None
        query = f"SELECT {columns} FROM {source} ORDER BY {order}"
        for row in database.execute(query):
            last = row
            if table == "reports" and row[0] == pending.report_cursor:
                row = (pending.report_cursor, pending.execution_id, canonical(pending))
            encoded = [_cell(cell) for cell in row]
            size += len(canonical_json(encoded))
            _require(size <= MAX_CUT_BYTES, "DATABASE_SIZE")
            result[table].append(encoded)
        if table == "reports":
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
    native = (
        export_service_world(owner.world)
        if owner.world._battery_service is not None
        else export_world(owner.world)
    )
    manifest = canonical_json(
        {
            "version": VERSION,
            "implementation": owner.implementation,
            "wire_descriptor_sha256": hashlib.sha256(wire.DESCRIPTOR.serialized_pb).hexdigest(),
            "configuration_sha256": owner.configuration_sha256.hex(),
            "boot_id": owner.boot_id.hex(),
            "database": _snapshot(owner.db, pending),
            "pending_report": base64.b64encode(canonical(pending)).decode(),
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
        }
    )
    result = MAGIC + struct.pack("!QQ", len(manifest), len(native)) + manifest + native
    _require(len(result) <= MAX_CUT_BYTES, "CUT_SIZE")
    return result


def restore(owner, config, digest):
    raw = read_cas(owner.checkpoints, digest, ".bin", MAX_CUT_BYTES)
    _require(len(raw) >= 24 and raw[:8] == MAGIC, "FORMAT")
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
            "pending_report",
            "records",
            "native_sha256",
        },
        "FIELDS",
    )
    _require(
        manifest["version"] == VERSION and manifest["implementation"] == owner.implementation,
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
    _require(set(manifest["records"]) == {key.hex() for key in owner.grants}, "RECORD_SET")
    world, robots, skills, configuration_digest = owner.prepare_configuration(config)
    native = raw[24 + metadata_size :]
    restored = restore_world(native, bytes.fromhex(manifest["native_sha256"]), lambda: world)
    _require(restored.tick == pending.time.tick, "CUT_CLOCK")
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
