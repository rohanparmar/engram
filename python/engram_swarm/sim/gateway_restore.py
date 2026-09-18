"""Authenticated resting-cut transition in the existing private native journal."""

import hashlib
import sqlite3

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import _scope, _uuid
from .gateway_checkpoint import MAX_CUT_BYTES, canonical_json, read_cas
from .gateway_wire import canonical


def initialize(database):
    database.execute(
        "CREATE TABLE IF NOT EXISTS restore_transitions (identity BLOB PRIMARY KEY, binding BLOB NOT NULL, actor BLOB NOT NULL, activation BLOB)"
    )


def _state(owner, binding, activation):
    state = wire.GatewayRestoreState(
        transition_id=binding.transition_id,
        binding_sha256=hashlib.sha256(canonical(binding)).digest(),
        phase=wire.GATEWAY_RESTORE_PHASE_ACTIVATE
        if activation
        else wire.GATEWAY_RESTORE_PHASE_PREPARE,
        dispatch_blocked=owner.frozen
        or owner.dispatch_fault
        or bool(owner.generation.pending)
        or owner.stopping.is_set(),
    )
    if activation:
        request = wire.GatewayRestoreTransition.FromString(activation)
        state.canonical_commit_event_id = request.canonical_commit_event_id
        state.canonical_commit_event_sha256 = request.canonical_commit_event_sha256
    return wire.GatewayReply(restored=state)


def _resting(owner, require):
    world = owner.world
    require(
        all(
            not record.accepted
            or record.report is not None
            and record.report.phase
            in {wire.ADAPTER_PHASE_COMPLETED, wire.ADAPTER_PHASE_STOPPED, wire.ADAPTER_PHASE_FAILED}
            and not record.uncertain
            for record in owner.grants.values()
        )
        and all(
            controller.phase in {"COMPLETED", "STOPPED", "FAILED"}
            for controller in world._active.values()
        )
        and (
            world._manipulation is None
            or not (
                world._manipulation.active
                or world._manipulation.attachments
                or world._manipulation.carriers.claimed
            )
        )
        and (world._transport is None or not world._transport.active)
        and (
            world._charging is None
            or not (
                world._charging.commands or world._charging.active or world._charging.connections
            )
        )
        and world._battery_service is None
        and world._module_layout is None
        and (world._energy is None or not world._energy._service),
        "RESTORE_RESTING_REQUIRED",
        wire.ERROR_CODE_SCOPE_DENIED,
    )


def _prepare(owner, binding, actor, require):
    from .gateway_continuation import _snapshot, check_database_size

    require(
        owner.frozen
        and owner.restoration is not None
        and owner.frozen_cut == binding.frozen_cut
        and binding.frozen_cut.original_boot_id != owner.boot_id
        and binding.frozen_cut.configuration_sha256 == owner.configuration_sha256
        and binding.frozen_cut.time == owner.simulation_time(owner.world.tick)
        and binding.expected_generation == owner.generation.current
        and not owner.generation.pending
        and list(binding.frozen_cut.reports) == owner.generation.references(owner)
        and binding.frozen_cut.report_cursor
        == owner.db.execute("SELECT coalesce(max(cursor),0) FROM reports").fetchone()[0],
        "RESTORE_CUT_BINDING",
        wire.ERROR_CODE_STALE_REVISION,
    )
    _retained_cut(owner, binding, require)
    _resting(owner, require)
    require(
        owner.db.execute("SELECT count(*) FROM restore_transitions").fetchone()[0] < 1024,
        "RESTORE_TRANSITION_LIMIT",
        wire.ERROR_CODE_RATE_LIMITED,
    )
    # Reserve the writer while the old read snapshot remains pinned. Compare
    # every retained row before releasing it, then durably prepare before the
    # owner receives a writable connection. No other writer can cross the gap.
    retained = owner.db
    writable = sqlite3.connect(owner.directory / "gateway.sqlite3", timeout=0.1)
    try:
        writable.execute("PRAGMA journal_mode=DELETE")
        writable.execute("PRAGMA synchronous=EXTRA")
        writable.execute("PRAGMA fullfsync=ON")
        require(writable.execute("PRAGMA synchronous").fetchone() == (3,), "JOURNAL_DURABILITY")
        writable.execute("BEGIN IMMEDIATE")
        check_database_size(writable)
        require(
            _snapshot(writable) == _snapshot(retained),
            "RESTORE_DATABASE_CHANGED",
            wire.ERROR_CODE_STALE_REVISION,
        )
        writable.execute(
            "INSERT INTO restore_transitions VALUES(?,?,?,NULL)",
            (binding.transition_id, canonical(binding), actor),
        )
        writable.execute(
            "UPDATE generation_authority SET pending=? WHERE singleton=1", (binding.transition_id,)
        )
        prepared_database = hashlib.sha256(canonical_json(_snapshot(writable))).digest()
        retained.rollback()
        writable.commit()
    except Exception:
        writable.close()
        # Any ambiguous disk/commit failure must remain blocked. Never install
        # an uncommitted or partially adopted connection into the World owner.
        owner.dispatch_fault = True
        raise
    owner.db = owner.generation.db = writable
    owner.generation.pending = bytes(binding.transition_id)
    owner.restore_database_sha256 = prepared_database
    retained.close()


def _retained_cut(owner, binding, require):
    try:
        read_cas(owner.checkpoints, binding.frozen_cut.cut_sha256, ".bin", MAX_CUT_BYTES)
    except OSError:
        require(False, "RESTORE_CUT_UNAVAILABLE", wire.ERROR_CODE_UNKNOWN_EFFECT)
    require(
        list(binding.frozen_cut.reports) == owner.generation.references(owner),
        "RESTORE_REPORTS_CHANGED",
        wire.ERROR_CODE_STALE_REVISION,
    )


def transition(owner, request, actor, require):
    binding = request.binding
    _uuid(binding.transition_id)
    _uuid(binding.replacement_boot_id)
    _scope(binding.scope)
    require(
        request.phase in {wire.GATEWAY_RESTORE_PHASE_PREPARE, wire.GATEWAY_RESTORE_PHASE_ACTIVATE},
        "RESTORE_PHASE_UNSUPPORTED",
    )
    require(
        binding.schema_version == "engram.swarm-demo/resting-restore.v1"
        and binding.scope == owner.config.scope
        and binding.replacement_boot_id == owner.boot_id
        and binding.authority_epoch == owner.config.policy_epoch
        and 0 < binding.expected_generation < (1 << 64) - 1
        and binding.next_generation == binding.expected_generation + 1
        and 0 < binding.expected_policy_epoch < (1 << 64) - 1
        and binding.next_policy_epoch == binding.expected_policy_epoch + 1
        and binding.canonical_mission_sequence > 0
        and all(
            len(value) == 32
            for value in (
                binding.seal_sha256,
                binding.canonical_watermark_sha256,
                binding.execution_profile_sha256,
                binding.replacement_policy_sha256,
                binding.source_policy_sha256,
            )
        ),
        "RESTORE_BINDING",
        wire.ERROR_CODE_SCOPE_DENIED,
    )
    if request.phase == wire.GATEWAY_RESTORE_PHASE_PREPARE:
        require(
            not request.canonical_commit_event_id and not request.canonical_commit_event_sha256,
            "RESTORE_PREPARE_COMMIT",
        )
    else:
        _uuid(request.canonical_commit_event_id)
        require(len(request.canonical_commit_event_sha256) == 32, "RESTORE_COMMIT_BINDING")
    old = owner.db.execute(
        "SELECT binding,actor,activation FROM restore_transitions WHERE identity=?",
        (binding.transition_id,),
    ).fetchone()
    if old is not None:
        require(
            old[:2] == (canonical(binding), actor),
            "RESTORE_TRANSITION_CONFLICT",
            wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
        )
        if old[2] is not None:
            require(
                request.phase == wire.GATEWAY_RESTORE_PHASE_PREPARE or canonical(request) == old[2],
                "RESTORE_TRANSITION_CONFLICT",
                wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
            )
            return _state(owner, binding, old[2])
    else:
        require(
            request.phase == wire.GATEWAY_RESTORE_PHASE_PREPARE,
            "RESTORE_PREPARE_REQUIRED",
            wire.ERROR_CODE_DEPENDENCY_FAILED,
        )
        try:
            _prepare(owner, binding, actor, require)
        except (OSError, sqlite3.Error):
            require(False, "RESTORE_JOURNAL_UNAVAILABLE", wire.ERROR_CODE_UNKNOWN_EFFECT)
    if request.phase == wire.GATEWAY_RESTORE_PHASE_PREPARE:
        return _state(owner, binding, None)
    require(
        owner.frozen
        and owner.generation.pending == binding.transition_id
        and owner.generation.current == binding.expected_generation,
        "RESTORE_PREPARE_REQUIRED",
        wire.ERROR_CODE_DEPENDENCY_FAILED,
    )
    _resting(owner, require)
    _retained_cut(owner, binding, require)
    # The authenticated operator attests the exact admitted canonical COMMIT.
    # This digest is never interpreted as a signature or standalone authority.
    encoded = canonical(request)
    try:
        with owner.db:
            from .gateway_continuation import _snapshot, check_database_size

            owner.db.execute("BEGIN IMMEDIATE")
            check_database_size(owner.db)
            require(
                hashlib.sha256(canonical_json(_snapshot(owner.db))).digest()
                == owner.restore_database_sha256,
                "RESTORE_DATABASE_CHANGED",
                wire.ERROR_CODE_STALE_REVISION,
            )
            owner.db.execute(
                "UPDATE restore_transitions SET activation=? WHERE identity=?",
                (encoded, binding.transition_id),
            )
            owner.db.execute(
                "UPDATE generation_authority SET generation=?,pending=? WHERE singleton=1",
                (str(binding.next_generation), b""),
            )
            owner.db.execute("UPDATE configuration SET boot=? WHERE singleton=1", (owner.boot_id,))
            owner.db.execute(
                "UPDATE grants SET revoked='BOOT_REPLACED' WHERE accepted=0 AND revoked=''"
            )
    except (OSError, sqlite3.Error):
        owner.dispatch_fault = True
        require(False, "RESTORE_JOURNAL_UNAVAILABLE", wire.ERROR_CODE_UNKNOWN_EFFECT)
    owner.generation.current, owner.generation.pending = binding.next_generation, b""
    for record in owner.grants.values():
        if not record.accepted and not record.revoked:
            record.revoked = "BOOT_REPLACED"
    owner.frozen = False
    owner.freeze_request = owner.frozen_cut = None
    return _state(owner, binding, encoded)
